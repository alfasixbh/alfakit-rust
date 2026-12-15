// The Posts table in Chrome: relationship column, search and sort through it, filters (URL and
// form), the editable toggle column, bulk delete with the trashed filter, and the column manager.
//   node tests/browser/tables.mjs http://127.0.0.1:8000
// Uses Playwright from the AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8000'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const page = await browser.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
page.on('console', (message) => message.type() === 'error' && errors.push(message.text()))
const results = []
const check = async (name, run) => {
  try {
    await run()
    results.push(`PASS ${name}`)
  } catch (error) {
    results.push(`FAIL ${name}: ${error.message.split('\n')[0]}`)
  }
}
// Cell texts of a column, by its header.
const column = async (header) => {
  const headers = await page.locator('thead th').evaluateAll((ths) => ths.map((th) => th.innerText.trim().toLowerCase()))
  const index = headers.indexOf(header.toLowerCase())
  if (index < 0) throw new Error(`no column ${header} in ${headers.join(',')}`)
  return page.locator('tbody tr').evaluateAll((trs, i) => trs.map((tr) => tr.cells[i]?.innerText.trim()), index)
}
const visit = async (query) => {
  await page.goto(`${base}/admin/posts${query}`)
  await page.locator('tbody tr').first().waitFor()
}
const toast = (text) => page.locator('[data-sonner-toast]').filter({ hasText: text }).first().waitFor({ timeout: 5000 })
// The bulk actions bar's button (row actions are icon buttons without text).
// Svelte leaves spaces around a button's label in its text.
const bulkButton = (name) => page.locator('button').filter({ hasText: new RegExp(`^\\s*${name}\\s*$`) }).first()
const expect = (condition, message) => {
  if (!condition) throw new Error(message)
}

await check('sign in', async () => {
  await page.goto(`${base}/admin/login`)
  await page.getByLabel(/email/i).fill('admin@example.com')
  await page.getByLabel(/^password/i).fill('password')
  await page.getByRole('button', { name: /sign in/i }).click()
  // The panel's home is its dashboard (or the first resource without one).
  await page.waitForURL(/\/admin(\/posts)?$/)
})

await check('relationship column shows the author, placeholder without one', async () => {
  await visit('?perPage=25&sort=title&direction=asc')
  const titles = await column('Title')
  const authors = await column('Author')
  const byTitle = Object.fromEntries(titles.map((title, index) => [title, authors[index]]))
  expect(byTitle['Post 1'] === 'Cy Editor', `Post 1: ${byTitle['Post 1']}`)
  expect(byTitle['Post 2'] === 'Bob Writer', `Post 2: ${byTitle['Post 2']}`)
  expect(byTitle['Post 5'] === 'No author', `Post 5: ${byTitle['Post 5']}`)
})

await check('sort by the relationship column', async () => {
  await visit('?perPage=25&sort=author.name&direction=desc')
  const authors = (await column('Author')).filter((author) => author !== 'No author')
  expect(authors[0] === 'Cy Editor' && authors.at(-1) === 'Bob Writer', authors.join(','))
})

await check('search through the relationship column', async () => {
  await visit('?perPage=25&search=Cy')
  const authors = await column('Author')
  expect(authors.length > 0 && authors.every((author) => author === 'Cy Editor'), authors.join(','))
})

await check('select filter (multiple) from the URL, with its indicator', async () => {
  await visit('?perPage=25&filters[status][values][0]=draft')
  const statuses = await column('Status')
  expect(statuses.length > 0 && statuses.every((status) => status === 'draft'), statuses.join(','))
  await page.getByText('Status: Draft').first().waitFor({ timeout: 5000 })
})

await check('relationship filter: posts without an author', async () => {
  await visit('?perPage=25&filters[author][value]=__empty&sort=title&direction=asc')
  const titles = await column('Title')
  expect(titles.join(',') === 'Post 10,Post 5', titles.join(','))
})

await check('searchable relationship filter: search, pick, label', async () => {
  await visit('?perPage=25')
  await page.getByRole('button', { name: 'Filters' }).click()
  const searched = page.waitForResponse((response) => response.url().includes('/_alfakit/schema/options') && response.url().includes('component=table.filters'), { timeout: 5000 }).catch(() => null)
  await page.getByRole('combobox', { name: 'Author' }).click()
  await page.waitForFunction(() => document.activeElement?.tagName === 'INPUT')
  await page.keyboard.type('Bob')
  await page.getByRole('option', { name: 'Bob Writer' }).click()
  await page.waitForURL(/filters%5Bauthor%5D%5Bvalue%5D=\d|filters\[author\]\[value\]=\d/)
  await page.keyboard.press('Escape')
  // A search that reached the server was answered (before 0.2.4 the endpoint said 404).
  const response = await searched
  if (response && response.status() !== 200) throw new Error(`options ${response.status()}`)
  const authors = await column('Author')
  expect(authors.length > 0 && authors.every((author) => author === 'Bob Writer'), authors.join(','))
  await page.getByText('Author: Bob Writer').first().waitFor({ timeout: 5000 })
})

await check('ternary filter from the filters form', async () => {
  await visit('?perPage=25')
  await page.getByRole('button', { name: 'Filters' }).click()
  await page.getByRole('combobox', { name: 'Featured' }).click()
  await page.getByRole('option', { name: 'Yes' }).click()
  await page.waitForURL(/filters%5Bis_featured%5D%5Bvalue%5D=1|filters\[is_featured\]\[value\]=1/)
  await page.keyboard.press('Escape')
  const titles = await column('Title')
  expect(titles.sort().join(',') === 'Post 12,Post 4,Post 8', titles.join(','))
})

await check('editable toggle column saves through the cell endpoint', async () => {
  await visit('?perPage=25&sort=title&direction=asc&search=Post%203')
  const row = page.locator('tbody tr').filter({ hasText: 'Post 3' }).first()
  const toggle = row.getByRole('switch')
  const before = await toggle.getAttribute('aria-checked')
  const response = page.waitForResponse((response) => response.url().includes('/_alfakit/table/cell'))
  // Awaited below; a click that fails first must not leave it rejecting unhandled.
  response.catch(() => {})
  await toggle.click()
  const answered = await response
  expect(answered.status() === 200, `cell endpoint ${answered.status()}`)
  await visit('?perPage=25&sort=title&direction=asc&search=Post%203')
  const after = await page.locator('tbody tr').filter({ hasText: 'Post 3' }).first().getByRole('switch').getAttribute('aria-checked')
  expect(before !== after, `still ${after}`)
})

await check('bulk delete, then the trashed filter lists them', async () => {
  await visit('?perPage=25&sort=title&direction=asc&search=Post%201')
  // Post 1, Post 10, Post 11, Post 12: select the first two.
  const rows = page.locator('tbody tr')
  await rows.nth(0).getByRole('checkbox').click()
  await rows.nth(1).getByRole('checkbox').click()
  const selected = (await column('Title')).slice(0, 2)
  const request = page.waitForRequest((request) => request.url().includes('/_alfakit/actions') && request.method() === 'POST')
  // Awaited below; a click that fails first must not leave it rejecting unhandled.
  request.catch(() => {})
  await bulkButton('Delete').click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click()
  const body = (await request).postDataJSON()
  expect(Array.isArray(body.records) && body.records.length === 2, JSON.stringify(body))
  await toast('Deleted')
  await page.waitForTimeout(300)
  const left = await column('Title')
  expect(!left.some((title) => selected.includes(title)), `still listed: ${left.join(',')}`)
  await visit(`?perPage=25&sort=title&direction=asc&filters[trashed][value]=0`)
  const trashed = await column('Title')
  expect(selected.every((title) => trashed.includes(title)), `trashed: ${trashed.join(',')}`)
})

await check('bulk delete of all records matching the search (allRecords)', async () => {
  const query = '?perPage=5&filters[status][values][0]=draft&filters[status][values][1]=review'
  await visit(query)
  await page.locator('thead').getByRole('checkbox').click()
  await page.getByText(/^Select all/).first().click()
  const request = page.waitForRequest((request) => request.url().includes('/_alfakit/actions') && request.method() === 'POST')
  // Awaited below; a click that fails first must not leave it rejecting unhandled.
  request.catch(() => {})
  await bulkButton('Delete').click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click()
  const body = (await request).postDataJSON()
  await toast('Deleted')
  expect(body.allRecords, JSON.stringify(body))
  await page.goto(`${base}/admin/posts${query}`)
  await page.waitForLoadState('networkidle')
  expect((await page.locator('tbody tr').filter({ hasText: 'Post' }).count()) === 0, 'draft and review posts still listed')
})

await check('column manager hides a toggleable column', async () => {
  await visit('?perPage=25')
  await page.getByRole('button', { name: 'Columns' }).click()
  await page.getByRole('checkbox', { name: 'Updated at' }).click()
  await page.waitForURL(/columns/)
  await page.keyboard.press('Escape')
  const headers = await page.locator('thead th').evaluateAll((ths) => ths.map((th) => th.innerText.trim().toLowerCase()))
  expect(!headers.includes('updated at'), headers.join(','))
})

await browser.close()
console.log(results.join('\n'))
if (errors.length) console.log(`errors:\n${[...new Set(errors)].join('\n')}`)
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
