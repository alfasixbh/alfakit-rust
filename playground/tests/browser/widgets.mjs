// The dashboard's widgets and the posts' relation managers in Chrome:
//   node tests/browser/widgets.mjs http://127.0.0.1:8000
// Expects a freshly seeded database (`laravel migrate:fresh --seed`). Uses Playwright from the
// AlfaKit monorepo (PLAYWRIGHT_FROM, default ../alfakit/e2e).
import { createRequire } from 'node:module'

const base = process.argv[2] ?? 'http://127.0.0.1:8000'
const require = createRequire(`${process.env.PLAYWRIGHT_FROM ?? `${process.env.HOME}/Herd/alfakit/e2e`}/package.json`)
const { chromium } = require('@playwright/test')
const browser = await chromium.launch({ channel: 'chrome' })
const page = await browser.newPage()
const errors = []
page.on('pageerror', (error) => errors.push(error.message))
// The cross-parent checks expect a 404: those are not errors.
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
const stat = (label) => page.locator('[data-slot="card"]').filter({ hasText: label }).first()
const waitFor = async (condition, what) => {
  for (let i = 0; i < 50; i++) {
    if (await condition()) return
    await page.waitForTimeout(100)
  }
  throw new Error(`timed out: ${what}`)
}
const tableRows = (scope) => scope.locator('tbody tr').evaluateAll((trs) => trs.map((tr) => tr.cells[0]?.innerText.trim()))
const pageProps = () => page.evaluate(() => window.history.state?.page?.props)
// The chart's data: in the page once rendered in place, else from the lazy load.
const chartData = async () => {
  const props = await pageProps()
  const grid = (props?.page?.content ?? []).find((block) => block.type === 'Widgets')
  const chart = grid?.widgets.find((widget) => widget.id === 'posts-by-status')

  return JSON.stringify(chart?.data ?? props?.alfakitLazy?.['widget:posts-by-status']?.data ?? null)
}
// An Inertia partial reload of `only`, with extra headers; returns the response's props.
const partial = (url, only, headers = {}) =>
  page.evaluate(
    async ({ url, only, headers }) => {
      const version = window.history.state?.page?.version ?? ''
      const response = await fetch(url, { headers: { 'X-Inertia': 'true', 'X-Inertia-Version': version, 'X-Inertia-Partial-Component': 'Alfakit/Page', 'X-Inertia-Partial-Data': only, Accept: 'text/html, application/xhtml+xml', ...headers } })
      return (await response.json()).props
    },
    { url, only, headers },
  )
const pageToken = () => page.evaluate(() => window.history.state?.page?.props?.page?.token)
const post = (body) =>
  page.evaluate(async (body) => {
    const xsrf = decodeURIComponent((document.cookie.split('; ').find((row) => row.startsWith('XSRF-TOKEN=')) ?? '').split('=')[1] ?? '')
    const response = await fetch('/admin/_alfakit/actions', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrf, Accept: 'application/json' }, body: JSON.stringify(body) })
    return response.status
  }, body)

await check('sign in lands on the dashboard', async () => {
  await page.goto(`${base}/admin/login`)
  await page.getByLabel(/email/i).fill('admin@example.com')
  await page.getByLabel(/^password/i).fill('password')
  await page.getByRole('button', { name: /sign in/i }).click()
  await page.waitForURL(/\/admin$/)
  await page.getByRole('heading', { name: 'Dashboard' }).waitFor()
})

await check('lazy stats load', async () => {
  await stat('Featured').waitFor({ timeout: 5000 })
  const posts = await stat('All time').innerText()
  if (!posts.includes('12')) throw new Error(posts)
})

await check('chart renders', async () => {
  await page.getByText('Posts per status').waitFor({ timeout: 5000 })
  await page.locator('canvas').first().waitFor({ timeout: 5000 })
})

await check('chart filter reloads the chart', async () => {
  await waitFor(async () => (await chartData()) !== 'null', 'chart data after the lazy load')
  const before = await chartData()
  const select = page.locator('select').filter({ has: page.locator('option', { hasText: 'Featured only' }) })
  await select.selectOption('featured')
  await page.waitForURL(/widgetFilters/)
  await waitFor(async () => (await select.inputValue()) === 'featured', 'filter kept')
  await page.locator('canvas').first().waitFor()
  await waitFor(async () => (await chartData()) !== before, `new data (was ${before})`)
})

await check('poll refreshes only the named widgets', async () => {
  const props = await partial('/admin', 'alfakitPoll', { 'X-Alfakit-Poll': 'widget:post-stats, widget:unknown' })
  const keys = Object.keys(props.alfakitPoll ?? {})
  if (keys.join() !== 'widget:post-stats' || props.page) throw new Error(JSON.stringify(Object.keys(props)) + keys.join())
  if (!props.alfakitPoll['widget:post-stats'].stats?.length) throw new Error('no stats')
})

await check('table widget pages apart from the page', async () => {
  const widget = page.locator('[data-slot="card"], section, div').filter({ has: page.getByText('Latest posts', { exact: true }) }).last()
  await waitFor(async () => (await tableRows(page)).includes('Post 12'), 'first page')
  await page.getByRole('button', { name: '2', exact: true }).click()
  await page.waitForURL(/latest-posts_page=2/)
  await waitFor(async () => (await tableRows(page)).includes('Post 7'), 'second page')
  if (!widget) throw new Error('no widget')
})

await check('table widget searches', async () => {
  await page.getByPlaceholder('Search').fill('Post 11')
  await page.waitForURL(/latest-posts_search=Post/)
  await waitFor(async () => {
    const rows = await tableRows(page)
    return rows.length === 1 && rows[0] === 'Post 11'
  }, 'one row')
})

await check('dashboard filters apply to the widgets', async () => {
  await page.goto(`${base}/admin`)
  await stat('All time').waitFor()
  await page.getByRole('combobox', { name: 'Status' }).click()
  await page.getByRole('option', { name: 'Draft' }).click()
  await page.getByRole('button', { name: 'Apply filters' }).click()
  await waitFor(async () => (await stat('All time').innerText()).includes('4'), 'draft posts')
  await page.reload()
  await waitFor(async () => (await stat('All time').innerText().catch(() => '')).includes('4'), 'kept in the session')
})

await check('dashboard filters reset', async () => {
  await page.getByRole('button', { name: 'Reset', exact: true }).click()
  await waitFor(async () => (await stat('All time').innerText()).includes('12'), 'all posts')
})

await check('relation manager lists the post comments', async () => {
  await page.goto(`${base}/admin/posts/1/edit`)
  await waitFor(async () => (await tableRows(page)).includes('First!'), 'comments')
  const rows = await tableRows(page)
  if (rows.includes('Looking forward to the review.')) throw new Error('another post comment listed')
})

await check('create comment: validation', async () => {
  await page.getByRole('button', { name: 'New comment' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('button', { name: 'Create', exact: true }).click()
  await dialog.getByText('The body field is required.').waitFor({ timeout: 5000 })
})

await check('create comment', async () => {
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('textbox', { name: 'Body' }).fill('Written in Chrome')
  await dialog.getByRole('button', { name: 'Create', exact: true }).click()
  await toast('Created')
  await waitFor(async () => (await tableRows(page)).includes('Written in Chrome'), 'new comment')
})

await check('edit comment', async () => {
  const row = page.locator('tbody tr').filter({ hasText: 'Written in Chrome' })
  await row.getByRole('button', { name: 'Edit' }).click()
  const dialog = page.getByRole('dialog')
  const body = dialog.getByRole('textbox', { name: 'Body' })
  if ((await body.inputValue()) !== 'Written in Chrome') throw new Error('not filled')
  await body.fill('Edited in Chrome')
  await dialog.getByRole('button', { name: 'Save', exact: true }).click()
  await toast('Saved')
  await waitFor(async () => (await tableRows(page)).includes('Edited in Chrome'), 'edited comment')
})

await check('delete comment', async () => {
  const row = page.locator('tbody tr').filter({ hasText: 'Edited in Chrome' })
  await row.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click()
  await toast('Deleted')
  await waitFor(async () => !(await tableRows(page)).includes('Edited in Chrome'), 'deleted')
})

await check('poll refreshes a relation manager', async () => {
  const props = await partial('/admin/posts/1/edit', 'alfakitPoll', { 'X-Alfakit-Poll': 'relationManager:comments' })
  const keys = Object.keys(props.alfakitPoll ?? {})
  if (keys.join() !== 'relationManager:comments') throw new Error(keys.join())
  if (!props.alfakitPoll['relationManager:comments'].table?.records?.length) throw new Error('no rows')
})

await check('another post comment is refused', async () => {
  // Comment 3 belongs to post 2: the token names post 1, so it is not found.
  const token = await pageToken()
  const status = await post({ token, component: 'relationManager:comments', action: 'delete', record: 3 })
  if (status !== 404) throw new Error(String(status))
})

await check('tags: belongs-to-many with pivot', async () => {
  await page.getByRole('tab', { name: 'Tags' }).click()
  await waitFor(async () => (await tableRows(page)).includes('rust'), 'tags')
  await page.locator('tbody tr').filter({ hasText: 'rust' }).getByText('main').waitFor()
})

await check('attach tag', async () => {
  await page.getByRole('button', { name: 'Attach' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('combobox').click()
  // Vue and Svelte focus the search box a moment after the list opens.
  await page.waitForFunction(() => document.activeElement?.tagName === 'INPUT')
  // The record select is searchable, as in PHP: typing asks `schema/options` about the modal form.
  const searched = page.waitForResponse((response) => response.url().includes('/_alfakit/schema/options') && response.url().includes('search=ph'))
  // Awaited below; a click that fails first must not leave it rejecting unhandled.
  searched.catch(() => {})
  await page.keyboard.type('ph')
  const response = await searched
  if (response.status() !== 200) throw new Error(`options ${response.status()}`)
  const options = (await response.json()).options.map((option) => option.label)
  if (options.join() !== 'php') throw new Error(`options: ${options.join()}`)
  await page.getByRole('option', { name: 'php' }).click()
  await dialog.getByRole('button', { name: 'Attach', exact: true }).click()
  await toast('Attached')
  await page.getByRole('tab', { name: 'Tags' }).click()
  await waitFor(async () => (await tableRows(page)).includes('php'), 'attached')
})

await check('detach tag', async () => {
  await page.locator('tbody tr').filter({ hasText: 'php' }).getByRole('button', { name: 'Detach' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Detach', exact: true }).click()
  await toast('Detached')
  await page.getByRole('tab', { name: 'Tags' }).click()
  await waitFor(async () => !(await tableRows(page)).includes('php'), 'detached')
})

await check('list page header widgets', async () => {
  await page.goto(`${base}/admin/posts`)
  await stat('In review').waitFor({ timeout: 5000 })
  if (!(await stat('Drafts').innerText()).includes('4')) throw new Error(await stat('Drafts').innerText())
  await page.locator('tbody tr').first().waitFor()
})

await check('nested resource: list under the parent', async () => {
  await page.goto(`${base}/admin/posts/1/comments`)
  await waitFor(async () => (await tableRows(page)).includes('First!'), 'post 1 comments')
  const rows = await tableRows(page)
  if (rows.includes('Looking forward to the review.')) throw new Error('another post comment listed')
  await page.getByRole('link', { name: 'Post 1' }).first().waitFor()
})

await check('nested resource: create', async () => {
  await page.getByRole('link', { name: 'New comment' }).click()
  await page.waitForURL(/\/admin\/posts\/1\/comments\/create$/)
  await page.getByRole('button', { name: 'Create', exact: true }).click()
  await page.getByText('The body field is required.').waitFor({ timeout: 5000 })
  await page.getByRole('textbox', { name: 'Body' }).fill('Nested in Chrome')
  await page.getByRole('button', { name: 'Create', exact: true }).click()
  await page.waitForURL(/\/admin\/posts\/1\/comments\/\d+\/edit$/)
  await toast('Created')
})

await check('nested resource: edit', async () => {
  await page.getByRole('textbox', { name: 'Body' }).fill('Nested and edited')
  await page.getByRole('button', { name: 'Save changes', exact: true }).click()
  await toast('Saved')
  await page.goto(`${base}/admin/posts/1/comments`)
  await waitFor(async () => (await tableRows(page)).includes('Nested and edited'), 'edited')
})

await check('nested resource: delete', async () => {
  await page.locator('tbody tr').filter({ hasText: 'Nested and edited' }).getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click()
  await toast('Deleted')
  await waitFor(async () => !(await tableRows(page)).includes('Nested and edited'), 'deleted')
})

await check('nested resource: wrong parent and no top-level pages', async () => {
  // Comment 3 belongs to post 2.
  for (const url of ['/admin/posts/1/comments/3/edit', '/admin/posts/99/comments', '/admin/comments', '/admin/posts/1/authors']) {
    const response = await page.request.get(`${base}${url}`)
    if (response.status() !== 404) throw new Error(`${url}: ${response.status()}`)
  }
  const token = await pageToken()
  const status = await post({ token, action: 'delete', record: 3 })
  if (status !== 404) throw new Error(`delete another post comment: ${status}`)
})

await browser.close()
console.log(results.join('\n'))
if (errors.length) console.log('BROWSER ERRORS\n' + [...new Set(errors)].join('\n'))
process.exit(results.some((line) => line.startsWith('FAIL')) || errors.length ? 1 : 0)
