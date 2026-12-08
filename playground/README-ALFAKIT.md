# AlfaKit on Laravel Rust: proof of concept

A Laravel Rust (0.2, beta) app that serves an AlfaKit panel. The server side is new Rust code in
`src/alfakit`; the browser side is the published `@alfakit/react` 0.2.12, unchanged.

## Run it

```bash
export RUSTUP_TOOLCHAIN=1.100.1
laravel migrate:fresh --seed     # SQLite in database/database.sqlite
npm run build
cargo run -- serve --host 127.0.0.1 --port 8000
```

Open http://127.0.0.1:8000/admin and sign in with the seeded local account, `admin@example.com` /
`password`.

## What works (checked in a browser)

- Sign-in (a small React page of the app's own) and sign-out from AlfaKit's user menu.
- The panel shell: sidebar navigation with the active item, breadcrumbs, theme, user menu.
- Posts list: search (Inertia partial reload), sort by any sortable column, pagination, empty state.
- Create and edit forms: TextInput, Textarea, Select, Toggle; required, max length and allowed-option
  checks, with the messages on the fields; "Created" and "Saved" toasts.
- Delete from the row, with the confirmation modal, back to the same filtered list with "Deleted".
- The context token: every page carries an encrypted description of itself; the internal endpoints
  act on the token, refuse a forged or missing one (400), another user's (403) and an old one (419).

## Where the code is

| File | What it does |
| --- | --- |
| `src/alfakit/mod.rs` | The `Resource` trait an app implements |
| `src/alfakit/schema.rs` | Fields and columns: their schema JSON, defaults and validation |
| `src/alfakit/panel.rs` | The panel and the shared `alfakit` prop |
| `src/alfakit/handlers.rs` | List, create and edit pages; the `_alfakit/actions` and `_alfakit/actions/modal` endpoints |
| `src/alfakit/token.rs` | The encrypted context token |
| `src/admin/posts.rs` | The Posts resource: about 40 lines |

## What the proof of concept answered

- **The schema contract is portable.** Nothing in `@alfakit/react` assumes PHP. The Rust server sends
  the same JSON and the renderer cannot tell the difference.
- **Tables built from the request are possible.** Laravel Rust's query builder takes column names at
  runtime (`col(name)`, `order_by`), and rows can be read without a struct (`AnyRow::try_get`). A
  column from the request is only used when the resource declares it, so nothing else reaches SQL.
- **Validation cannot use Laravel Rust's own rules here.** `#[laravel::input]` structs are fixed at
  compile time, while AlfaKit forms are described at runtime, so the fields validate themselves
  (`Field::validate`) and the errors go back with `Inertia::back_with_errors`.
- **AlfaKit's PHP "closures everywhere" style does not carry over.** Labels, options and rules are
  plain values here; per-record logic would be trait methods.
- **One renderer bug found.** `@alfakit/react` 0.2.12 re-renders forever on a panel that sends no
  notification endpoints (the PHP server always sends them). Fixed in the AlfaKit repo, not released;
  until then `panel.rs` sends the three endpoints.

## Not done

Relationships, filters, bulk actions, file uploads, other field types, authorization policies,
translations, tenancy, plugins, a crate of its own with a `ServiceProvider`, tests. `rustfmt` and
`clippy` are not installed for this toolchain, so the code has not been through them.
