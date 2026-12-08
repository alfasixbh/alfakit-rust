// A quick end-to-end walk through the playground's Posts resource:
//   node tests/browser/smoke.mjs http://127.0.0.1:8000
// Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8000'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const page = await browser.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
// The forged-token check expects a 400: that one is not an error.
page.on('console', (message) => message.type() === 'error' && !message.text().includes('status of 400') && errors.push(message.text()))
const results = []
const check = async (name, run) => {
  try {
    await run()
    results.push(`PASS ${name}`)
  } catch (error) {
    results.push(`FAIL ${name}: ${error.message.split('\n')[0]}`)
  }
}
// The first cell with text: a table with bulk actions starts with the selection checkbox.
const rows = () => page.locator('tbody tr').evaluateAll((trs) => trs.map((tr) => [...tr.cells].map((cell) => cell.innerText.trim()).find((text) => text !== '')))
const toast = (text) => page.locator('[data-sonner-toast]').filter({ hasText: text }).first().waitFor({ timeout: 5000 })
const title = `Smoke ${Date.now()}`

await check('sign in', async () => {
  await page.goto(`${base}/admin/login`)
  await page.getByLabel(/email/i).fill('admin@example.com')
  await page.getByLabel(/^password/i).fill('password')
  await page.getByRole('button', { name: /sign in/i }).click()
  // The panel's root is the dashboard when it has one, else the first resource.
  await page.waitForURL(/\/admin(\/posts)?$/)
})
await check('list', async () => {
  await page.goto(`${base}/admin/posts`)
  await page.locator('tbody tr').first().waitFor()
  if ((await rows()).length === 0) throw new Error('no rows')
})
await check('search', async () => {
  await page.goto(`${base}/admin/posts?search=Post+1`)
  const found = await rows()
  if (!found.every((text) => text.includes('Post 1'))) throw new Error(found.join(','))
})
await check('sort', async () => {
  await page.goto(`${base}/admin/posts?sort=title&direction=asc`)
  const found = await rows()
  if (found[0] !== 'Post 1') throw new Error(found.join(','))
})
await check('create: errors', async () => {
  await page.goto(`${base}/admin/posts/create`)
  await page.getByRole('button', { name: 'Create', exact: true }).click()
  await page.getByText('The title field is required.').waitFor({ timeout: 5000 })
})
await check('create', async () => {
  await page.getByRole('textbox', { name: 'Title' }).fill(title)
  await page.getByRole('combobox', { name: 'Status' }).click()
  await page.getByRole('option', { name: 'Review' }).click()
  await page.getByRole('switch').click()
  await page.getByRole('button', { name: 'Create', exact: true }).click()
  await page.waitForURL(/\/edit$/)
  await toast('Created')
})
await check('edit', async () => {
  await page.getByRole('textbox', { name: 'Title' }).fill(`${title} edited`)
  await page.getByRole('button', { name: 'Save changes', exact: true }).click()
  await toast('Saved')
  await page.reload()
  const value = await page.getByRole('textbox', { name: 'Title' }).inputValue()
  if (value !== `${title} edited`) throw new Error(value)
  if (!(await page.getByRole('switch').getAttribute('aria-checked')).includes('true')) throw new Error('toggle not saved')
})
await check('delete', async () => {
  await page.goto(`${base}/admin/posts?search=${encodeURIComponent(title)}`)
  await page.getByRole('button', { name: 'Delete' }).first().click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click()
  await toast('Deleted')
  if ((await rows()).some((text) => text?.includes(title))) throw new Error('still listed')
})
await check('forged token', async () => {
  const status = await page.evaluate(async () => {
    const xsrf = decodeURIComponent((document.cookie.split('; ').find((row) => row.startsWith('XSRF-TOKEN=')) ?? '').split('=')[1] ?? '')
    const response = await fetch('/admin/_alfakit/actions', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrf, Accept: 'application/json' }, body: JSON.stringify({ token: 'forged', action: 'delete', record: 1 }) })
    return response.status
  })
  if (status !== 400) throw new Error(String(status))
})
await check('sign out', async () => {
  await page.goto(`${base}/admin/posts`)
  await page.getByRole('button', { name: /Ada Admin/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await page.waitForURL(/\/admin\/login$/)
})
await browser.close()
console.log(results.join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
