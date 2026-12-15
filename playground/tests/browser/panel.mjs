// The panel's configuration, authentication pages, languages and second panel in Chrome:
//   node tests/browser/panel.mjs http://127.0.0.1:8000
// The full password reset runs the queue worker (QUEUE_WORKER, default ../target/debug/alfakit-playground)
// to send the queued email to the log mailer. The token checks expect 401 and 403 responses. Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8000'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const context = await browser.newContext({ locale: 'en-US' })
const page = await context.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
if (process.env.DEBUG) page.on('response', async (response) => response.status() >= 400 && console.log('HTTP', response.status(), response.url(), (await response.text().catch(() => '')).slice(0, 200)))
page.on('console', (message) => message.type() === 'error' && !/status of (400|401|403|422)/.test(message.text()) && errors.push(message.text()))
const results = []
const check = async (name, run) => {
  try {
    await run()
    results.push(`PASS ${name}`)
  } catch (error) {
    results.push(`FAIL ${name}: ${error.message.split('\n')[0]}`)
    if (process.env.SCREENSHOT_DIR) await page.screenshot({ path: `${process.env.SCREENSHOT_DIR}/${name.replace(/\W+/g, '-')}.png` }).catch(() => {})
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
await check('the sixth failed sign-in is throttled', async () => {
  const who = `throttle${Date.now()}@example.com`
  for (let attempt = 0; attempt < 6; attempt++) {
    await page.getByLabel('Email address').fill(who)
    await page.getByLabel(/^Password/).fill('wrong')
    await page.getByRole('button', { name: 'Sign in' }).click()
    // Let the visit and the page reload settle before the next attempt.
    await page.waitForTimeout(1500)
    // The renderer doesn't show the same error again once the field changed: read the prop.
    const error = (await props()).errors?.email ?? ''
    if (!(attempt < 5 ? /do not match/ : /Too many login attempts/).test(error)) throw new Error(`attempt ${attempt}: ${error}`)
    // Locked until a minute after the first attempt (PHP's RateLimiter), not a few seconds.
    const seconds = Number(/(\d+) seconds?/.exec(error)?.[1] ?? 0)
    if (attempt === 5 && seconds < 40) throw new Error(`locked for ${seconds} seconds: ${error}`)
  }
  await page.getByText(/Too many login attempts/).waitFor({ timeout: 5000 })
  await page.getByLabel('Email address').fill('admin@example.com')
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
// The user menu's language submenu, opened by hovering its trigger as in the PHP e2e suite.
// The pointer then moves to the option the way a hand does: a jump across the menu leaves a
// submenu that opened to the left (right to left) before the click lands in Vue (reka-ui).
const pickLanguage = async (name) => {
  await page.getByRole('button', { name: /Ada Admin/ }).click()
  await page.locator('[role="menuitem"][aria-haspopup="menu"]').first().hover()
  const option = page.getByRole('menuitemradio', { name })
  await option.waitFor()
  const box = await option.boundingBox()
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 10 })
  await option.click()
}
await check('switch to Arabic: right to left, translated', async () => {
  await page.goto(`${base}/admin/posts`)
  await pickLanguage('العربية')
  await page.waitForFunction(() => document.documentElement.dir === 'rtl', null, { timeout: 5000 })
  const p = await props()
  if (p.alfakit.localization.code !== 'ar') throw new Error(p.alfakit.localization.code)
  if (p.alfakit.translations.search === 'Search') throw new Error('ui strings not translated')
  if (process.env.SCREENSHOT_DIR) await page.screenshot({ path: `${process.env.SCREENSHOT_DIR}/arabic.png` })
})
await check('Arabic: table dates and actions', async () => {
  // Carbon's Arabic month names; the seeded posts were updated today.
  const months = ['يناير', 'فبراير', 'مارس', 'أبريل', 'مايو', 'يونيو', 'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر']
  // Wait for the Arabic rows: a renderer may still show the English ones for a moment.
  await page
    .waitForFunction((names) => names.some((month) => document.querySelector('tbody')?.innerText.includes(month)), months, { timeout: 5000 })
    .catch(async () => {
      throw new Error(`no Arabic month: ${(await page.locator('tbody').innerText()).slice(0, 200)}`)
    })
  const body = await page.locator('tbody').innerText()
  if (/\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d/.test(body)) throw new Error('an English date')
  await page.getByText(/إضافة post/).first().waitFor({ timeout: 5000 })
})
await check('switch back to English', async () => {
  await pickLanguage('English')
  await page.waitForFunction(() => document.documentElement.dir === 'ltr', null, { timeout: 5000 })
})
await check('profile: save name', async () => {
  await page.goto(`${base}/admin/profile`)
  await page.getByRole('textbox', { name: 'Name' }).fill('Ada Admin')
  await page.getByRole('button', { name: 'Save changes' }).click()
  await toast('Profile saved.')
})
await check('profile: a new password needs the current one', async () => {
  await page.goto(`${base}/admin/profile`)
  await page.getByLabel(/^New password/).fill('password')
  await page.getByLabel(/^Confirm new password/).fill('password')
  await page.getByLabel(/^Current password/).fill('wrong')
  await page.getByRole('button', { name: 'Save changes' }).click()
  await page.getByText('The password is incorrect.').waitFor({ timeout: 5000 })
  await page.getByLabel(/^Current password/).fill('password')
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
  // Another panel's token: 403, as PHP answers (fixtures/endpoints/context.json).
  if (status !== 403) throw new Error(String(status))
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
  await page.getByRole('button', { name: /New User/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await page.waitForURL(/\/admin\/login$/)
})
await check('password reset request', async () => {
  await page.goto(`${base}/admin/password-reset/request`)
  await page.getByLabel('Email address').fill(email)
  await page.getByRole('button', { name: 'Send reset link' }).click()
  await toast('A password reset link has been sent')
})
await check('reset password with the emailed link, then sign in', async () => {
  const worker = process.env.QUEUE_WORKER ?? '../target/debug/alfakit-playground'
  const run = spawnSync(worker, ['queue:work', '--stop-when-empty'], { encoding: 'utf8', env: { ...process.env, LOG_CHANNEL: 'stderr' } })
  const output = `${run.stdout}${run.stderr}`
  const links = [...output.matchAll(/https?:\/\/[^\s"'<>]*password-reset\/reset\?token=[^\s"'<>&]+&(?:amp;)?email=[^\s"'<>\\]+/g)].map((match) => match[0].replaceAll('&amp;', '&'))
  if (links.length === 0) throw new Error('no reset link in the mail log')
  await page.goto(links.at(-1))
  await page.getByLabel(/^New password/).fill('another-password-2')
  await page.getByLabel(/Confirm new password/).fill('another-password-2')
  await page.getByRole('button', { name: 'Reset password' }).click()
  await page.waitForURL(/\/admin\/login$/)
  await toast('Your password has been reset.')
  await page.getByLabel('Email address').fill(email)
  await page.getByLabel(/^Password/).fill('another-password-2')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.waitForURL(/\/admin$/)
  await page.getByRole('button', { name: /New User/ }).click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await page.waitForURL(/\/admin\/login$/)
})
await check('reset password: a wrong link is refused on the form', async () => {
  await page.goto(`${base}/admin/password-reset/reset?token=wrong&email=admin%40example.com`)
  await page.getByLabel(/^New password/).fill('new-password-1')
  await page.getByLabel(/Confirm new password/).fill('new-password-1')
  await page.getByRole('button', { name: 'Reset password' }).click()
  await page.getByText('This password reset token is invalid.').waitFor({ timeout: 5000 })
})
await browser.close()
console.log(results.join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
