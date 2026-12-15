# AlfaKit for Laravel Rust

Admin panels for [Laravel Rust](https://laravel.com/rust), drawn by AlfaKit's React, Vue or Svelte
renderer.

[![CI](https://github.com/alfasixbh/alfakit-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/alfasixbh/alfakit-rust/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/alfakit.svg)](https://crates.io/crates/alfakit)
[![docs.rs](https://img.shields.io/docsrs/alfakit)](https://docs.rs/alfakit)
[![MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE.md)
![Status: beta](https://img.shields.io/badge/status-beta-F47A22.svg)

> **Beta.** This is 0.2.3: React, Vue and Svelte, and SQLite, PostgreSQL, MySQL and MariaDB. The API can change between 0.x releases, and part of
> the PHP package is not ported yet (see [Feature status](#feature-status)). Try it, and please
> report what breaks.

## What it is

[AlfaKit](https://alfakit.dev) is an admin panel builder for Laravel by
[Alfa Six](https://alfasixbh.com). Its PHP package describes panels, resources, forms, tables,
actions and widgets and sends them to the browser as JSON (the **schema contract**); a thin
renderer package (`@alfakit/react`, `@alfakit/vue`, `@alfakit/svelte`) draws that JSON with
shadcn components through Inertia.

This crate is the same server side for Laravel Rust. You describe the panel in Rust; the crate
sends the same JSON as the PHP package, checked against golden fixtures exported from it, so the
unchanged `@alfakit/react`, `@alfakit/vue` or `@alfakit/svelte` draws it. Validation,
authorisation and queries stay in Rust on the server. The PHP package is the reference: method
names are its names in snake_case (`max_length`, `searchable`, `record_actions`), so the PHP docs
map one to one.

## Requirements

- Rust 1.99 or newer (edition 2024)
- Laravel Rust 0.3 (`laravel-rust = "0.3"`) and the Laravel installer with Laravel Rust support
- Node and npm, for the frontend build
- SQLite, PostgreSQL or MySQL, as your application already uses

## Install

```bash
laravel new my-app --rust
cd my-app
cargo add alfakit
```

The database driver is chosen on `laravel-rust`, as your application already does
(`database-sqlite`, `database-postgres` or `database-mysql`); the crate picks it up from there.

### Databases

SQLite, PostgreSQL and MySQL are tested in CI (PostgreSQL 17, MySQL 8, MariaDB 11). Search is
case-insensitive everywhere (`ilike` on PostgreSQL), and `%`, `_` and `\` typed into a search
match only themselves. Points to know:

- **MariaDB:** use a `mariadb://` URL (`DATABASE_URL=mariadb://root@127.0.0.1:3306/app`). With
  `mysql://`, Laravel Rust writes MySQL 8's upsert syntax, which MariaDB rejects (the database
  session and cache stores use it).
- **Casts:** SQLite and MySQL store booleans as `0`/`1` and JSON as text, and MySQL returns
  `date` columns like date-times. Declare them on the source:
  `TableSource::new("posts").cast("is_featured", Cast::Boolean).cast("meta", Cast::Json).cast("published_on", Cast::Date)`.
  `make:alfakit-resource --generate` writes these for you.
- **Types:** dates, times, timestamps and decimals read as text (`2026-01-05`,
  `2026-01-05 10:30:00`, `09:15:00`, `12.50`) on every database, as SQLite and Eloquent give
  them; timestamps are read in UTC.
- **Sorting:** PostgreSQL puts `null` last when sorting up, SQLite and MySQL first (as in the
  PHP package, which doesn't change it either).

Register AlfaKit's commands in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(alfakit::AlfakitServiceProvider);
    })
    // .with_migrations(…), .with_auth(…), .with_routing(…) as before
```

Then run the installer:

```bash
laravel alfakit:install      # --renderer=react|vue|svelte --panel=<id> --path=<path> --brand=<name> --force --no-npm
```

It adds the renderer and the stylesheet to the Vite build, writes the panel's entry
(`resources/js/alfakit/app.tsx` for React, `app.ts` for Vue and Svelte) and root view
(`resources/views/alfakit.html`), and writes the panel module `src/admin/mod.rs`, routed from
`src/routes/web.rs`:

```rust
Panel::<User>::new("admin")
    .path("admin")
    .brand("My App")
    .root_view("alfakit")
    .login()
    .password_reset()
    .profile(update_profile)
    .routes(route);
```

The panel has its own sign-in, password reset and profile pages. Running the installer again
changes nothing.

### Renderers

`--renderer` picks the package that draws the panel: `react` (`@alfakit/react`), `vue`
(`@alfakit/vue`) or `svelte` (`@alfakit/svelte`). Without it, the installer reads `package.json`:
an AlfaKit renderer it already requires, else its Inertia adapter (`@inertiajs/vue3`,
`@inertiajs/svelte`, `@inertiajs/react`), else React. The Laravel Rust starter is React only, so
for Vue or Svelte pass the option once:

```bash
laravel alfakit:install --renderer=vue
```

It adds the framework, its Inertia adapter and its Vite plugin (`vue()` or `svelte()`, next to the
starter's `react()`) and, for Svelte, a `svelte.config.js`. The panel loads its own entry through
its own root view, so the application's React pages keep working. The new Inertia adapter is pinned
to the `@inertiajs/core` version the starter installed: two copies of it would give AlfaKit a
router the page never started. `alfakit:doctor` checks the setup of the renderer in use, that one
included. All three renderers run the same browser tests in CI.

## Quick start

```bash
laravel migrate && laravel db:seed                    # the starter's users table and test user
laravel make:alfakit-resource Post --generate         # form and table read from the posts table
npm run build
laravel serve
```

Open `/admin/login` and sign in with a row of `users` (the starter's seeder creates
`test@example.com` / `password`).

### Generators

| Command | What it writes |
| --- | --- |
| `alfakit:install [--renderer=react\|vue\|svelte] [--panel=admin] [--path=] [--brand=] [--force] [--no-npm]` | The frontend setup for the renderer and a panel with its sign-in page |
| `make:alfakit-panel <id> [--path=] [--brand=] [--force]` | Another panel, with its own sign-in page |
| `make:alfakit-resource <Name> [--panel=admin] [--table=] [--generate] [--soft-deletes] [--view] [--nested=<Parent>] [--force]` | A resource, registered on the panel; `--generate` reads the table's columns (below) |
| `make:alfakit-relation-manager <Resource> <relationship> [--table=] [--foreign-key=] [--panel=admin] [--force]` | A relation manager |
| `make:alfakit-page <Name> [--panel=admin] [--force]` | A custom page, registered on the panel |
| `make:alfakit-widget <Name> [--panel=admin] [--force]` | A stats widget |
| `alfakit:doctor [--strict]` | Checks the setup and says how to fix each failure |

`--generate` picks each column's field, table column and entry the way the PHP generator does:

| Column | Form field | Table column | Filter | View entry |
| --- | --- | --- | --- | --- |
| foreign key (`user_id`, or a constraint) | `Select::make("user_id").relationship("user").searchable().preload()` | `TextColumn::make("user.name").searchable().sortable()` | `SelectFilter` on the relationship | `TextEntry` of `user.name` |
| `boolean`, `tinyint(1)`, `is_…`/`has_…` | `Toggle` (`Cast::Boolean`) | `IconColumn::boolean()` | `TernaryFilter` | `IconEntry::boolean()` |
| `json`, `jsonb` | `KeyValue` (`Cast::Json`) | left out | | `KeyValueEntry` |
| text named `body`, `content`, `…_html` | `RichEditor` | left out¹ | | `TextEntry::html(true)` |
| other text | `Textarea` | left out¹ | | `TextEntry` |
| `date` | `DatePicker` (`Cast::Date`) | `date()`, sortable | | `date()` |
| `datetime`, `timestamp` | `DateTimePicker` | `date_time()`, sortable (`created_at`/`updated_at` hidden) | | `date_time()` |
| `time` | `TimePicker` | searchable | | `TextEntry` |
| integer | `TextInput::integer()` | `numeric()`, sortable | | `numeric()` |
| decimal, float | `TextInput::numeric()` | `numeric()`, sortable | | `numeric()` |
| string named `…email…` / `…_url` | `TextInput::email()` / `url()` | searchable | | `TextEntry` |
| string named like an image (`avatar`, `photo`, `logo`…) | `FileUpload::image()` | `ImageColumn` | | `ImageEntry` |
| string named `…color…`/`…colour…` | `ColorPicker` | `ColorColumn` | | `ColorEntry` |
| other string | `TextInput::max_length(n)` | searchable (sortable for `name`, `title`, `email`, `slug`) | | `TextEntry` |
| `password` | left out | left out | | left out |

¹ Long text is listed (tags stripped, 50 characters) only when the table would otherwise show nothing but keys and timestamps, like a comment's `post_id` and `body`.

Non-null columns get `required()`, literal defaults `default(…)`, and `deleted_at` soft deletes
with the trashed filter and the restore and force-delete bulk actions. Text, email and URL
columns with a unique index get `.unique("table", "column")` on resource pages, and image
columns `FileUpload::make(…).image().disk("public")`. Not generated (unlike PHP): `unique()` on
integer columns and in relation manager forms, enum selects (Laravel Rust has no model casts or
enums to read), and the optional date range filter. SQLite reports JSON columns as `text`, so they get a
`Textarea` there.

A resource in full:

```rust
use std::sync::Arc;

use alfakit::prelude::*;

pub struct PostResource;

impl Resource for PostResource {
    fn slug(&self) -> &str { "posts" }
    fn model_label(&self) -> &str { "Post" }
    fn plural_model_label(&self) -> &str { "Posts" }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(TableSource::new("posts"))
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new().schema(schema![
            TextInput::make("title").required().max_length(255),
            Select::make("status").options([("draft", "Draft"), ("published", "Published")]).required(),
            Textarea::make("body"),
        ])
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
            .columns(columns![
                TextColumn::make("title").searchable().sortable(),
                TextColumn::make("status").badge(),
            ])
            .paginated([10, 25, 50])
    }
}
```

## Feature status

| Area | Status |
| --- | --- |
| Resources (list, create, edit, view, delete), authorisation, nested resources | Ported |
| Tables: columns, filters, search, sort, pagination, grouping, summaries, bulk actions, editable columns | Ported |
| Actions and modals, prebuilt record and bulk actions, notifications (toasts and the database bell) | Ported |
| Form fields (25 types, including repeaters, builders, uploads and rich editors), layout components, infolists | Ported |
| Relation managers (has-many, belongs-to-many), widgets and dashboard filters, custom pages | Ported |
| Panel configuration: themes, colours, fonts, navigation, user menu, several panels, global search, command palette | Ported |
| Authentication: sign-in, registration, password reset, profile | Ported |
| Languages and RTL: 13 language packs, switcher, translated text and dates | Ported, Laravel's validation messages included (Laravel Lang's lines) |
| Generators | Partial: install, panel, resource, relation manager, page, widget, doctor |
| Renderers: React, Vue and Svelte (`alfakit:install --renderer`) | Tested: every browser script runs against each in CI |
| MFA, email verification, tenancy, import and export, plugins, clusters, real-time broadcasting | Not yet |

The full list is on the [feature parity page](https://alfakit.dev/docs/rust/parity).

### Differences from the PHP package

- Resources read and write through a `DataSource` (usually a `TableSource` over one table), not
  Eloquent models; relationships are declared on the source.
- Closures receive what they need as arguments (`&Scope`, `&Record`, `&mut StateUpdate`) instead
  of PHP's injected `$record`, `$get` and `$set`; schemas are built per request.
- Authorisation is `Resource::can()` per ability, not policies. Validation uses Laravel Rust's
  rules, with Laravel Lang's messages in the request's language.
- The panel advertises only the internal endpoints it serves; deferred schemas, table totals,
  saved views, spreadsheet cells, undo, saved dashboard layouts, edit conflicts, chunked uploads
  and customisable shortcuts are not served yet, and the renderer hides them.
- Text and dates follow the request's language (the switcher's pick, else the browser's, else
  the panel's default): AlfaKit's strings from its 13 language packs, dates with Carbon's
  month and day names (`مارس 3, 2026`), and Laravel's validation messages from Laravel Lang
  (`حقل العنوان مطلوب.`).

[`PORTING.md`](PORTING.md) lists every known divergence and what is not ported yet.

## Documentation

- [AlfaKit for Laravel Rust](https://alfakit.dev/rust)
- [Introduction](https://alfakit.dev/docs/rust/introduction), [installation](https://alfakit.dev/docs/rust/installation), [resources](https://alfakit.dev/docs/rust/resources), [forms](https://alfakit.dev/docs/rust/forms), [tables](https://alfakit.dev/docs/rust/tables), [generators](https://alfakit.dev/docs/rust/generators), [feature parity](https://alfakit.dev/docs/rust/parity)
- API reference on [docs.rs](https://docs.rs/alfakit)
- The [PHP documentation](https://alfakit.dev/docs) for concepts the port shares

## Contributing

The repository is a Cargo workspace: the crate in `crates/alfakit` and a Laravel Rust
application in `playground` that uses it (see [`playground/README-ALFAKIT.md`](playground/README-ALFAKIT.md)).
[`PORTING.md`](PORTING.md) has the design rules. Before a pull request:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --features alfakit/sqlite -- -D warnings
cargo test --workspace --all-targets --features alfakit/sqlite
cargo test --doc -p alfakit --features sqlite
# The database tests on a server (a scratch database per test; see PORTING.md):
ALFAKIT_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/alfakit_rust_scratch \
    cargo test -p alfakit --tests --features sqlite,postgres,mysql
```

A change to the JSON the crate sends must match the PHP package's: the golden fixtures in
`crates/alfakit/tests/fixtures` are exported from it. `scripts/acceptance/install.sh [dir] [port]
[react|vue|svelte]` installs the crate into a fresh `laravel new --rust` application and walks the
panel in Chrome. `scripts/renderer-playground.sh vue|svelte` sets up a copy of the playground drawn
by another renderer, and `scripts/browser-tests.sh <dir> <port>` runs the browser scripts against
it, as CI does for each renderer.

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## Licence

MIT. See [LICENSE.md](LICENSE.md).
