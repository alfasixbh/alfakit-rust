// The browser half of the install acceptance test: the panel that `alfakit:install` and
// `make:alfakit-resource Article --generate` wrote, walked in Chrome.
//   node scripts/acceptance/browser.mjs http://127.0.0.1:8207
// Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ~/Herd/alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8207'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const page = await browser.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
// A failed sign-in answers 422 on purpose.
const expected = ['status of 422']
page.on('console', (message) => message.type() === 'error' && !expected.some((text) => message.text().includes(text)) && errors.push(message.text()))
const results = []
const check = async (name, run) => {
  try {
    await run()
    results.push(`PASS ${name}`)
  } catch (error) {
    results.push(`FAIL ${name}: ${error.message.split('\n')[0]}`)
  }
}
const rows = () => page.locator('tbody tr').evaluateAll((trs) => trs.map((tr) => tr.innerText))
const toast = (text) => page.locator('[data-sonner-toast]').filter({ hasText: text }).first().waitFor({ timeout: 5000 })
const title = `Acceptance ${Date.now()}`
let withUser = false

await check('guests go to the sign-in page', async () => {
  await page.goto(`${base}/admin/articles`)
  await page.waitForURL(/\/admin\/login$/)
})
await check('the panel\'s own sign-in page', async () => {
  await page.getByRole('heading', { name: 'Sign in to your account' }).waitFor()
  await page.getByRole('link', { name: 'Forgot your password?' }).waitFor()
})
await check('wrong password', async () => {
  await page.getByLabel('Email address').fill('test@example.com')
  await page.getByLabel(/^Password/).fill('wrong-password')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.getByText('These credentials do not match our records.').waitFor({ timeout: 5000 })
})
await check('sign in returns to the intended page', async () => {
  await page.getByLabel(/^Password/).fill('password')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.waitForURL(/\/admin\/articles$/)
  await page.getByRole('link', { name: 'Articles' }).first().waitFor()
})
await check('the generated custom page', async () => {
  await page.goto(`${base}/admin/reports`)
  await page.getByText('Reports goes here.').waitFor()
})
await check('the profile page', async () => {
  await page.goto(`${base}/admin/profile`)
  await page.getByRole('textbox', { name: 'Name' }).waitFor()
})
await check('create: required fields', async () => {
  await page.goto(`${base}/admin/articles/create`)
  await page.getByRole('button', { name: 'Create', exact: true }).click()
  await page.getByText('The title field is required.').waitFor({ timeout: 5000 })
})
await check('create: defaults from the database', async () => {
  const status = await page.getByRole('textbox', { name: 'Status' }).inputValue()
  if (status !== 'draft') throw new Error(`status default ${status}`)
})
await check('create', async () => {
  await page.getByRole('textbox', { name: 'Title' }).fill(title)
  await page.getByRole('textbox', { name: 'Slug' }).fill(`acceptance-${Date.now()}`)
  await page.getByRole('textbox', { name: 'Contact email' }).fill('editor@example.com')
  await page.getByRole('combobox', { name: /user/i }).click()
  const option = page.getByRole('option', { name: 'Test User' })
  if (await option.waitFor({ timeout: 3000 }).then(() => true, () => false)) {
    await option.click()
    withUser = true
  } else {
    // Relationship options are loaded by the forms port (not on main yet).
    await page.keyboard.press('Escape')
  }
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
})
await check('list, search and the relationship column', async () => {
  await page.goto(`${base}/admin/articles?search=${encodeURIComponent(title)}`)
  const found = await rows()
  if (found.length !== 1 || !found[0].includes(`${title} edited`) || (withUser && !found[0].includes('Test User'))) throw new Error(JSON.stringify(found))
})
await check('a belongs-to column shows the related record', async () => {
  await page.goto(`${base}/admin/articles?search=Seeded+article`)
  const found = await rows()
  if (found.length !== 1 || !found[0].includes('Test User')) throw new Error(JSON.stringify(found))
})
await check('delete', async () => {
  await page.goto(`${base}/admin/articles?search=${encodeURIComponent(title)}`)
  await page.getByRole('button', { name: 'Delete' }).first().click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click()
  await toast('Deleted')
  if ((await rows()).some((text) => text?.includes(title))) throw new Error('still listed')
})
await check('sign out lands on the sign-in page', async () => {
  await page.goto(`${base}/admin/articles`)
  await page.getByRole('button', { name: /Test User/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await page.waitForURL(/\/admin\/login$/)
  await page.getByRole('button', { name: 'Sign in' }).waitFor()
})
await browser.close()
if (!withUser) results.push('SKIP relationship select: no options offered (the forms port loads them)')
console.log(results.join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
