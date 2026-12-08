# Porting AlfaKit to Laravel Rust: working notes for contributors and agents

AlfaKit's server side (PHP, `~/Herd/alfakit/packages/alfakit`, read its `CLAUDE.md`) is being
ported to this crate. The browser side is shared: `@alfakit/react` (and Vue, Svelte) from npm
render whatever JSON the server sends. **The PHP package is the reference**: same JSON keys,
same endpoints, same behaviour. The schema contract's TypeScript types are in
`~/Herd/alfakit/packages/core/src/schema`.

## Layout

- `crates/alfakit/src`: the library.
  - `scope.rs` (per-request context), `record.rs`, `source.rs` (`DataSource`, `TableSource`),
    `component.rs` (`Component`, `Field` traits), `validation.rs` (Laravel's runtime `Rules`).
  - `forms/` (fields, `Form`), `layout/`, `tables/`, `actions/`, `resource.rs`, `panel.rs`,
    `http/` (routes and endpoints), `token.rs`.
- `crates/alfakit/tests`: integration tests; `tests/fixtures/<area>/*.json` are golden JSON
  generated from the PHP package (see each folder's README). Some areas may still be generating.
- `playground/`: a Laravel Rust app using the crate (SQLite, seeded `admin@example.com` /
  `password`). `playground/tests/browser/smoke.mjs` walks the Posts resource in Chrome.

## Toolchain (this Mac)

```bash
export RUSTUP_TOOLCHAIN=1.100.1 PATH="/Users/faizan/Work/Shopify_Codex/work/rust-toolchain/cargo/bin:$HOME/.laravel/bin:$PATH"
cargo check -p alfakit --features sqlite      # the crate alone
cargo test -p alfakit --features sqlite
cargo build                                   # crate + playground
cd playground && laravel migrate:fresh --seed && npm run build
../target/debug/alfakit-playground serve --host 127.0.0.1 --port <yours>
node tests/browser/smoke.mjs http://127.0.0.1:<yours>
```

Never set a global rustup default. `rustfmt`/`clippy` are not installed. Laravel Rust's
source is in `~/.cargo/registry/src/index.crates.io-*/laravel-rust-*-0.2.0`: read it rather
than guessing APIs (its `docs` are at https://laravel.com/rust/docs).

## Design rules

- **Build per request.** `Resource::form(&Scope)` / `table(&Scope)` build the schema for the
  request's scope (operation, record, user, state). PHP closures that depend on these become
  plain code. Store callbacks (`Arc<dyn Fn …>`) only for what runs per row or later (cell
  formatting, row visibility, option search, action handlers, `afterStateUpdated`).
- **No request state in shared definitions**; no globals (each panel's routes capture an
  `Arc<Panel<U>>`). Several panels and any user type (`HasPanelUser`) must keep working.
- **Match the PHP JSON exactly** (key names, omitted defaults vs `null`); compare against the
  fixtures as parsed JSON. When a fixture and the TS types disagree, the fixture wins.
- **Only allowlisted column names reach SQL** (declared columns/relations), never request text.
- **Every UI string the server sends is English by default and translatable later**: keep them
  in one place per module (a `const` or a `t("key", "English")` helper once i18n lands).
- Errors from a form go back through the panel's own session key (see `http/mod.rs`
  `back_with_errors`); flash with `Inertia::flash`.
- Public builder API mirrors the PHP names in snake_case (`max_length`, `searchable`,
  `record_actions`), so docs map one to one.
- Every public item gets a doc comment; no `unwrap()` on request data.

## Working in parallel

Each agent works in its own git worktree and branch of this repo:

```bash
cd ~/Herd/alfakit-rust && git worktree add ../alfakit-rust-<area> -b port/<area>
```

Stay inside your area's files. If you must touch a shared file (`lib.rs`, `prelude`,
`http/mod.rs`, `panel.rs`, `component.rs`), keep the change small and say so in your report.
Commit on your branch with author `faizanakbar10 <faizanakbar10@users.noreply.github.com>` and
no attribution lines. Never push, never publish, never create GitHub repos. Use your own port
for the playground server and stop it when done. The PHP repo `~/Herd/alfakit` is read-only for
you (git status must stay clean there).
