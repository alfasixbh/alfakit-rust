# The AlfaKit playground

A Laravel Rust 0.3 application that uses the `alfakit` crate from this repository (a path
dependency) and the published `@alfakit/react` renderer (Vue and Svelte through `scripts/renderer-playground.sh`). It is where the crate is tried in a
browser and where the browser tests run. It is not published (`publish = false`).

## Run it

```bash
laravel migrate:fresh --seed     # SQLite in database/database.sqlite
npm install && npm run build
cargo run -- serve --host 127.0.0.1 --port 8000
```

Open http://127.0.0.1:8000/admin and sign in with the seeded local account
`admin@example.com` / `password`. `/team` is a second panel with its own sign-in page.

The public demo (https://demo-rust.alfakit.dev) is this playground with `DEMO_MODE=true` and
the `demo` seeder: see [DEMO.md](DEMO.md).

## What is in it

| File | What it shows |
| --- | --- |
| `src/admin/mod.rs` | Both panels: navigation, themes, languages (English and Arabic), the authentication pages, profile, notifications, global search |
| `src/admin/posts.rs` | A full resource: table with filters, grouping, summaries and bulk actions; form; view page; relation managers (tags, comments) |
| `src/admin/comments.rs` | A resource nested under posts (`/admin/posts/{post}/comments`) |
| `src/admin/drafts.rs` | The layout components in a real form: wizard and tabs |
| `src/admin/showcase.rs` | One of each form field |
| `src/admin/dashboard.rs` | Stats, chart and table widgets with dashboard filters |
| `src/admin/reports.rs` | A custom page |

## Browser tests

`tests/browser/*.mjs` drive Chromium through Playwright against a running playground. They load
`@playwright/test` from the directory in `PLAYWRIGHT_FROM` (default: `~/Herd/alfakit/e2e`, the
PHP repository's end-to-end folder); any folder with `@playwright/test` installed works. Run each
against a freshly migrated and seeded database, one at a time (they change data, and signing in
repeatedly trips the login throttle, so clear the `cache` table between runs):

```bash
laravel migrate:fresh --seed && sqlite3 database/database.sqlite "delete from cache"
node tests/browser/actions.mjs http://127.0.0.1:8000
```

`scripts/browser-tests.sh [dir] [port]` (from the repository root) does that for every script and
stops the server it starts. The same scripts run against the Vue and Svelte renderers on a copy of
the playground that `alfakit:install --renderer=<name>` set up:

```bash
scripts/renderer-playground.sh vue target/playground-vue && scripts/browser-tests.sh target/playground-vue 8092
```

CI runs them the same way for each renderer (see `.github/workflows/ci.yml`).
