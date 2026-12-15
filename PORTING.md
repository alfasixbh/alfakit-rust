# Porting AlfaKit to Laravel Rust: working notes for contributors and agents

AlfaKit's server side (PHP, `~/Herd/alfakit/packages/alfakit`, read its `CLAUDE.md`) is
ported to this crate, area by area; what is left is listed under "Not ported yet" below. The
browser side is shared: `@alfakit/react`, `@alfakit/vue` and `@alfakit/svelte` from npm render
whatever JSON the server sends; all three are tested with the crate (see "Renderers"). **The
PHP package is the reference**: same JSON keys, same endpoints, same behaviour. The schema contract's TypeScript types are in
`~/Herd/alfakit/packages/core/src/schema`.

## Layout

- `crates/alfakit/src`: the library.
  - `scope.rs` (per-request context), `record.rs`, `source.rs` (`DataSource`, `TableSource`),
    `component.rs` (`Component`, `Field` traits), `validation.rs` (Laravel's runtime `Rules`;
    `validation/messages.rs`: their messages in the request's language).
  - `forms/` (fields, `Form`), `layout/`, `tables/`, `actions/`, `resource.rs`, `panel.rs`,
    `http/` (routes and endpoints), `token.rs`.
  - `i18n.rs` (`Translator`: `scope.t("group.key")`, Laravel's plural rules), `format/` (dates
    as Carbon writes them, numbers, money), `localization.rs` (the request's language).
- `crates/alfakit/lang`: AlfaKit's PHP strings (`<locale>.json`), ICU locale data
  (`locales.json`) and Carbon's date words (`dates.json`), all written by `lang/generate.php`.
- `crates/alfakit/tests`: integration tests; `tests/fixtures/<area>/*.json` are golden JSON
  generated from the PHP package (see each folder's README). Some areas may still be generating.
- `playground/`: a Laravel Rust app using the crate (SQLite by default, or PostgreSQL / MySQL /
  MariaDB through `DB_CONNECTION` and `DATABASE_URL`; seeded `admin@example.com` /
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

Never set a global rustup default. Before a commit, run what CI runs:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --features alfakit/sqlite -- -D warnings
cargo test --workspace --all-targets --features alfakit/sqlite
cargo test --doc -p alfakit --features sqlite
```

The crate targets Laravel Rust 0.3. Its source is in
`~/.cargo/registry/src/index.crates.io-*/laravel-rust-0.3.0`: read it rather than guessing
APIs (its docs are at https://laravel.com/rust/docs).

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
- **Every UI string the server sends is translated**: `scope.t("group.key")` (or
  `t_with` / `choice`) with a key of PHP's `lang/en/*.php`, which `lang/generate.php` copies
  into `lang/<locale>.json`; keep the keys in one place per module. Renderer strings go to the
  client as `alfakit.translations`. Dates go through `format::date` with the scope's
  `formatting.locale` (`translated_format`, `iso_format_in`, `diff_for_humans_in`).
- Errors from a form go back through the panel's own session key (see `http/mod.rs`
  `back_with_errors`); flash with `Inertia::flash`.
- Public builder API mirrors the PHP names in snake_case (`max_length`, `searchable`,
  `record_actions`), so docs map one to one.
- Every public item gets a doc comment; no `unwrap()` on request data.

## Known divergences from the PHP package

Deliberate or structural; keep them in step with the docs site's `docs/rust/parity` page.

- **Data sources, not models.** A resource reads and writes through a `DataSource`, usually a
  `TableSource` over one table. Relationships (`belongs_to`, `has_many`, `belongs_to_many`)
  are declared on the source; only declared names reach SQL. Relationship aggregates
  (`counts()`, `sum()`) are not ported: return them from the source as attributes.
- **Rust names and closures.** Methods are snake_case; closures receive what they need as
  arguments (`&Scope`, `&Record`, `&mut StateUpdate`, `ActionCall`) instead of PHP's injected
  `$record`, `$get`, `$set`. Schemas are built per request from the `Scope`. Where PHP has
  optional parameters, Rust takes an `Option` (`money(Some("EUR"))`).
- **Authorisation** is `Resource::can()` per ability, not Laravel policies.
- **Validation** uses Laravel Rust's rules; messages follow the request's language (see
  "Validation messages" below). `unique(table, column)` takes the table and column (PHP reads
  them from the model) and ignores the record on edit pages only; in modals (a row's Edit
  action, a relation manager) it ignores none, so saving a row unchanged there is refused. Laravel's password reset "invalid token" message (`passwords.token` in PHP,
  which AlfaKit's own language files don't have either) is English.
- **Components and tokens.** Relation managers are `relationManager:<relationship>` (PHP: the
  class). `page.class` is `<slug>/<page>` for resource pages; the context token carries
  `{panel, resource, page, record, user, parent}` instead of PHP's page class and parameters
  (it is opaque to clients). URLs are relative.
- **Endpoints.** The panel advertises only the endpoints it serves (PHP always lists every
  one). Not served, and so not advertised: `schemaDeferred`, `tableTotals`, `tableViews`,
  `tableCells`, `pageCall`, `undo`, `dashboardLayout`, `conflicts`, `uploadChunks`,
  `shortcuts` (the renderer then hides the matching feature; keyboard shortcuts work but can't
  be customised). `tests/panel_fixtures.rs` strips them from the PHP fixtures.
- **CSRF.** Laravel Rust 0.3 answers a token mismatch with `403`; panel routes answer `419`
  (with `X-CSRF-Error: token-mismatch`), the status the renderers reload on, as PHP does.
- **Flash data across concurrent requests.** PHP's `PreserveFlashData` re-reads the stored
  session; Laravel Rust's store is private, so `http::middleware::PreserveFlashData` keeps a
  redirect's flash data in the cache for a minute under the session id and puts back what a
  concurrent request lost on the next page visit.
- **Sign-in** is the panel's own page (`.login()`), as in PHP; a second panel created by
  `alfakit:install --panel=<id>` gets its own.
- **Formatting.** Dates use Carbon's month and day names, meridiems, ordinals, `L…` formats
  and relative-time lines for the 13 languages AlfaKit ships (`lang/dates.json`, generated
  from Carbon and checked against Carbon's output by `tests/dates_carbon.rs`); another
  language's dates are English. Numbers and money follow the request's language through
  `LocaleData` (en, de, fr, nl, hi_IN; other languages, Arabic included, use English digits
  and separators where PHP's ICU may not); table summaries are formatted in English. The panel's `currency()` and `timezone()` are
  the defaults of money and dates (`Panel::scope` puts them in the scope's `Formatting`), as
  PHP's `alfakit()->getCurrency()` / `getTimezone()`, unless a column or entry sets its own;
  `TextColumn::money("")` is the panel's currency (PHP's `money()` without one), and the date
  pickers send the panel's timezone. `MoneyInput` uses the panel's currency (and its decimals)
  in its schema, rules, saving and reading, unless it sets `currency()`: forms read records
  through `Field::hydrate_in(record, scope)`, which defaults to `hydrate`. `TextEntry::markdown()`
  is not rendered.
- **Validation messages** follow the request's language (`validation::validate_in`;
  `validate` is English). PHP reads them from the app's `lang/<locale>/validation.php`, which
  AlfaKit's docs have users publish from Laravel Lang (`php artisan lang:add ar`); AlfaKit's
  own packs have none. The crate embeds the same lines: `lang/validation/<locale>.json` for
  every shipped language but English, the keys of Laravel's `validation.php` (`required`,
  `max.string`) from laravel-lang/lang's `locales/<locale>/php.json` (MIT,
  `lang/validation/LICENSE`), written by `lang/generate.php` when `LARAVEL_LANG_PATH` names an
  installed laravel-lang/lang (the same files as the Go port's). Laravel Rust renders a
  failure's message as it fails, so nothing is rewritten afterwards: before validation each
  rule without a message of its own gets the language's line as its `Rule::message`, which
  Laravel Rust fills in with the field's label (`:attribute`, `:Attribute`) and the rule's
  values (`:max`, `:min`, `:date`). The line is picked by the rule's Laravel name: the name
  `FieldRules::add` was given (`max:120` is `max`), `FieldRules::push_as` for rules without a
  listed name (`in` on a list's items, `exists`, `not_in`), else the Laravel Rust rule's kind,
  read from its `Debug` text because `Rule` keeps it private (`validation/messages.rs`
  `rule_name`, pinned by a unit test over every rule AlfaKit builds). Size rules take the
  field's kind as Laravel's `getAttributeType()` does (`numeric`/`integer`/`decimal`, then
  `array`/`list`, else `string`), except Laravel Rust's `min_value`/`max_value`/`between`
  (numeric) and `min_items`/`max_items` (array). AlfaKit's own rules that report Laravel's
  English (`numeric`, `min`, `max`, `in`, dates) reject with `Message` placeholders so the
  line's values are filled in. Covered: form validation (pages, modals, wizard steps),
  editable table cells (and the select column's choice), tags items, the authentication
  pages and the language switcher. The authentication pages label their fields with PHP's
  keys (`auth.register.email`), so English says "The email address field is required." as
  PHP does. Rules Laravel Lang has no line for (`after_today`, `before_today`,
  `today_or_after`, `today_or_before`, `allowed_keys`, `required_keys`, password strength),
  English, and rules with their own message keep Laravel Rust's or AlfaKit's text. Laravel
  Rust capitalises only `:attribute`: a line's `:Other` or `:Values` (Turkish and German lines
  of rules AlfaKit doesn't build) stays unfilled. The `attributes` and `custom` lines are not
  used; tag items are named by the field, as PHP's `TagsInput` names `tags.*`.
- **Translations.** AlfaKit's own messages (key-value locks, builder block limits,
  slider gaps, the icon picker, unavailable uploads, a refused upload type) are translated.
  Plural lines use Laravel's plural rules per language (`i18n::plural_index`); dates use
  Carbon's (Symfony's), which differ for Brazilian Portuguese's zero.
- **Header actions.** `Resource::header_actions()` runs for the list, edit and view pages.
- **Redirects** (PHP 0.2.15's `Url::safeRedirect()`, `html::safe_redirect`). PHP's
  `successRedirectUrl($url, external: true)` is `success_redirect_url_external(url)`. A
  handler's own redirect (`call.redirect()`, `ActionOutcome::redirect`) is the application's
  code, as returning a response is in PHP: it is only sanitised, and like an external success
  URL it gets `409` + `X-Inertia-Location` on an Inertia visit that leaves the origin. The
  Delete and ForceDelete actions' own "back to the list" URL is not checked (PHP: framework
  defaults). PHP's `failureRedirectUrl()` doesn't exist; impersonation and `Page::redirect()`
  are not ported.
- **Colliding routes.** `Panel::routes` panics with `Panel::validate()`'s message (PHP throws
  a `LogicException` at registration). There are no related-records pages, so the check is
  about slugs: resources and pages are found by slug.
- **Extra attributes.** A field's `extra_attributes` / `extra_input_attributes` /
  `extra_field_wrapper_attributes`, a column's header and cell attributes and an action's
  attributes always add to earlier calls (PHP replaces them unless `merge: true`); the merge
  joins `class` and `style` as PHP's `Attributes::merge()` does.
- **DatePicker** reads a value in its `format()` first, then in a stored format
  (`2026-12-05`, `2026-12-05 10:00:00`, `10:00`), where PHP falls back to anything Carbon
  parses; the PHP letters it reads are `Y y m n d j H G h g i s A a`. As in PHP, a picker with a
  date and a time shows its value in its `timezone()` (default the panel's) and stores it in the
  application's (`Formatting::app_timezone`); a stored value with an offset (RFC 3339) is read
  at that offset.
- **Names that collide with Rust**: the layout `Actions` component is `SchemaActions` in the
  prelude; the table's row `Group` is `alfakit::tables::Group`; `Split` is the older name of
  `Flex`.
- **The PHP fixtures** were generated without AlfaKit's translation packs (their French and
  Arabic strings are English), except the infolist entries' locale cases (`de`, `fr`, `ar`
  dates, lists and key-value labels), which the crate matches.
- **Tests.** No PHP-style testing helpers (`livewire()`-like assertions).
- **Databases.** `TableSource` reads rows by trying the types each driver returns, so dates,
  times, timestamps and decimals come back as text (as from PDO): `row_to_map` in
  `source.rs`. MySQL and MariaDB return a `date` like a date-time; `Cast::Date` cuts it (PHP
  gets the date from PDO). Booleans and JSON need `Cast::Boolean` / `Cast::Json` (PHP: model
  casts). Search escapes `%`, `_` and `!` with `!` and says `escape '!'`, as the PHP package
  does (`source::contains`): `ilike` on PostgreSQL, `like` elsewhere. Laravel Rust's
  `contains()` relies on MySQL's default backslash escape, which MySQL 8 drops under
  `NO_BACKSLASH_ESCAPES`. PostgreSQL sorts `null` last (as in PHP).
  MariaDB needs a `mariadb://` URL: with `mysql://` Laravel Rust sends MySQL 8's upsert syntax.
- **Generator.** `--generate` follows `ResourceCodeBuilder` (the table is in the README); it
  writes `unique()` only for text, email and URL columns of resource pages, has no enum or date
  range filter output, and reads MariaDB's JSON columns from
  their `json_valid()` check.
- **Reorder and editable cells.** A user refused `Update` gets no Reorder button (PHP shows it
  and the reorder request fails); editable cells are disabled per record, as PHP's
  `isDisabledForRecord()`.
- **Database refusals.** A `NOT NULL`, unique, foreign key or check violation raised while an
  action runs (a handler, Replicate, a page form's create or save) is a danger notification
  ("The record could not be processed.") and the form keeps its values; PHP gives a 500. Other
  database errors still fail the request.
- **Rate limits.** Login, password confirmation and `Action::rate_limit` use a fixed window from
  the first attempt (PHP's `RateLimiter`), kept in the cache under `alfakit-throttle:*`, not
  Laravel Rust's `rate_limit` (GCRA, which gives back one attempt every `decay / max` seconds).

## Renderers

`alfakit:install --renderer=react|vue|svelte` (`crates/alfakit/src/console/renderer.rs`) writes
the entry, stylesheet and root view for `@alfakit/react`, `@alfakit/vue` or `@alfakit/svelte`, as
the PHP installer's `--adapter` does; without the option it reads `package.json` (an AlfaKit
renderer, else the Inertia adapter, Vue and Svelte before React, else React). The Laravel Rust
starter has no Vue or Svelte kit (`laravel new --rust --vue` is refused: the starter kit options
are PHP only), so for those the installer also adds the framework, its Inertia adapter, its Vite
plugin and (Svelte) `svelte.config.js` beside the starter's React. Each Inertia adapter pins one
exact `@inertiajs/core`, and `@alfakit/core` calls the hoisted one: the installer pins the new
adapter to the installed core version, and `alfakit:doctor` fails when the adapter has a nested
copy (the symptom is `Cannot read properties of undefined (reading 'url')` on the first action).

Proof, run by CI for each renderer:

```bash
cargo build -p alfakit-playground
scripts/renderer-playground.sh vue target/playground-vue     # a copy, set up by alfakit:install
scripts/browser-tests.sh target/playground-vue 8092          # every tests/browser/*.mjs
scripts/acceptance/install.sh "$(mktemp -d)" 8092 vue         # a fresh app, the documented way
```

Browser scripts must stay renderer-neutral: select by role and label, read an input's `value`
property (Vue and Svelte don't mirror it into the attribute), allow spaces around a button's text
(Svelte), wait for focus before typing into a search box that opens (Vue, Svelte), and move the
pointer into a submenu in steps (a jump closes a right-to-left reka-ui submenu).

## Not ported yet

- Form fields `ModalTableSelect` and `MorphToSelect`; saving a multiple `Select`, a
  `CheckboxList` or a `Repeater` into a relationship; `storeFileNamesIn()`; chunked uploads;
  custom rich editor blocks, mentions and plugins; deferred schema loading; moving the uploads
  of a `FileUpload` or an editor inside a `Repeater` or `Builder` item into place.
- Table column layouts (`Split`, `Stack`, `Panel`, `Grid`), `ColumnGroup`, `ViewColumn`, the
  query builder filter, saved views, deferred totals and spreadsheet mode.
- Action undo, `databaseTransaction()`, modal wizard steps, table selects in modals, edit
  conflict detection; import and export.
- Relation groups and `ManageRelatedRecords` pages; relation managers on the view page;
  customisable dashboards (saved layouts) and custom page method calls (`pageCall`).
- Multi-factor authentication and email verification.
- Multi-tenancy, clusters, plugins, real-time broadcasting (the bell polls), PWA, AI features,
  and the PHP package's other commands (user creation, themes, upgrade, eject).

## Running on PostgreSQL, MySQL and MariaDB

- Crate tests: `ALFAKIT_TEST_DATABASE_URL=<scheme>://user:pass@host:port/alfakit_rust_scratch
  cargo test -p alfakit --tests --features sqlite,postgres,mysql`. The URL's database name is a
  prefix: each test application gets `<prefix>_t_<pid>_<n>`, and the first test of a binary
  drops the `<prefix>_t_…` databases earlier runs left. `ALFAKIT_TEST_INIT_SQL` runs on each
  connection (`set session sql_mode = concat(@@sql_mode, ',NO_BACKSLASH_ESCAPES')`). The tests
  that use it: `tables_table`, `tables_columns`, `relations_source`, `database_types`.
- Playground: `DB_CONNECTION=mysql DATABASE_URL=mariadb://root@127.0.0.1:3306/<db>` (or
  `pgsql` with `postgres://…`) before `migrate:fresh --seed`, `serve` and the browser
  scripts; it is built with all three drivers.
- Acceptance: `ACCEPTANCE_DATABASE_URL` and `ACCEPTANCE_SQL` (see `scripts/acceptance/install.sh`).
- On this Mac only use databases named `alfakit_rust_scratch_*` on the DBngin servers, and drop
  them afterwards; the servers hold the owner's other databases.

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
