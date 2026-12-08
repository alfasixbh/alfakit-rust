# Internal endpoint fixtures

Golden fixtures for the HTTP endpoints an AlfaKit panel registers (`Panel::registerRoutes()`,
`src/Panel.php:1978`) and the encrypted SchemaContext token that authorises them. Generated
by running the PHP package in-process (Orchestra Testbench) with a throwaway panel.

```bash
ALFAKIT_PATH=/Users/faizan/Herd/alfakit php crates/alfakit/tests/fixtures/endpoints/generate.php
```

Files: `generate.php` (driver), `setup.inc.php` (throwaway pages, resources, helpers; embedded
as `"setup"` in each fixture), `cases.inc.php` (endpoint cases), `token.inc.php` (`token.json`,
`context.json`), `../_php/server-lib.php` (shared harness: Fx models, SQLite schema, clock,
normalisation). Two runs give identical files except `token.json` (raw token, random IV).

## Counts

51 files, 214 cases, 276 captured requests, 0 generator errors.

| file | cases | | file | cases |
|---|---|---|---|---|
| internal.actions.execute | 55 | | internal.table.cell | 6 |
| context (ResolvesContext) | 19 | | internal.uploads.store | 6 |
| internal.pages.call | 13 | | internal.dashboard.layout | 6 |
| internal.actions.modal | 11 | | internal.shortcuts.update | 5 |
| internal.schema.refresh / deferred | 5 / 5 | | internal.table.views | 5 (one 9-step flow) |
| internal.actions.undo | 5 | | internal.table.cells / columns | 4 / 4 |
| internal.locale | 4 | | internal.conflicts | 4 |
| internal.schema.options / validate | 3 / 3 | | internal.table.reorder | 3 |
| internal.notifications.index/read/read-all/destroy-all | 3/1/1/1 | | internal.global-search | 3 |
| routes (route tables) | 3 | | token | 3 |
| one or two cases each: actions.download, command-palette, exports.download, imports.example, imports.failed-rows, realtime.auth, standalone.components, starter-kit, tenant.actions.execute, tenant.global-search, uploads.chunks.start (the whole start/show/chunk/complete/destroy lifecycle), uploads.destroy, pwa.manifest/service-worker/offline/icon/push, auth.logout, auth.impersonation.leave, auth.email-verification.verify, auth.email-change-verification.verify (verify and block), auth.multi-factor.recovery-codes, home, hello (custom routes) | | | | |

## Format

```json
{
  "endpoint": {"method", "path", "name", "controller", "domain", "where", "middleware"},
  "methods": ["public signatures of the controller  // src file:line"],
  "setup": "source of setup.inc.php",
  "cases": [{
    "name": "...", "php": "code that ran ($app = FixtureApp)",
    "request": {"method", "url", "headers", "body"},
    "response": {"status", "headers", "body", "flash", "session", "cookies", ...extra DB state},
    "tokens": {"<token#n>": {"path", "payload"}}
  } | {"name", "php", "steps": {"label": {"request", "response"}}}],
  "normalised": ["what was replaced and why"]
}
```

- `request.headers`: JSON endpoints get `Accept: application/json` + `X-Requested-With`
  (`packages/core/src/http.ts`), Inertia posts get `X-Inertia`, `X-Inertia-Version: ""`,
  `X-Requested-With`, `Accept: text/html, application/xhtml+xml`. JSON bodies are sent as
  `application/json`; uploads as multipart (`<file name size>` in `body`). GET bodies are the
  query string. A `Referer` of the page the token came from is sent, so `back()` returns there.
  CSRF is not checked (Laravel skips it under unit tests); in production `web` verifies
  `X-CSRF-TOKEN`/`X-XSRF-TOKEN` on every POST/DELETE above.
- `response.body`: decoded JSON, or text (truncated at 2000 chars; HTML error pages kept as
  text). Redirect bodies are dropped. `session` is the whole session after the request minus
  Laravel's `_token`, `_previous`, `_flash` and AuthenticateSession's password hashes.
  Inertia flash data lives in `session.inertia.flash_data` (`alfakitAction`,
  `alfakitNotifications`); validation errors of Inertia/HTML requests are in
  `flash.errors.default` and the input in `session._old_input`.
- Determinism: frozen clock 2026-01-01 12:00:00 UTC (`issued_at` 1767268800), counter UUIDs
  (`00000000-0000-4000-8000-00000000000n`) and ULIDs (`01JG…n`), `Str::random()` from a seeded
  hash, app.key `base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10=`. Signed URLs keep their
  real `signature` (HMAC-SHA256 of the URL with app.key, deterministic).
- `normalised`: encrypted values (`Crypt`, random IV) → `<token#n>` with the decrypted payload
  in `tokens`; values PHP takes from `time()` instead of `now()` (upload policy `exp`, MFA
  recovery code `expires`, `auth.password_confirmed_at`, cookie expiry) → `<time()>`; TOTP codes
  sent in requests (computed from `time()`) → `<Totp::code(JBSWY3DPEHPK3PXP) at time()>`; random
  emailed MFA codes and flashed recovery codes in the session → placeholders; the
  remember-me cookie payload → `<remember-me>`.

`token.json` has a raw token encrypted with the fixed key and its plaintext (test Rust's
Laravel `Crypt` compatibility), the `toToken()` output and the plaintext shape.
`routes.json` has three route tables: `maximal` (login, registration, password reset,
profile, email verification, email change verification, MFA, PWA with push, realtime, custom
routes), `tenancy` (tenant + tenant registration/profile) and `starterKit`. Each also lists
the StandalonePanel's `alfakit.standalone.*` routes at `/_alfakit/*`.

## Server behaviour beyond JSON

`src/` paths. "ctx" = the ResolvesContext checks (`Http/Controllers/Concerns/ResolvesContext.php`):
token in body or query (400 `:27`) → decrypts to `{panel,page}` (400,
`Support/SchemaContext.php:63`) → panel is the current panel (403 `:31`) → Page subclass (400
`:32`) → token user == current user (403 `:35`) → not expired, `issued_at + token_lifetime`
(1440 min; 0 = never) (419 `:36`) → auth page and no user (401 `:68`), `canAccessPanel` (403
`:72`), panel auth middleware re-run without Authenticate (its 401/403/404, else 403 `:149-151`)
→ token tenant exists and belongs to the user (404 `:88`) → URL `{tenant}` == token tenant
(404 `:97`) → guestAccess closure (401 `:114`) → `canAccess()` (403 `:116`). The token's
`component` wins over the request's `component`.

| endpoint | auth | checks and failures | success / side effects |
|---|---|---|---|
| POST `_alfakit/actions` (ActionController@execute `Http/Controllers/ActionController.php:73`) | ctx | action name 400 (`:260`); unresolvable 404 (`:274`); hidden or unauthorised 403; link action 400 (`:89`); bulk without table 400 (`:284`); record not in the table query 404 (`:301`); menu actions need a user 403 (`:314`); form validation 422 JSON / 302 back + `errors` (Inertia); password confirmation input `confirmPassword`, wrong → 422 `{errors.confirmPassword}`, success stores `auth.password_confirmed_at` (`Actions/Concerns/CanRequirePasswordConfirmation.php:23,26,121`); `rateLimit()` → danger notification + `alfakitAction.status=halted` (`Actions/Concerns/CanBeRateLimited.php:89`) | Inertia: flash `alfakitAction` `{name,status:success,closeModal,deselectRecords?,cancelParentActions?,parentData?,replaceMountedAction?,download?}` (`:136`) and 302 to `successRedirectUrl` or back (`:153`); halt/cancel → `{status:halted|cancelled}` + back (`:103,107`); handler redirect returned as is (Inertia); handler Response returned as is (non-Inertia); a download under Inertia is stored and its signed URL flashed as `alfakitAction.download`; JSON non-Inertia → `{result}`. Notifications → flash `alfakitNotifications` (`Notifications/Notification.php:38,344`). Field actions (`component: field:{schema}::{key}`) answer JSON `{status, result, download, closeModal, redirect, form (SchemaDiff), notifications}` (`Concerns/HandlesFieldActions.php:62`); halt/cancel → `{status, notifications}` |
| same, auth pages (guest tokens) | ctx (guest) | Login `authenticate`: 5 failures then `auth.login.throttled` (`Auth/Pages/Login.php:138,106`), wrong → `errors.email`; Register `register`; RequestPasswordReset `request`; ResetPassword `reset` (broker token from the page URL); EditProfile `save`; EmailVerificationPrompt `resend` (success notification always; mails at most 2 per minute, `Auth/Pages/EmailVerificationPrompt.php:82`) | login: session `login_{guard}_{sha1}`, remember cookie, 302 to panel; register: user created + signed in; profile: 302 back + notification |
| same, MFA challenge page (`/multi-factor-challenge/{method?}`, guest token; `Auth/Pages/MultiFactorChallenge.php:168-243`) | ctx (guest) + pending challenge in session `alfakit.mfa.{panel}` `{user, remember, expires}` | no/expired challenge → 422 `code` `multi-factor.challenge.expired`; 5 wrong codes per 300 s then `challenge.throttled` (`:205`); wrong → `multi-factor.invalid_code`; method from the URL: app (TOTP, `Auth/MultiFactor/App/Totp.php`, replayed time step refused, cache `alfakit-mfa-app-step|{id}`), `recovery` (HMAC-SHA256(app.key, lower(code)), each used once), `email` (session `alfakit.mfa.{panel}-email-code` `{user, hash, expires}`, page GET emails a code; `resend` 1 per 60 s → warning, else success) | `completeChallenge()`: challenge cleared, guard login (remember from the challenge), session regenerated, optional remember-device, 302 `intended` or panel (`Auth/MultiFactor/MultiFactorAuthentication.php:96`). Login of a user with MFA: 302 to the challenge instead of signing in. PHP bug/quirk: `startChallenge()` stamps `expires` with `now()` but `getChallengedUser()` compares with `time()` (`:72-87`); the cases prepare the challenge with `expires` 4102444800 |
| same, profile MFA management | ctx | field actions of the profile infolist sections (`component: field:infolist::section-0` app, `section-1` email): `setUpAppAuthentication` (pending secret in session `alfakit.mfa.{panel}-app-setup`, code checked against it), `regenerateAppAuthenticationRecoveryCodes`, `removeAppAuthentication` (current password, 422 `current_password`), `setUpEmailAuthentication` (opening the modal emails a code), `removeEmailAuthentication` | JSON field-action answer with the re-rendered infolist; set-up flashes fresh recovery codes in session `alfakit.mfa-recovery-codes.{panel}` (download via `profile/recovery-codes`) |
| GET/POST `_alfakit/actions/modal` (`:36`) | ctx | as execute; hidden/unauthorised 403 (`:51`) | `toModalSchema()`; `mountUsing` halt → `{cancelled:true, notifications}` (`:66`) |
| POST `_alfakit/actions/undo` (`UndoController.php:38`) | undo token | missing 400 (`:42`); undecodable 400 (`Actions/Undo/UndoToken.php:62`); other panel / other user 403 (`:47-48`); claims expired or redeemed → 409 + danger notification (`:50,240`); stored context re-authorised (ctx); tenant mismatch 403 (`:62`); records gone 404, record policy 403 (`:225`) | strategies restore / snapshot / custom; success notification `actions.undo.notification`; JSON `{notifications}` or 302 back. Undo token claims `{n: nonce, p: panel, u: user, t: tenant, e: expires}`, payload in cache, one use (`redeem()` `:88`) |
| GET `_alfakit/actions/download/{download}` (`ActionDownloadController.php`) | `signed` | `owner` query must equal `ActionDownload::ownerKey()` 403 (`:21`); id `[A-Za-z0-9]{40}` 404; file missing 404 | file streamed with `name`/`type` query, deleted after send; link lives 5 min (`Support/ActionDownload.php:25,73`) |
| POST `_alfakit/schema/refresh` (`SchemaController.php:39`) | ctx | schema 404 (`Concerns/ResolvesSchemas.php:64`); action form of hidden/disabled action 403 (`:53`) | runs `afterStateUpdated` for `path` (old = `old` or server value); full payload, or `{partial, patches, fingerprints}` when `fingerprints` sent |
| GET `_alfakit/schema/options` (`:150`) | ctx | not a visible Select 404 (`:188`); disabled 403 | `{options:[{value,label}]}`; `values[]` → `{labels}` |
| POST `_alfakit/schema/validate` (`:80`) | ctx | step 404 (`:100`) | 204, 422 with that step's errors, halt → `{halted, notifications}` |
| POST `_alfakit/schema/deferred` (`DeferredSchemaController.php`) | ctx | missing 400 (`:33`); `{schema}::{key}` malformed 400; hidden/unknown 404; `only=badge` on non-tab 404 | `{component}` or `{badge}` |
| POST `_alfakit/table/cell` (`TableController.php:25`) | ctx | column missing/hidden/not updatable 404 (`:37`); TextColumn needs `editable()` + `spreadsheet()` (`:39`); record 404 (`:40`); `update` policy 403 (`:41`); column rules 422 `{errors.state}` | JSON `{state}`; Inertia → 302 back |
| POST `_alfakit/table/cells` (`:58`) | ctx | `changes` must be a list 422 (`:66`); > max changes 422 | `{saved:[{record,column,state,previous}], errors:[{record,column,messages}]}`, 422 when nothing saved (atomic) |
| POST `_alfakit/table/reorder`, `/columns`, `/totals` | ctx | columns: `reorderableColumns(false)` 404 (`:115`) | reorder `{ok}`/back (no-op when not reorderable); columns `{columns}` stored in session `alfakit.tables.{sha1 table key}.columns` (not in user preferences); totals `{total,lastPage,summaries?}` |
| POST `_alfakit/table/views` (`TableViewsController.php:34`) | ctx | no views 404 (`:42`); no user/save right 403 (`:60`); share needs `canManageSharedTableViews` 403 (`:66,110`); name blank/>120 422 (`:135`); > max views 422 (`:73`); preset target 403; unknown 404; bad operation 422 | `{views, view?, deleted?}`; slug = `Str::slug(name)-random6` |
| POST `_alfakit/locale` (`LocaleController.php`) | none | locale in `locales()` 422 / 302 back + errors | session `alfakit.locale`, cookie `alfakit_locale` 1 year (`:29-30`, `Localization/LocaleResolver.php:26-28`), `persistLocaleUsing()` for users, 302 back |
| POST `_alfakit/pages/call` (`PageMethodController.php:46`) | ctx | method 400 (`:57`); not `#[Expose]` 404 (`:60`); arguments not array 422 (`:65`); `authorize` ability 403; rules / type casts 422 `{result:null, notifications, errors, message}`; `rateLimit` → 429 `{retryAfter}` + danger notification (`:74`), key per panel/page/method/user (`:155`) | `{result, notifications, errors:null, reload?}`; redirect → `{redirect}`; Halt → `{halted:true}`; optional DB transaction |
| POST `_alfakit/dashboard/layout` (`DashboardLayoutController.php`) | ctx | not customizable 403 (`:31`); layout not a list or > 200 422 (`:42`); unknown id / bad span 422 `layout.{i}` (`:53`) | `{layout:[{id,span,hidden}], customized}`; `reset` clears |
| POST `_alfakit/conflicts` (`ConflictController.php`) | ctx | not EditRecord or `detectConflicts(false)` 404 (`:27`; on by default) | `{version, fields:[{path,label,theirs,mine,value}]}` |
| POST/DELETE `_alfakit/uploads`, `/uploads/chunks/*` (`UploadController.php`) | Authenticate | `policy` token (Crypt `{max,types,owner,exp}`, invalid → defaults, `Support/UploadPolicy.php:65`); file required / max KB 422; blocked or refused type 422 (`:184`); key malformed 400 (`:46`); chunk size floor 256 KiB; wrong chunk size / incomplete 422; unknown upload 404 | `{key:"tmp:{ulid}.{ext}", name, size, mime}` + metadata JSON next to the file; chunks `{upload, chunkSize, chunks, received}` |
| GET `_alfakit/global-search`, `command-palette` | Authenticate | tenancy: only under `/{tenant}` | `{groups:[{label,results:[{title,url,…}]}]}`; `{create, recent}` |
| POST `_alfakit/shortcuts` (`KeyboardShortcutsController.php`) | Authenticate | no user 401; not customizable 403 (`:24`); invalid 422 `Invalid shortcuts.` | `{shortcuts}` stored via UserPreferences (`alfakit_user_preferences` table when migrated) |
| GET `_alfakit/starter-kit` | Authenticate | not starterKit 404 | panel `toSchema()` + localization, csrf, translations; `Cache-Control: private, no-store` |
| `_alfakit/notifications*` (`NotificationsController.php`) | Authenticate | user without `notifications()` 403; unknown id 404 | index `{notifications, unreadCount, hasMore, page}` (20 per page, scoped by panel/tenant); read `{ok, unreadCount}` (`unread=true` marks unread) |
| GET `_alfakit/exports/{id}/download`, `imports/{id}/failed-rows`, `imports/example` | Authenticate + `signed` | not owner 404; format without file 404; not an Importer 404 | file download; failed rows / example CSV with UTF-8 BOM, header + `Error` column |
| POST `_alfakit/pwa/push`, DELETE | Authenticate | no user 403; push/VAPID not configured 404 (`PushSubscriptionController.php:70`); `endpoint` https URL, keys 422; p256dh 65 bytes, auth ≥ 16 422 (`:31`) | `{subscribed}`; row in `alfakit_push_subscriptions` |
| GET `manifest.webmanifest`, `sw.js`, `offline`, `pwa/icon-*` | none | `pwa()` off → no route; unknown icon 404 | manifest `application/manifest+json`, cache 1 h; sw `Service-Worker-Allowed: {scope}`, no-store; icons ETag md5, cache 1 day |
| POST `_alfakit/broadcasting/auth` | Authenticate | `realtime()` off 404; broadcaster answer, null → 403 empty | Echo auth; session reflashed |
| GET `_alfakit/standalone/components` | ctx | page not a standalone Component 400 | polled component schemas |
| POST `logout` | none | | guard logout, session invalidated, CSRF regenerated, 302 to login (`Auth/LogoutController.php`) |
| POST `impersonation/leave` | none | | session `alfakit.impersonation.{panel}` `{impersonator, back}`: signs the impersonator back in, 302 to `back`; none → 302 panel (`Auth/Impersonation/Impersonation.php:124`) |
| GET `email-verification/verify/{id}/{hash}` | Authenticate, `signed`, throttle 6/1 | not MustVerifyEmail / other id / hash ≠ sha1(email) 403 | marks verified, `Verified` event, success notification, 302 panel |
| GET `email-change-verification/{verify,block}/{id}/{token}` | `signed`, throttle 6/1 | invalid → danger (verify) / warning (block) notification | pending change in cache (`{email, token: sha256}`); 302 to profile (signed in) or login |
| GET `profile/recovery-codes` | Authenticate | no flashed codes 404 | text file, `Content-Disposition: attachment; filename="{brand-slug}-recovery-codes.txt"`, no-store |
| GET `/` (PanelHomeController) | Authenticate | registered only without a root page | 302 to panel URL |

Errors: JSON requests get Laravel's `{"message": "..."}` (empty for bare aborts; 422 adds
`errors`); HTML/Inertia requests get the HTML error page. Guests: JSON 401, HTML 302 to login
(session `url.intended`). `PreserveFlashData` (`Http/Middleware/PreserveFlashData.php`) keeps
pending flash data across internal-endpoint requests.

## Translation keys the server resolves (this folder's cases)

Static (controllers put these into JSON, flash or errors): `actions.rate_limited.{title,body}`,
`actions.undo.{conflict,expired,notification,unavailable}`, `auth.email_verification.verified`,
`email-change.{verified,blocked,invalid}`, `forms.file_upload.{chunk_failed,invalid_type,too_large,unavailable}`,
`import.failed_rows.error`, `panel.command_palette.create`, `panel.dashboard.customize.invalid`,
`tables.views.{invalid_name,too_many}`.

Resolved at runtime while the cases ran (168 keys, recorded by a translator spy; includes page
props and modal schemas): `actions.{create,edit,delete}.*` (label, modal.heading/submit,
notification, bulk.*), `actions.modal.{cancel,confirm,confirmation,submit}`,
`actions.password_confirmation.incorrect`, `actions.rate_limited.*`, `actions.undo.{done,expired,notification}`,
`auth.login.*`, `auth.register.*`, `auth.password_reset.{request,reset}.*`, `auth.profile.*`,
`auth.email_verification.verified`, `email-change.*`, `forms.actions.{cancel,create,create_another,created,save,saved}`,
`forms.file_upload.*`, `forms.wizard.{next,previous}`, `import.failed_rows.error`,
`auth.email_verification.*`, `multi-factor.*` (challenge, app, email, recovery, invalid_code, set_up, remove…), plus panel,
tables and notifications keys; full list: `/private/tmp/claude-501/s/275869755958/scratchpad/alfakit-fixture-keys-endpoints.txt`
(written by `fx_done()` to `$FX_KEYS_DIR`).

## Not generated, and why

- `SchemaController@options` branches for IconPicker, RichEditor mentions/blocks and
  ModalTableSelect (`table=1`, `pickerFilters`): field-specific, belong with form-field fixtures.
- `StandaloneController@components` success, `storeUpload`/`destroyUpload` (StandalonePanel
  `/_alfakit/uploads`, guests allowed with throttle 60/1): need a host-page standalone
  component; routes are in `routes.json`, the upload logic is UploadController's.
- `UndoController` snapshot strategy (EditAction undo) and conflict path: restore and custom
  are covered.
- Tenant billing route (`tenant.billing`, `Panel/Concerns/HasTenantBilling.php:182`): needs a
  billing provider (Cashier/Paddle) — route action comes from the provider.
- MFA "remember this device" (`multiFactorAuthenticationRememberDevice()`) and the profile's
  recovery-code dismiss action: not exercised.
- Page routes (login, register, password reset, profile, MFA challenge, email verification
  prompt, tenant registration/profile, resource pages): Inertia pages, see `../pages`; their
  submits are the guest-token `actions.execute` cases here.
- `BroadcastingAuthController` with a real broadcaster (only the null broadcaster's 403).
- `ActionController` `replaceMountedAction`, `cancelParentActions`, `parentData` flash keys:
  shape documented above, no dedicated case.
