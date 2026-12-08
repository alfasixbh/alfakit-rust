// The panel's configuration, authentication pages, languages and second panel in Chrome:
//   node tests/browser/panel.mjs http://127.0.0.1:8000
// The token checks expect 400, 401 and 403 responses. Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8000'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const context = await browser.newContext({ locale: 'en-US' })
const page = await context.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
page.on('console', (message) => message.type() === 'error' && !/status of (400|401|403|422)/.test(message.text()) && errors.push(message.text()))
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
const props = () => page.evaluate(() => window.history.state?.page?.props)
const email = `new${Date.now()}@example.com`
const post = (url, body) =>
  page.evaluate(
    async ([url, body]) => {
      const xsrf = decodeURIComponent((document.cookie.split('; ').find((row) => row.startsWith('XSRF-TOKEN=')) ?? '').split('=')[1] ?? '')
      const response = await fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrf, Accept: 'application/json' }, body: JSON.stringify(body) })
      return response.status
    },
    [url, body],
  )
let listToken = null

await check('guest is sent to the AlfaKit login page', async () => {
  await page.goto(`${base}/admin/posts`)
  await page.waitForURL(/\/admin\/login$/)
  await page.getByRole('heading', { name: 'Sign in to your account' }).waitFor()
  await page.getByRole('link', { name: /Sign up/ }).waitFor()
  await page.getByRole('link', { name: 'Forgot your password?' }).waitFor()
})
await check('wrong password: error on the form', async () => {
  await page.getByLabel('Email address').fill('admin@example.com')
  await page.getByLabel(/^Password/).fill('wrong')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.getByText('These credentials do not match our records.').waitFor({ timeout: 5000 })
})
await check('sign in returns to the intended page', async () => {
  await page.getByLabel(/^Password/).fill('password')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.waitForURL(/\/admin\/posts$/)
  await page.locator('tbody tr').first().waitFor()
  listToken = (await props()).page.token
})
await check('dashboard and navigation (groups, custom page badge)', async () => {
  await page.goto(`${base}/admin`)
  await page.getByRole('heading', { name: 'Dashboard' }).waitFor()
  const nav = page.locator('[data-sidebar="menu"]').first()
  await page.getByRole('link', { name: /Reports/ }).first().waitFor()
  await page.getByText('Content', { exact: true }).first().waitFor()
  void nav
})
await check('custom page: heading, subheading, header action', async () => {
  await page.getByRole('link', { name: /Reports/ }).first().click()
  await page.waitForURL(/\/admin\/reports$/)
  await page.getByText('Monthly figures').waitFor()
  await page.getByText('Revenue is up 12%.').waitFor()
  await page.getByRole('button', { name: 'Refresh' }).click()
  await toast('Refreshed')
})
await check('global search', async () => {
  await page.goto(`${base}/admin`)
  await page.keyboard.press('ControlOrMeta+k')
  const input = page.getByRole('dialog').getByRole('combobox').or(page.getByRole('dialog').getByRole('textbox')).first()
  await input.waitFor()
  await input.fill('Post 1')
  await page.getByRole('option', { name: /Post 10/ }).first().waitFor({ timeout: 5000 })
  await page.keyboard.press('Escape')
})
await check('switch to Arabic: right to left, translated', async () => {
  await page.goto(`${base}/admin/posts`)
  await page.getByRole('button', { name: /Ada Admin/ }).click()
  await page.getByRole('menuitem', { name: /language|English/i }).first().click()
  await page.getByRole('menuitemradio', { name: 'العربية' }).click()
  await page.waitForFunction(() => document.documentElement.dir === 'rtl', null, { timeout: 5000 })
  const p = await props()
  if (p.alfakit.localization.code !== 'ar') throw new Error(p.alfakit.localization.code)
  if (p.alfakit.translations.search === 'Search') throw new Error('ui strings not translated')
  if (process.env.SCREENSHOT_DIR) await page.screenshot({ path: `${process.env.SCREENSHOT_DIR}/arabic.png` })
})
await check('switch back to English', async () => {
  await page.getByRole('button', { name: /Ada Admin/ }).click()
  await page.getByRole('menuitem').filter({ hasText: /العربية|اللغة/ }).first().click()
  await page.getByRole('menuitemradio', { name: 'English' }).click()
  await page.waitForFunction(() => document.documentElement.dir === 'ltr', null, { timeout: 5000 })
})
await check('profile: save name', async () => {
  await page.goto(`${base}/admin/profile`)
  await page.getByRole('textbox', { name: 'Name' }).fill('Ada Admin')
  await page.getByRole('button', { name: 'Save changes' }).click()
  await toast('Profile saved.')
})
await check('second panel: own navigation, theme and token', async () => {
  await page.goto(`${base}/team`)
  await page.getByRole('heading', { name: 'Dashboard' }).waitFor()
  const p = await props()
  if (p.alfakit.id !== 'team' || p.alfakit.theme.name !== 'alfakit') throw new Error(JSON.stringify([p.alfakit.id, p.alfakit.theme.name]))
  if (!p.alfakit.navigation.flatMap((group) => group.items).every((item) => item.url.startsWith('/team'))) throw new Error('navigation of another panel')
  // A token of /team is refused by /admin's endpoint.
  const status = await page.evaluate(async (token) => {
    const xsrf = decodeURIComponent((document.cookie.split('; ').find((row) => row.startsWith('XSRF-TOKEN=')) ?? '').split('=')[1] ?? '')
    const response = await fetch('/admin/_alfakit/actions', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrf, Accept: 'application/json' }, body: JSON.stringify({ token, action: 'x' }) })
    return response.status
  }, p.page.token)
  if (status !== 400) throw new Error(String(status))
})
await check('sign out of the second panel: its own login page', async () => {
  await page.getByRole('button', { name: /Ada Admin/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await page.waitForURL(/\/team\/login$/)
  await page.getByRole('heading', { name: 'Sign in to your account' }).waitFor()
})
await check('a guest cannot use a signed-in token', async () => {
  const status = await post('/admin/_alfakit/actions', { token: listToken, action: 'delete', record: 1 })
  if (status !== 403) throw new Error(String(status))
  const search = await page.evaluate(async () => (await fetch('/admin/_alfakit/global-search?search=Post', { headers: { Accept: 'application/json' } })).status)
  if (search !== 401) throw new Error(`search ${search}`)
})
await check('password reset request', async () => {
  await page.goto(`${base}/admin/password-reset/request`)
  await page.getByLabel('Email address').fill('admin@example.com')
  await page.getByRole('button', { name: 'Send reset link' }).click()
  await toast('A password reset link has been sent')
})
await check('reset password: a wrong link is refused on the form', async () => {
  await page.goto(`${base}/admin/password-reset/reset?token=wrong&email=admin%40example.com`)
  await page.getByLabel(/^New password/).fill('new-password-1')
  await page.getByLabel(/Confirm new password/).fill('new-password-1')
  await page.getByRole('button', { name: 'Reset password' }).click()
  await page.getByText('This password reset token is invalid.').waitFor({ timeout: 5000 })
})
await check('register a new account', async () => {
  await page.goto(`${base}/admin/register`)
  await page.getByRole('textbox', { name: 'Name' }).fill('New User')
  await page.getByRole('textbox', { name: 'Email address' }).fill(email)
  await page.getByLabel(/^Password/).first().fill('short')
  await page.getByLabel(/Confirm password/).fill('short')
  await page.getByRole('button', { name: 'Sign up' }).click()
  await page.getByText(/at least 8 characters/).waitFor({ timeout: 5000 })
  await page.getByLabel(/^Password/).first().fill('long-password-1')
  await page.getByLabel(/Confirm password/).fill('long-password-1')
  await page.getByRole('button', { name: 'Sign up' }).click()
  await page.waitForURL(/\/admin$/)
  await page.getByRole('button', { name: /New User/ }).waitFor()
})
await browser.close()
console.log(results.join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
