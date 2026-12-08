// Actions and notifications in Chrome: a header action with a modal form, the bell's database
// notifications, a row action group, and a bulk action on selected rows.
//   node tests/browser/actions.mjs http://127.0.0.1:8000
// Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8000'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const page = await browser.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
// The unknown-notification check expects a 404: that one is not an error.
page.on('console', (message) => message.type() === 'error' && !message.text().includes('status of 404') && errors.push(message.text()))
const results = []
const check = async (name, run) => {
  try {
    await run()
    results.push(`PASS ${name}`)
  } catch (error) {
    results.push(`FAIL ${name}: ${error.message.split('\n')[0]}`)
  }
}
const toast = (text) => page.locator('[data-sonner-toast]').filter({ hasText: text }).first().waitFor({ timeout: 5000 })
const dialog = () => page.getByRole('dialog')
const subject = `Browser ${Date.now()}`

await check('sign in', async () => {
  await page.goto(`${base}/admin/login`)
  await page.getByLabel(/email/i).fill('admin@example.com')
  await page.getByLabel(/^password/i).fill('password')
  await page.getByRole('button', { name: /sign in/i }).click()
  await page.waitForURL(/\/admin\/posts$/)
})

await check('header action: modal form filled with fillForm', async () => {
  await page.getByRole('button', { name: 'Send a notification' }).click()
  await dialog().getByText('It goes to your bell, and shows as a toast now.').waitFor()
  const value = await dialog().getByRole('textbox', { name: 'Title' }).inputValue()
  if (value !== 'Hello from the playground') throw new Error(value)
})

await check('header action: validation errors in the modal', async () => {
  await dialog().getByRole('textbox', { name: 'Title' }).fill('')
  await dialog().getByRole('button', { name: 'Send', exact: true }).click()
  await dialog().getByText('The title field is required.').waitFor({ timeout: 5000 })
})

await check('header action: runs with the form data and flashes a toast', async () => {
  await dialog().getByRole('textbox', { name: 'Title' }).fill(subject)
  await dialog().getByRole('textbox', { name: 'Message' }).fill('Sent from the browser test')
  await dialog().getByRole('button', { name: 'Send', exact: true }).click()
  await toast(`Sent: ${subject}`)
  await dialog().waitFor({ state: 'detached', timeout: 5000 })
})

await check('bell: database notifications', async () => {
  await page.reload()
  await page.getByRole('button', { name: /notifications/i }).first().click()
  await page.getByText(subject).first().waitFor({ timeout: 5000 })
  await page.keyboard.press('Escape')
})

await check('bell: mark all as read', async () => {
  const unread = await page.evaluate(async () => (await (await fetch('/admin/_alfakit/notifications', { headers: { Accept: 'application/json' } })).json()).unreadCount)
  if (unread < 1) throw new Error(`unread ${unread}`)
  await page.getByRole('button', { name: /notifications/i }).first().click()
  await page.getByRole('button', { name: /mark all as read/i }).click()
  await page.waitForFunction(async () => (await (await fetch('/admin/_alfakit/notifications', { headers: { Accept: 'application/json' } })).json()).unreadCount === 0, null, { timeout: 5000 })
  await page.keyboard.press('Escape')
})

await check('row action group: dropdown action runs on its record', async () => {
  await page.goto(`${base}/admin/posts?search=Post+2`)
  const row = page.locator('tbody tr').filter({ hasText: 'Post 2' }).first()
  await row.getByRole('button', { name: 'More' }).click()
  const item = page.getByRole('menuitem', { name: /^(Feature|Unfeature)$/ })
  const label = (await item.innerText()).trim()
  await item.click()
  await toast(label === 'Feature' ? 'Featured' : 'Unfeatured')
})

await check('row action group: confirmation modal (replicate)', async () => {
  const row = page.locator('tbody tr').filter({ hasText: 'Post 2' }).first()
  await row.getByRole('button', { name: 'More' }).click()
  await page.getByRole('menuitem', { name: 'Replicate' }).click()
  await dialog().getByText('Replicate Post 2').waitFor()
  await dialog().getByRole('button', { name: 'Replicate', exact: true }).click()
  await toast('Replicated')
})

await check('bulk action: selected rows', async () => {
  await page.goto(`${base}/admin/posts?search=Post+1`)
  const boxes = page.locator('tbody tr').getByRole('checkbox')
  await boxes.nth(0).click()
  await boxes.nth(1).click()
  await page.getByRole('button', { name: 'Bulk actions' }).click()
  await page.getByRole('menuitem', { name: 'Publish' }).click()
  await dialog().getByText('The selected posts go live.').waitFor()
  await dialog().getByRole('button', { name: 'Confirm', exact: true }).click()
  await toast('Published 2 posts')
})

await check('password confirmation: wrong, then right; then rate limited', async () => {
  const step = async (name, run) => {
    try {
      await run()
    } catch (error) {
      throw new Error(`${name}: ${error.message.split('\n')[0]}`)
    }
  }
  await page.goto(`${base}/admin/posts/3/edit`)
  await page.getByRole('button', { name: 'Archive' }).click()
  const password = dialog().getByLabel(/password/i)
  await step('wrong password', async () => {
    await password.fill('wrong')
    await dialog().getByRole('button', { name: 'Submit', exact: true }).click()
    await dialog().getByText('The password is incorrect.').waitFor({ timeout: 5000 })
  })
  await step('right password', async () => {
    await password.fill('password')
    await dialog().getByRole('button', { name: 'Submit', exact: true }).click()
    await toast('Archived')
    await dialog().waitFor({ state: 'detached', timeout: 5000 })
  })
  // Remembered: the modal asks no password now. Two runs a minute: a later one is refused.
  await step('remembered, then rate limited', async () => {
    for (let attempt = 0; attempt < 3; attempt++) {
      await page.getByRole('button', { name: 'Archive' }).click()
      await dialog().getByRole('button', { name: 'Submit', exact: true }).waitFor()
      if (await dialog().getByLabel(/password/i).count()) throw new Error('password asked again')
      await dialog().getByRole('button', { name: 'Submit', exact: true }).click()
      if (await page.locator('[data-sonner-toast]').filter({ hasText: 'Too many attempts' }).count()) return
      await page.waitForTimeout(800)
      if (await page.locator('[data-sonner-toast]').filter({ hasText: 'Too many attempts' }).count()) return
      await page.keyboard.press('Escape')
    }
    throw new Error('never rate limited')
  })
})

await check('notification endpoints: mark one unread, then delete all', async () => {
  const result = await page.evaluate(async () => {
    const xsrf = decodeURIComponent((document.cookie.split('; ').find((row) => row.startsWith('XSRF-TOKEN=')) ?? '').split('=')[1] ?? '')
    const headers = { 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrf, Accept: 'application/json' }
    const list = await (await fetch('/admin/_alfakit/notifications', { headers })).json()
    const id = list.notifications[0].id
    const unread = await (await fetch(`/admin/_alfakit/notifications/${id}/read`, { method: 'POST', headers, body: JSON.stringify({ unread: true }) })).json()
    const missing = (await fetch('/admin/_alfakit/notifications/nope/read', { method: 'POST', headers, body: '{}' })).status
    const destroyed = await (await fetch('/admin/_alfakit/notifications', { method: 'DELETE', headers })).json()
    const after = await (await fetch('/admin/_alfakit/notifications', { headers })).json()
    return { unread: unread.unreadCount, missing, destroyed, left: after.notifications.length }
  })
  if (result.unread !== 1 || result.missing !== 404 || result.destroyed.ok !== true || result.left !== 0) throw new Error(JSON.stringify(result))
})

await browser.close()
console.log(results.join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
