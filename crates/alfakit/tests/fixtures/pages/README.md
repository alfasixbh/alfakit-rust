# pages/ — golden Inertia page objects

Full Inertia responses of every page kind of the PHP package, produced by running the real
package in-process (Testbench, SQLite in memory). Generator: `generate.php` (uses `../_php/server-lib.php`).

```bash
ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/pages/generate.php
# optional: FX_KEYS_DIR=<dir> also writes alfakit-fixture-keys-pages.txt (translation keys resolved)
```

Two consecutive runs produce byte-identical files (time frozen at 2026-01-01 12:00:00 UTC,
UUIDs/ULIDs from a counter, `Str::random()` seeded, fixed `app.key`).

## Format

One file per page kind: `{"class", "setup", "routes", "methods", "cases", "uncovered", "normalised"}`.

- `setup`: PHP source of the throwaway panel/resources/pages/widgets (namespace `FxPages`) and
  `seed()` data. Every case starts from a fresh app: `\FxPages\panel()` + user `ada@example.com`
  (id 1) + `seed()` (categories 1 News, 2 Tech; tags 1 php, 2 rust; posts 1 "Hello world"
  published, 2 "Draft notes", 3 "Old news" soft-deleted; comments 1–2 on post 1).
  Models/tables: `_php/server-lib.php` (`Fx\Post` etc., `FX_SCHEMA_SOURCE`).
- `routes`: the page routes the panel registers (method, URI, name).
- `methods`: public method signatures of `class` (with `file:line`).
- `cases[]`: `name`, `php` (exactly what ran), `request` (`method`, `url`, `headers`),
  `response` (`status`, `headers` subset, `body` = full Inertia page object
  `{component, props{errors, alfakit, alfakitAppearance, alfakitSidebarOpen, page, …}, url, version, sharedProps, onceProps, deferredProps?, flash?}`,
  `flash` = session flash after the request, `exception` for error pages), `tokens` (decrypted
  context tokens). Plain (non-Inertia) requests: `body` = root Blade view HTML with the JSON
  replaced by `<data-page>`, and `dataPage` = that JSON. HTML error/redirect pages are reduced
  to `<error page html>` / `<redirect page html>` (+ `exception`).
- Every page that announces `deferredProps` (`alfakitLazy`) is followed by a case doing the
  partial reload (`X-Inertia-Partial-Component` + `X-Inertia-Partial-Data`).
- `uncovered`: public non-getter methods never named in a case or the setup (see below).
- `normalised`: `<token#n>` (encrypted SchemaContext, payload in `tokens`), `<csrf>`,
  `alfakit.translations` → `"<translations>"` (full bundle: panel/ folder). The once-prop keys
  `alfakit.<prop>:<xxh3 of json_encode(value)>` are real (HasInertiaProps.php:198); the
  translations hash is of the real bundle.

## Files and cases (19 files, 73 cases)

| file | cases | what |
|---|---|---|
| Page | 11 | custom page (title, subheading, header actions, content, nav badge), full HTML load, canAccess 403, unknown 404, guest → login (Inertia + plain), guestAccess page, cluster page + cluster root redirect, 409 version mismatch, flash notification |
| Dashboard | 7 | default, filters form + stats/chart/table widgets + columns, filters from query, panel widgets (+partial), customizable (+partial) |
| Login / Register / RequestPasswordReset / ResetPassword | 5/2/1/2 | guest pages, signed-in redirects, custom slug + revealablePasswords(false), intended URL, reset token/email from query |
| EmailVerificationPrompt | 3 | unverified prompt, verified redirect, unverified on dashboard → prompt |
| EditProfile | 4 | profile, with app+email MFA, simple profile, guest redirect |
| MultiFactorChallenge | 3 | no pending → login, pending (email), `/recovery` |
| ListRecords | 7 | tabs, ?activeTab, search/sort/filter query, trashed filter, ManageRecords-style list, policy 403, read-only policy |
| CreateRecord | 2 | create, policy 403 |
| EditRecord | 9 | edit (header actions, relation managers, sub-nav, conflicts) +partial, ?relation=1 +partial, 404, soft-deleted record +partial, policy 403, guest redirect |
| ViewRecord | 3 | infolist + relation managers + partial, policy 403 |
| ManageRelatedRecords / ManageSingularRecord | 1/2 | `/posts/{record}/discussion`; singular with and without record |
| NestedResource | 4 | `/posts/{post}/comments`, `/create`, `/{record}/edit`, wrong parent 404 |
| RelationManager / RelationGroup / Resource | 2/2/3 | lazy relation managers (+partial), group tab, record title breadcrumbs, non-id key 404 |

## Server behaviour beyond JSON

| behaviour | where |
|---|---|
| Page routes: panel middleware `web`, `SetUpPanel`, `SetPanelLocale`, `PreserveFlashData`, `HandleInertiaRequests`, then `Authenticate:{panel}` + `AuthenticateSession` (+ `EnsureEmailIsVerified` with `emailVerification()`) | src/Panel.php:2016, 2059, 598 |
| Guest on an authenticated page → 302 `Location: {panel}/login` (also for Inertia requests; `redirect()->guest()` stores `url.intended`); no login page → 403; `CanAccessPanel::canAccessPanel()` false → 403 | src/Http/Middleware/Authenticate.php:26-43 |
| Signed-in user on login/register/password-reset → 302 to panel URL | src/Http/Middleware/RedirectIfAuthenticated.php:23 |
| Unverified `MustVerifyEmail` user → 302 to `/email-verification/prompt`; verified user on the prompt → 302 panel URL | src/Http/Middleware/EnsureEmailIsVerified.php:19, src/Auth/Pages/EmailVerificationPrompt.php:47 |
| MFA challenge without pending session `alfakit.mfa.{panel}` = `{user, remember, expires}` → 302 login. NB `expires` is written with `now()` but compared with `time()` | src/Auth/Pages/MultiFactorChallenge.php:60, src/Auth/MultiFactor/MultiFactorAuthentication.php:72-87, 293 |
| `Page::__invoke`: `flushCaches()` (router memoises page instances), activate configuration, `canAccess()` else 403, route params (models → route keys) → `mount()` → `render()` | src/Pages/Page.php:518-550, 591 |
| Render: component `Alfakit/Page` (or `static::$component`), props `page` + deferred `alfakitLazy` (lazy components: relation managers, widgets) | src/Pages/Page.php:846-868, 71 |
| List/Create/Edit/View authorisation: `canViewAny`/`canCreate`/`canEdit($record)`/`canView($record)` → 403; no policy = allowed unless `strictAuthorization()` | src/Resources/Pages/ListRecords.php:25, CreateRecord.php:24, EditRecord.php:51, ViewRecord.php:25, src/Resources/Resource.php:679-708 |
| Record lookup by route key → 404 (`resolveRecordRouteBinding`); soft-deleted records resolve (edit page 200 with Restore/ForceDelete) | src/Resources/Pages/Concerns/InteractsWithRecord.php:15-24 |
| Nested resources: parent resolved from `{post}` → 404 if missing, 403 unless parent `canView`/`canEdit`; child not under parent → 404 | src/Resources/Pages/Page.php:248-251 |
| Cluster URL → 302 to its first page (403 canAccess, 404 if none) | src/Clusters/Cluster.php:136-142 |
| `?activeTab=` keeps list tab (unknown → default); table state from `search`, `sort`, `direction`, `page`, `filters[...]`, `columnSearch`, `columns`, `group`, `perPage` (prefixed `{id}_` for non-default tables) | src/Resources/Pages/Concerns/HasTabs.php:30, src/Tables/TableState.php:52-82 |
| Notifications sent during a request are Inertia flash `alfakitNotifications` (page object top-level `flash`) | src/Notifications/Notification.php:38, 344 |
| Inertia asset version mismatch → 409 + `X-Inertia-Location` | Inertia middleware (src/Http/Middleware/HandleInertiaRequests.php:56 version) |
| Auth forms submit through the action endpoint: Login's form action `authenticate` (`hasAction`) posts to `POST /{panel}/_alfakit/actions` with the page token (endpoints/ fixtures); logout is `POST /{panel}/logout` | src/Panel.php:2036, 2128 |

## Uncovered and not generated

- Per-file `uncovered` lists are mostly: internal hooks run by the endpoints (`fromContext`,
  `render`, `halt`, `setClientFormStates`, `pullPropsToReload`, `pollTargets`,
  `rendersLazyPlaceholders`, `registerRoutes`) and form submit handlers (`authenticate`,
  `register`, `request`, `reset`, `resend`, `verify`, `save`, `saveFormComponentOnly`,
  `refreshFormData`, `saveDashboardLayout`) — those run through `/_alfakit/actions` and
  `/_alfakit/dashboard/layout` (endpoints/ fixtures). `form`/`table`/`infolist`/`content` are
  overridden in `setup` (the matcher only sees `->x(` / `::x(` calls). The page-configuration
  API (`Page::make()->navigationGroup()/navigationIcon()/…`, `withConfiguration`,
  `makeConfiguration`) and error-notification registration are not exercised.
- Not generated: tenancy pages (tenant registration/profile/billing, `/{tenant}/…` prefix),
  `ManageRecords` (no such class: Filament's maps to `ListRecords`, see
  src/Migration/FilamentClassMap.php:126 — covered as the Category "manage" list),
  API resources (`ListApiRecords` etc.), starter-kit/embedded panels, `MailPreview`,
  debug-panel/dev-tools headers, `X-Alfakit-Poll` polling reloads.
- Finding: a `ManageRelatedRecords` page at `/{record}/comments` and a nested resource with
  slug `comments` collide; the first registered route wins silently (the fixture uses
  `/{record}/discussion`).
