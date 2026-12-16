# Changelog

All notable changes to the `alfakit` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
adheres to [Semantic Versioning](https://semver.org/). While the version is 0.x, a minor release
(0.2, 0.3) may change the API.

## [Unreleased]

## [0.2.5] - 2026-12-16

### Added

- `Panel::slot(name, html)`: HTML in one of the renderers' named slots (`auth.login.form.before`,
  `sidebar.footer`, `topbar.end`…), built for each visit from the user, language and path, as
  PHP's `Panel::slot()` with a view. It sits next to the footer credit in `alfakit.slots`.

### Fixed

- The sign-in throttle counts wrong passwords per email *and client IP* (`email|ip`), as PHP's
  `Login::throttleKey()`. Before, five wrong passwords typed anywhere locked the account's owner
  out for a minute too.

### Playground

- The public demo (`playground/DEMO.md`): `DEMO_MODE=true` shows the shared sign-in on the login
  page, turns off registration, password reset and the profile page, rate-limits writes and
  uploads per visitor IP, and shows a maintenance page while `demo:reset` rebuilds the database
  from the `demo` seeder (hourly in the scheduler). `TRUSTED_PROXIES` lists the reverse proxies.

## [0.2.4] - 2026-12-15

### Added

- `unique(table, column)` on every field: a duplicate value is refused with Laravel's
  `validation.unique` message. On an edit page the record being edited is ignored, so it saves
  with its own value; in modals (a row's Edit action, a relation manager) no record is ignored.
  `make:alfakit-resource --generate` writes it for text, email and URL columns with a unique
  index.
- `Resource::has_wizard(page)` (defaulted to `false`): a create or edit page whose form is a
  `Wizard` says `wizard: true` on its form, as PHP's `HasWizard` Create pages, and the renderers
  show Create and Cancel (Save on edit) on the wizard's last step only. Before, Create showed on
  step 1 and the record could be saved without the later steps.
- `Operator` is in the prelude, for `TableSource::where_col` and custom filter queries.
- `alfakit:doctor` warns when the panel entry imports the application's pages (`../pages/…`)
  or registers no `Error` page.

### Fixed

- `Form::columns(2)` (and a modal form's) is sent as `{"default": 1, "lg": 2}`, as PHP
  normalises it; the number alone left the form in one column.
- A plain `Action` given to `Table::bulk_actions()` or `grouped_bulk_actions()`, alone or in a
  group, runs as a bulk action on the selected records. Before, the action endpoint could not
  find it ("not found").
- A searchable `SelectFilter` (`relationship(…).searchable()`, as `--generate` writes for
  belongs-to columns) searches and labels its options through
  `_alfakit/schema/options?component=table.filters`, on list pages, nested resources and
  relation managers. Before, the endpoint answered 404 and the filter offered nothing.
- `make:alfakit-resource --generate` gives image columns `.disk("public")`, so uploads are
  stored where the table's `ImageColumn` reads them, and the header comment of a nested resource
  shows its real URL (`/admin/posts/{record}/comments`).
- `alfakit:install` writes `resources/js/alfakit/Error.{tsx,vue,svelte}` and registers it as
  the panel's `Error` page, instead of the entry importing the application's
  `resources/js/pages`, which pulled `Error.tsx` out of the Vite manifest (the application's
  error page then failed to load) and broke `npm run check` in Vue and Svelte starter kits. For
  Vue and Svelte it also writes `resources/js/alfakit/env.d.ts` with the `*.vue` / `*.svelte`
  module declaration. Existing applications: run `laravel alfakit:doctor`; if it warns,
  `laravel alfakit:install --force` rewrites the entry and writes the `Error` page (it
  overwrites changes to the entry), or by hand: add a page of your own under
  `resources/js/alfakit/`, register it as `Error` in the entry's `pages`, and remove the import
  of `../pages`.
- Editable cells (`ToggleColumn`, `TextInputColumn`, …) are disabled on the rows whose record
  the user may not update, and the Reorder button is hidden when the user may not update.
- A `NOT NULL`, unique, foreign key or check violation raised while an action runs (an action
  handler, `ReplicateAction`, a page's create or save form) shows a danger notification ("The
  record could not be processed.") and keeps the form open with its values, instead of a 500
  with the database error. The error is still reported (logged). Other database errors still
  fail the request.
- The login throttle, password confirmation and `Action::rate_limit` lock for the whole window
  from the first attempt (five failed sign-ins lock for 60 seconds), as PHP's `RateLimiter`.
  They used Laravel Rust's `rate_limit`, which gave back one attempt every 12 seconds. Attempts
  are counted atomically in the cache (`alfakit-throttle:*`), so concurrent attempts all count.

## [0.2.3] - 2026-12-10

### Fixed

- Images inserted in a `RichEditor` or `MarkdownEditor` while editing are no longer lost on
  save. The form posted `<img src="tmp:…">` (or `![alt](tmp:…)`), and the sanitiser dropped the
  `src`, leaving `<img alt="…" />` and the file in the temporary folder. Saving now moves each
  upload to the editor's `file_attachments_disk()` and `file_attachments_directory()` and
  points the image at the stored file's URL before the HTML is sanitised, as PHP's
  `storeFileAttachments()` does. Images whose key is unknown, expired, another user's or of a
  type or size the editor refuses are removed with their image, so the content never references
  a temporary file; the field's rules report a wrong type or a file over
  `file_attachments_max_size()`. The new `Field::store_attachments` hook (defaulted) runs on the
  submitted value after validation, before `dehydrate`.
- `AssociateAction` offers records: the related rows of no parent yet (a `NULL` foreign key, as
  PHP's), labelled by the relation manager's `record_title_attribute()` (by key without one) and
  searchable like Attach's select. Before, it offered none and refused every key ("The selected
  comment is invalid."). The new `DataSource::associable` (defaulted) lists them;
  `TableSource`'s has-many relationships implement it.
- `DissociateAction` and `DissociateBulkAction` on a relationship whose foreign key is `NOT
  NULL` show a failure notification ("The record could not be processed.", or how many of the
  selected records could not be) instead of a 500 with the database error; the records stay
  linked. Dissociating sets the foreign key to `NULL`, so it needs a nullable column. Other
  database errors still fail the request, as in PHP.

## [0.2.2] - 2026-12-10

### Fixed

- `DateTimePicker` (and a `DatePicker` with a time) shows the stored value, and a string
  `default()`, in its time zone and stores what is typed in the application's, as PHP's does:
  on a panel in `Asia/Bahrain`, a value stored as `07:00` UTC is edited as `10:00` and saved
  back as `07:00`, matching the tables and infolists. The field's own `timezone()` overrides the panel's; dates and times of
  day are not shifted. Stored values are read as `Y-m-d H:i:s`, `Y-m-d H:i` or RFC 3339 with an
  offset, and written in the field's format.
- `make:alfakit-resource --generate` no longer imports `TimePicker` for a table that only has
  date-time columns (an unused import warning), and leaves out `.filters(…)` when the table has
  no filters instead of an empty `filters![]` over two lines.
- A nested resource is read through its own `source()` when its parent's relationship is
  has-many, kept to the parent record: its relationships (a `post.title` column, a relationship
  select's options), casts and soft deletes work under the parent, as PHP scopes the child's
  own query to the parent. `make:alfakit-resource --nested=Post --generate` no longer writes a
  field, column or filter for the parent's key (`post_id`, or another column related to the
  parent's table), which the parent record sets on create; before, the required select had no
  options and creating failed. `DataSource::has_many_foreign_key` (defaulted) tells the nesting
  the foreign key. A custom `DataSource` used as a nested child must now honour
  `Constraint::Equals` in `list`, or other parents' records show.
- Nested resources have no sidebar item (it led to a 404), and the navigation leaves out
  resources whose `can(Ability::ViewAny)` and pages whose `can_access()` refuse, as PHP's does.
  Pages are rendered with `Panel::shared_for`, which checks them; `Panel::shared` is unchanged
  otherwise.
- Prebuilt record actions are authorised against each row's record (`View`, `Update`,
  `Delete`, `Restore`, `ForceDelete`, `Replicate`), when the table is shown and when a row's
  action runs, and record pages' header actions against the page's record: an Edit action the
  user may not use is hidden instead of answering 403.
- `make:alfakit-page` and `make:alfakit-resource` no longer register a struct on the panel
  when they keep an existing file that doesn't define it (which broke the build); they say
  why and exit with 1.
- `alfakit:install` reports `vite.config.ts` once: "Updated" when it adds the renderer's plugin
  or the panel's entry, "up to date" otherwise.

## [0.2.1] - 2026-12-10

### Added

- Every UI string the server sends is in the request's language: form fields' own texts
  (key-value labels and "Add row", Yes / No options, repeater and builder add labels, upload
  type names, rich editor colours) and messages (key-value locks, builder block limits, slider
  gaps, the icon picker, unavailable uploads, a refused upload type), the table's and
  infolist's "and N more", and the key-value entry's labels. Tables, actions, filters,
  summaries, notifications and the panel were already translated.
- Dates in the request's language, as Carbon writes them: `date()`, `date_time()`,
  `iso_date()`… and `since()` on table columns and infolist entries, and their tooltips, use
  the language's month and day names, meridiems, ordinals, `L…` formats, native digits (`fa`)
  and relative-time lines (`منذ 3 أيام`). `format::date::{translated_format, iso_format_in,
  diff_for_humans_in, relative}` and `tables::format::{php_date_in, iso_date_in, since_in}`.
  `lang/generate.php` writes the data (`lang/dates.json`) from Carbon, and
  `tests/dates_carbon.rs` checks 1,417 cases in all 13 languages against Carbon's output.
- `i18n::plural_index` and `i18n::select_plural`: Laravel's plural rules per language (six
  forms in Arabic, three in Russian), used by `Translator::choice`.
- A feature test renders the playground's panel in Arabic (`playground/tests/translations.rs`),
  and `panel.mjs` checks the Arabic table's dates and actions in the browser.
- Laravel's validation messages in the request's language, from Laravel Lang (MIT, the lines
  `php artisan lang:add` publishes for PHP; `lang/validation/<locale>.json`, written by
  `lang/generate.php` with `LARAVEL_LANG_PATH`): forms (pages, modals, wizard steps),
  editable table cells, tags items, the sign-in, registration, password reset and profile
  pages, and the language switcher. A rule without its own message gets the language's line
  (`max.string`, `max.numeric`, `max.array` as Laravel picks them) and names the field by its
  label. English is unchanged. `validation::validate_in`, `validation::messages`
  (`Translator::validation_message`, `ValueKind`, `translate`) and `FieldRules::push_as`.
  `playground/tests/validation_i18n.rs` submits invalid forms in Arabic.

### Changed

- The authentication pages name their fields by their labels in validation messages, as PHP's
  pages do ("The email address field is required."; it was "email").

- `Panel::scope` sets the scope's `Formatting.locale` to the request's language, so infolist
  entries' and table columns' numbers and money follow it too (`de`: `1.234,50 €`) unless the
  column or entry sets `.locale()`, as PHP follows the app locale. Table columns used English.
- Plural lines pick their form by the language's rule; they used English's for every language.
- AlfaKit's own validation messages use the PHP package's wording (`forms.*` keys), and the
  `text/*` upload type is "Text files", as in PHP.
- `LocaleData`'s `more`, `key_label` and `value_label` are deprecated and no longer read: those
  words come from the translator (`tables.list.more`, `forms.key_value.*`). They keep their 0.2.0
  values so code that reads them still compiles, and will be removed in 0.3.

### Fixed

- The panel's `currency()` and `timezone()` now reach formatted values, as in PHP: `Panel::scope`
  carries them, so money and date table columns and infolist entries default to them unless
  they set their own (tables used USD and UTC, infolists the scope's defaults). Date pickers
  send the panel's timezone (they sent UTC). `TextColumn::money("")` is the panel's currency.
- `MoneyInput` defaults to the panel's currency, as in PHP (it used USD): the schema's
  `currency` and `decimals`, the `decimal:0,N` rule, and the amounts it saves and reads
  (minor units included) follow it unless the input sets `currency()`. Forms read records
  through the new `Field::hydrate_in(record, scope)`, which defaults to `Field::hydrate`, so
  custom fields are unchanged.

## [0.2.0] - 2026-12-09

### Added

- `make:alfakit-resource --generate` (and `make:alfakit-relation-manager`) write the PHP
  generator's fields: `DatePicker`, `DateTimePicker` and `TimePicker` for dates and times,
  `KeyValue` for JSON, `RichEditor` for `body`/`content`/`…_html` text, `FileUpload::image()`
  for image columns, `ColorPicker` for colours, `TextInput::integer()` for integers, and
  `preload()` on relationship selects. They used to be text inputs and text areas. Password
  columns are left out of generated forms and tables, as in PHP. The generated file imports the fields the prelude leaves out, and
  rich text is listed without its tags (`html::strip_tags`).
- `Cast::Date`: reads a `date` column as `YYYY-MM-DD` on MySQL and MariaDB, which return dates
  like date-times. Generated sources cast `date` columns with it and JSON columns with
  `Cast::Json`.
- `html::strip_tags()`, PHP's `trim(strip_tags($html))`.
- `--generate` sees MariaDB's `json` columns (`longtext` with a `json_valid()` check) as JSON.
- The crate's database tests run on PostgreSQL, MySQL or MariaDB with
  `ALFAKIT_TEST_DATABASE_URL` (a scratch database per test), and CI runs them on PostgreSQL 17,
  MySQL 8 (also with `NO_BACKSLASH_ESCAPES`) and MariaDB 11, and the playground's browser
  scripts on SQLite, PostgreSQL 17 and MySQL 8.
- The playground runs on PostgreSQL, MySQL or MariaDB: set `DB_CONNECTION` and `DATABASE_URL`.
- Vue and Svelte: `alfakit:install --renderer=react|vue|svelte` sets up `@alfakit/vue` or
  `@alfakit/svelte` (entry `resources/js/alfakit/app.ts`, stylesheet, root view, the framework,
  its Inertia adapter pinned to the installed `@inertiajs/core`, its Vite plugin and, for Svelte,
  `svelte.config.js`). Without the option the renderer is read from `package.json`, else React.
  `alfakit:doctor` checks the renderer in use, including a second `@inertiajs/core`.
- The installer adds `@alfakit/*` `^0.2.14`, and the root view it writes sets `lang` and `dir` from
  the panel's locale.
- `scripts/renderer-playground.sh` (the playground drawn by Vue or Svelte), `scripts/browser-tests.sh`
  (every browser script on a fresh database) and a renderer argument for
  `scripts/acceptance/install.sh`; CI runs the browser scripts for React, Vue and Svelte.

### Fixed

- MySQL 8 with `NO_BACKSLASH_ESCAPES`: `%`, `_` and `\` typed into a table, column, option or
  attach search were wildcards again (MySQL drops the default backslash escape in that mode).
  Searches now escape with `!` and say `escape '!'` on every database, as the PHP package does.
- On PostgreSQL and MySQL, `date`, `time`, `datetime`/`timestamp` and `decimal` columns read as
  `null` in tables, forms and infolists (only SQLite returns them as text). They now read as
  text in the format SQLite gives (`2026-01-05`, `09:15:00`, `2026-01-05 10:30:00`, `12.50`),
  so they also show and save again. This also fixes a notification's `read_at` on those
  databases.
- Table summaries (sum, average, count) are numbers on PostgreSQL and MySQL, which return
  `numeric`/`decimal` sums; they were `null`.
- PostgreSQL: a boolean or ternary filter on an integer column no longer fails with
  "operator does not exist: integer = boolean"; a boolean compared with a column is bound as
  the text `'1'` or `'0'`, which PostgreSQL reads as the column's type.
- PostgreSQL: marking a notification whose id is not a UUID read gives 404, as on SQLite and
  MySQL, instead of a 500 from the uuid column.

## [0.1.1] - 2026-12-09

The fixes of AlfaKit 0.2.15 that apply to the crate.

### Security

- An action's `success_redirect_url()` no longer sends the browser to another site (an open
  redirect). It follows the PHP package's rule (`html::safe_redirect`): a path on this site
  (`/admin/posts`) or a URL on the request's host; anything else (`https://evil.example/x`,
  `//evil.example`, `javascript:`, URLs with user info, backslashes or control characters) is
  ignored and the browser goes back. To send it to another site (a payment page), use
  `success_redirect_url_external()` (PHP's `successRedirectUrl($url, external: true)`). An
  Inertia visit to a URL that leaves the origin is answered with `409` and
  `X-Inertia-Location`, so the browser loads it in full.

### Fixed

- A `DatePicker` with a day-first `format()` (`d/m/Y`) reads its values in that format: they
  pass the `date` rule, keep day and month, and `min_date()`, `max_date()` and
  `disabled_dates()` compare in it. `minDate` and `maxDate` are sent in the field's format, as
  `disabledDates` and `defaultFocusedDate` already were; validation messages show the bound
  in it too.
- A `RepeatableEntry` with `table()` columns no longer runs its entries' callbacks with the
  page's record (to name the columns, and for the unused child schema): they only run once
  per item, with the item's record.
- Merged extra attributes join `class` (without repeats) and `style` (with `; `) instead of
  replacing them: `extra_entry_wrapper_attributes(…, true)`, `ImageEntry::extra_img_attributes(…,
  true)`, fields' `extra_attributes`, `extra_input_attributes` and
  `extra_field_wrapper_attributes`, columns' `extra_header_attributes` and
  `extra_cell_attributes`, `ImageColumn::extra_img_attributes`, and actions'
  `extra_attributes`, `extra_modal_window_attributes` and `extra_modal_overlay_attributes`
  (`html::merge_attributes`).
- `Panel::routes` refuses a panel whose resources or pages collide instead of letting one
  silently shadow the other (new `Panel::validate`): two resources with one slug (a nested
  one included), a custom page on a resource's URL, two pages with one slug, a nested resource
  on its parent's edit page (`edit`), or a nested resource whose parent the panel lacks.

### Fixed

- The panel's `currency()` and `timezone()` now reach formatted values, as in PHP: `Panel::scope`
  carries them, so money and date table columns and infolist entries default to them unless
  they set their own (tables used USD and UTC, infolists the scope's defaults). Date pickers
  send the panel's timezone (they sent UTC). `TextColumn::money("")` is the panel's currency.

### Changed

- The authentication pages name their fields by their labels in validation messages, as PHP's
  pages do ("The email address field is required."; it was "email").

- `RunEnv` has a new public field, `host` (the request's host, for the redirect rule). Code that
  builds a `RunEnv` without `..RunEnv::default()` must add it.

### Checked

- Relationship layouts (`relationship()`), repeaters and builders send the browser only their
  fields' values, never the related record's other columns (no relationship repeaters in the
  crate yet); now tested.
- Searches (table and column search, relationship paths, related lists, select options and the
  attach select) treat `%`, `_` and `\` as text; now tested on SQLite.

## [0.1.0] - 2026-12-09

The first release, a beta: AlfaKit's server side for Laravel Rust 0.3, drawn by the unchanged
`@alfakit/react` renderer (^0.2.13).

### Added

- Panels: several per application, any user type (`HasPanelUser`), themes, colours, fonts,
  navigation groups and items, user menu, global search, command palette, 13 language packs with
  a switcher and right-to-left layouts, currency and timezone.
- Authentication pages: sign-in with throttling, registration, password reset, profile.
- Resources over a `DataSource` (`TableSource` for one table): list, create, edit and view pages,
  authorisation per ability, soft deletes, nested resources.
- Forms: 25 field types, including selects with relationships and search, repeaters, builders,
  file uploads, rich and markdown editors; live fields (`schema/refresh`) and searchable options
  (`schema/options`) on resource pages, nested resource pages, action modals and the dashboard
  filters form.
- Layout components and infolists.
- Tables: text, icon, image, colour, select, toggle, checkbox and text input columns; filters,
  search, sort, pagination, grouping, summaries, bulk actions, editable cells, reordering,
  column toggling.
- Actions and modals: prebuilt record, bulk and relationship actions (the attach and associate
  record select is searchable), forms, confirmation, password confirmation, rate limits,
  downloads; toasts and database notifications.
- Relation managers (has-many, belongs-to-many), widgets (stats, chart, table, custom), the
  dashboard with filters, custom pages.
- Commands: `alfakit:install`, `alfakit:doctor`, `make:alfakit-panel`, `make:alfakit-resource`
  (with `--generate`), `make:alfakit-relation-manager`, `make:alfakit-page`,
  `make:alfakit-widget`.

### Known limits

- See `PORTING.md` for the divergences from the PHP package and what is not ported yet
  (multi-factor authentication, email verification, tenancy, import and export, plugins, and
  more).

[Unreleased]: https://github.com/alfasixbh/alfakit-rust/compare/v0.2.5...HEAD
[0.2.5]: https://github.com/alfasixbh/alfakit-rust/compare/v0.2.4...v0.2.5
[0.2.4]: https://github.com/alfasixbh/alfakit-rust/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/alfasixbh/alfakit-rust/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/alfasixbh/alfakit-rust/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/alfasixbh/alfakit-rust/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/alfasixbh/alfakit-rust/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/alfasixbh/alfakit-rust/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/alfasixbh/alfakit-rust/releases/tag/v0.1.0
