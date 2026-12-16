// A walk through the public demo (DEMO.md) as a visitor: against a server with DEMO_MODE=true
// and the demo seed (`laravel demo:reset`), not the playground's default seed.
//   node tests/browser-demo/walkthrough.mjs http://127.0.0.1:8201
// (Not in tests/browser: scripts/browser-tests.sh runs those on the default seed.)
// Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8201'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const page = await browser.newPage()
const errors = []
const external = new Set()
page.on('pageerror', (error) => errors.push(error.message))
page.on('console', (message) => message.type() === 'error' && errors.push(message.text()))
page.on('response', (response) => response.status() >= 500 && errors.push(`${response.status()} ${response.url()}`))
page.on('request', (request) => {
  const url = new URL(request.url())
  if (url.origin !== new URL(base).origin && url.protocol.startsWith('http')) external.add(url.host)
})
const results = []
const check = async (name, run) => {
  try {
    await run()
    results.push(`PASS ${name}`)
  } catch (error) {
    results.push(`FAIL ${name}: ${error.message.split('\n')[0]}`)
  }
}
const rows = () => page.locator('tbody tr').evaluateAll((trs) => trs.map((tr) => [...tr.cells].map((cell) => cell.innerText.trim()).find(Boolean)))
const toast = (text) => page.locator('[data-sonner-toast]').filter({ hasText: text }).first().waitFor({ timeout: 5000 })
const title = `Demo ${Date.now()}`

await check('home redirects to the panel login', async () => {
  await page.goto(base)
  await page.waitForURL(/\/admin\/login$/)
})
await check('login page shows the demo sign-in, no register or reset links', async () => {
  await page.locator('[data-demo="login-hint"]').getByText('demo@alfakit.dev').waitFor()
  if (await page.getByRole('link', { name: /sign up|register|forgot/i }).count()) throw new Error('account links shown')
})
await check('fill button and sign in', async () => {
  await page.getByRole('button', { name: 'Fill in the demo account' }).click()
  if ((await page.getByLabel(/email/i).inputValue()) !== 'demo@alfakit.dev') throw new Error('email not filled')
  await page.getByRole('button', { name: /sign in/i }).click()
  await page.waitForURL(/\/admin$/)
})
await check('dashboard widgets and reset countdown', async () => {
  await page.getByText('Posts per status').waitFor()
  await page.getByText('Latest posts').waitFor()
  await page.locator('[data-demo="reset-note"]').getByText(/resets in \d+ minutes?/).waitFor()
})
await check('posts: rows, pagination and a status filter', async () => {
  await page.goto(`${base}/admin/posts`)
  await page.locator('tbody tr').first().waitFor()
  const first = await rows()
  if (first.length < 5) throw new Error(`${first.length} rows`)
  await page.goto(`${base}/admin/posts?page=3`)
  await page.locator('tbody tr').first().waitFor()
  const third = await rows()
  if (third.join() === first.join()) throw new Error('page 3 is page 1')
  await page.goto(`${base}/admin/posts?filters[status][values][0]=archived`)
  await page.locator('tbody tr').first().waitFor()
})
await check('view, edit and comments of a post', async () => {
  await page.goto(`${base}/admin/posts/2`)
  await page.getByText('Content').first().waitFor()
  await page.goto(`${base}/admin/posts/2/edit`)
  await page.getByRole('textbox', { name: 'Title' }).waitFor()
  await page.goto(`${base}/admin/posts/2/comments`)
  await page.locator('main').waitFor()
})
await check('create a post', async () => {
  await page.goto(`${base}/admin/posts/create`)
  await page.getByRole('textbox', { name: 'Title' }).fill(title)
  await page.getByRole('combobox', { name: 'Status' }).click()
  await page.getByRole('option', { name: 'Review' }).click()
  await page.getByRole('button', { name: 'Create', exact: true }).click()
  await page.waitForURL(/\/edit$/)
  await toast('Created')
})
await check('other pages', async () => {
  for (const path of ['/admin/drafts', '/admin/drafts/create', '/admin/showcase-items', '/admin/showcase-items/create', '/admin/showcase-items/1/edit', '/admin/reports', '/team/posts']) {
    const response = await page.goto(`${base}${path}`)
    if (!response?.ok()) throw new Error(`${path}: ${response?.status()}`)
    await page.locator('main').first().waitFor()
  }
})
await check('no profile in the user menu', async () => {
  await page.goto(`${base}/admin/posts`)
  await page.getByRole('button', { name: /Dana Demo/ }).click()
  if (await page.getByRole('menuitem', { name: /profile/i }).count()) throw new Error('profile shown')
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
  await page.waitForURL(/\/admin\/login$/)
})
await browser.close()
console.log(results.join('\n'))
if (external.size) console.log('THIRD-PARTY HOSTS\n' + [...external].join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
