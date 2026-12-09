# Changelog

All notable changes to the `alfakit` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
adheres to [Semantic Versioning](https://semver.org/). While the version is 0.x, a minor release
(0.2, 0.3) may change the API.

## [Unreleased]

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

[Unreleased]: https://github.com/alfasixbh/alfakit-rust/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/alfasixbh/alfakit-rust/releases/tag/v0.1.0
