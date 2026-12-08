# Panel fixtures

Golden JSON for the panel-wide Inertia props, generated from the PHP package. The main
output is `Panel::toSchema()` as `getSharedInertiaSchema()` sends it: the `alfakit` prop and
its siblings, plus once props and deferred props on the page object. The folder also covers
the navigation primitives, `Theme` and the client translation bundle.

```bash
ALFAKIT_PATH=/Users/faizan/Herd/alfakit php crates/alfakit/tests/fixtures/panel/generate.php
# optional: FX_KEYS_DIR=/some/dir   (where the alfakit:: keys resolved at run time are written)
```

`generate.php` needs `../_php/server-lib.php`, the harness shared by all four folders. The
harness boots Orchestra Testbench in-process with the package providers only. It also:

- uses its own SQLite schema (`FX_SCHEMA_SOURCE`) and models (`Fx\User`, `Post`, `Category`,
  `Tag`, `Comment`, `Team`);
- freezes time at 2026-01-01 12:00:00 UTC (`issued_at` 1767268800);
- uses counter UUIDs/ULIDs, a seeded `Str::random()` and the fixed app.key
  `base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10=`;
- runs every case in a fresh application.

`setup.inc.php` holds the throwaway classes (namespace `FxPanel`): two resources, pages, a
cluster, a guest page, a plugin, a tenant user, tenant registration and profile pages, and a
widget. Its source is repeated in `Panel.json` as `"setup"`. Two consecutive runs give
byte-identical files.

## Format

Each file has these keys:

- `class`
- `methods`: every public method with its PHP signature and `src/file:line`.
- `cases`: each case has `name`; `php`, the exact code that ran, with `$app` as the Testbench
  case; then `request` and `response`, or `json`.
- `tokens`: decrypted payloads of the encrypted values replaced by `<token#n>`.
- `uncovered`: public non-getter methods that no case's `php` mentions.
- `normalised`

`response` is what `fx_capture()` records. It has `status`, selected `headers`, and the
decoded `body`; for Inertia that body is the whole page object (`component`, `props`, `url`,
`version`, `sharedProps`, `onceProps`, `deferredProps`). It also has `flash`. JSON is decoded
from the real wire bytes, so `{}` and `[]` are kept as sent.

| File | Cases | What |
|---|---|---|
| `Panel.json` | 149 | One case per option; it sends `GET` with `X-Inertia: true` to `/admin` (or the URL in `request`). |
| (in `Panel.json`) | 1 | `direct-toSchema`: `Panel::toSchema()` called directly, with the navigation unsplit and without `localization`, `csrf` or `translations`. |
| `NavigationItem.json` | 15 | `NavigationItem::toSchema()` |
| `NavigationGroup.json` | 6 | `NavigationGroup::toSchema()` |
| `MenuItem.json` | 5 | `MenuItem::toSchema()` |
| `Theme.json` | 2 | `Panel::getThemeSchema()` and `getThemeAttribute()` for custom `Theme::make()` themes |
| `translations.json` | 2 | `getFrontendTranslations()` (the `alfakit.translations` once prop) for `en` and `ar` |
| `translation-keys.md` | n/a | Every `alfakit::` key the server resolves into JSON, per lang file (all four folders) |

179 cases in total, 0 errors.

**Normalised.** `alfakit.csrf` becomes `"<csrf>"`. `alfakit.translations` becomes
`"<translations>"` everywhere except the `frontend-translations` case; the full bundle is in
`translations.json`. The context token `props.page.token` becomes `<token#1>`, with its
payload in `tokens`. Everything else is literal, including the once-prop hash keys and signed
URLs.

## How the shared props are built

`alfakit` is built from these parts:

- `Panel::toSchema()` (src/Panel.php:2263).
- `localization`, `csrf` and `translations`, added in `getSharedInertiaSchema()`
  (src/Panel/Concerns/HasInertiaProps.php:77).
- The navigation, split into structure (`navigation`) and per-request state
  (`navigationState: {active: ["<group>.<item>[.<child>]"], badges: {"<id>": {badge, badgeColor, badgeTooltip}}}`).
  The renderer merges them back together.

Null values are removed by `Serializable::compact`. Booleans that default to on are sent only
when false (`topbar: false`, `spa: false`, `collapsibleNavigationGroups: false`,
`switcher: false`).

Once props: `translations`, `navigation`, `endpoints`, `localization`, `commandPalette` and
`theme` (HasInertiaProps.php:166) are wrapped in `Inertia::once()`. Each is keyed as
`alfakit.<key>:<xxh3(json_encode(value))>` (HasInertiaProps.php:198); `json_encode` uses
PHP's default flags, so slashes are escaped. The page object then lists them in
`onceProps: {"alfakit.theme:<hash>": {"prop": "alfakit.theme", "expiresAt": null}}`.
`onceProps(false)` sends them as plain props.

The middleware adds these siblings:

- `alfakitAppearance`: `light`, `dark` or `system`.
- `alfakitSidebarOpen`: `true`, `false` or `null`.
- `alfakitNavigationBadges` (deferred), when `deferNavigationBadges()` is on. The page then
  carries `deferredProps: {"alfakitNavigationBadges": ["alfakitNavigationBadges"]}` (the group has the prop's name), and the items get
  `deferredBadge: true` instead of a badge. Fetch it with `X-Inertia-Partial-Component:
  Alfakit/Page` and `X-Inertia-Partial-Data: alfakitNavigationBadges`.

## Server behaviour beyond the JSON

| Behaviour | Where |
|---|---|
| Middleware order on every panel route: `LimitPreloadLinkHeader`, `SetUpPanel:{id}` (sets the current panel), `web`, `SetPanelLocale`, `PreserveFlashData`, `HandleInertiaRequests`. Page routes add `Authenticate:{id}` and `AuthenticateSession:{id}`; tenant routes also add the tenant middleware (`IdentifyTenant`). | src/Panel.php:2011-2113 |
| `alfakitAppearance` comes from the `alfakit_appearance` cookie. Forced dark mode gives `dark`; `darkMode(false)` gives `light`. The cookie is honoured only with the theme switcher on and a value in light/dark/system; otherwise `defaultThemeMode`. | src/Panel/Concerns/HasChromeOptions.php:98; src/Http/Middleware/HandleInertiaRequests.php:96 |
| `alfakitSidebarOpen` comes from the `alfakit_sidebar_state` cookie: `'true'`, `'false'`, anything else `null`. | HandleInertiaRequests.php:110 |
| Locale, first match wins: the `resolveLocaleUsing` closure; the session pick `alfakit.locale` (with the `alfakit_locale` cookie preferred); the user's `HasLocalePreference::preferredLocale()`; the `alfakit_locale` cookie; `Accept-Language`, when `detectBrowserLocale()` is on, **which is the default**; then `getDefaultLocale()`, which is `defaultLocale()`, then `config('app.locale')`, then the first locale. Candidates are matched loosely (`ar_BH` → `ar`), and only locales in `locales()` are accepted. RTL comes from the locale (`direction`). The response carries `Content-Language` with the locale tag. Fixtures run with the test client's default `Accept-Language: en-us,en;q=0.5` unless a case sets it. | src/Localization/LocaleResolver.php:30-97; src/Localization/Concerns/HasLocalization.php:110,161; src/Http/Middleware/SetPanelLocale.php:27-40 |
| Guest on an auth route: 302 to the login URL, with `url.intended` saved in the session. If the request expects JSON and is not Inertia: 401. No login page: 403. `guestAccess()` lets guest-accessible pages through. | src/Http/Middleware/Authenticate.php:14-35 |
| Signed-in user on login, registration or password reset: 302 to `Panel::getUrl()`. | src/Http/Middleware/RedirectIfAuthenticated.php:18 |
| Tenancy: `/{tenant}` is resolved with `findTenantFor($key, $user)`; not a member gives 404. Sets the current tenant and `url()->defaults(['tenant' => …])`. `tenancy.current` and `tenancy.tenants` come from `HasTenants::getTenants()`. Tenant-less pages (profile, `/new`) send `navigation: []`, no `globalSearch` and no `commandPalette`. | src/Http/Middleware/IdentifyTenant.php:18-47; src/Panel/Concerns/HasInertiaProps.php:188 |
| `navigation` is empty for guests (unless `guestAccess`), for tenancy panels without a tenant, and for `starterKit()` panels, whose host sidebar renders the navigation itself (the `starter-kit` case sends `navigation: []` and `starterKit: true`). | HasInertiaProps.php:188-191 |
| `globalSearch` is sent only with a user and at least one globally searchable resource. `commandPalette` is null on tenancy panels without a tenant. | src/Panel.php:2343,2363 |
| `databaseNotifications.unreadCount` counts the user's unread database notifications, scoped by `DatabaseNotificationScope` (tenant and panel). | src/Panel.php:2338-2342 |
| `errorNotifications` is null while `app.debug` is true (`error-notifications-app-debug`). The harness runs with debug off, so every other case sends the defaults. | src/Panel/Concerns/HasErrorNotifications.php:68 |
| Impersonation banner: present when the session holds `alfakit.impersonation.{panelId}` = `{impersonator, back}`. `leaveUrl` posts to `auth.impersonation.leave`. | src/Auth/Impersonation/Impersonation.php:78,195 |
| Notifications are flashed under `alfakitNotifications` (`flashKey`). `PreserveFlashData` keeps flash data across partial reloads and background requests. | src/Notifications/Notification.php:38; src/Http/Middleware/PreserveFlashData.php:35 |
| `credit()` is on by default and adds the `footer` slot HTML (`<footer data-slot="credit">…`). `credit(false)` removes it. | src/Support/Credit.php:30 |
| `debugPanel()` and `devTools()` are on only when `app.debug` is true, and by default only in the `local` environment. When on, every panel response gets `Server-Timing: alfakit;dur=<ms>` (the `*-app-debug` cases). `viteTheme()`, `assets()`, `routes()`, `authenticatedRoutes()`, `widgets()` and the behaviour-only options (`strictAuthorization`, `databaseTransactions`, `tableSavedViews`, `customizableDashboards`, `readOnlyRelationManagers…`, `resource*PageRedirect`, `authGuard`, `authPasswordBroker`, `htmlSanitizer`) do not change `alfakit`; their cases pin that down. | src/Panel/Concerns/HasDebugPanel.php:37; src/Panel/Concerns/HasDevTools.php:38; HandleInertiaRequests.php:25-40 |

## Uncovered (and why)

These come from `Panel.json` `uncovered`:

- **Read or internal API, not options:** `auth`, `route`, `generateRouteName`, `registerRoutes`, `mapPage/ResourceRegistrations`, `findTenantFor*`, `allowsGuestRequest`, `requiresPanelAccessCheck`, `arePasswordsRevealable`, `detectsBrowserLocale`, `render*` (Blade head tags, credit, slot HTML for the root view), `slotDataMatches`, `clearConfigurations`.
- **Lifecycle hooks and caches:** `bootUsing`, `configure`, `flushComponentCache`, `flushThemeCache`.
- **Fixed by the harness:** `id`, `path`, `middleware` and `default` are set on every case by `fx_panel()`.
- **Need a directory of classes:** `discoverClusters/Pages/Resources/Widgets`.
- **Change routes or behaviour only, no shared JSON:** `authMiddleware`, `tenantMiddleware`, `persistLocaleUsing`, `scopeToUser`, `tenantUploadDirectory`, `broadcastConnection`, `availableDashboardWidgets`. The routes are in `../endpoints/routes.json`.
- **Need a billing provider:** `tenantBillingProvider`, `tenantBillingRouteSlug`, `requiresTenantSubscription`, `authorizeTenantBilling`.
- **Starter-kit host integration:** `inviteToRegister` (it returns a URL), `starterKitDashboard`, `starterKitWidget`, `hideStarterKitDashboardWhen`. `starterKit()` and `embedded()` themselves are covered.

`NavigationItem`, `NavigationGroup`, `MenuItem` and `Theme` list their own `uncovered`
entries, mostly getters and internal setters the panel calls.

## Translation keys

See `translation-keys.md`: every `alfakit::` key the server resolves, per lang file. It
combines all four folders' runs with a static scan.
