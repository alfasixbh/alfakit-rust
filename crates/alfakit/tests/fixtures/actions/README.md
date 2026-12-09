# Golden fixtures: actions and notifications

Generated from the PHP package (`packages/alfakit/src/Actions`, `src/Notifications`) by
`generate.php`; the Rust port must produce the same JSON and the same server behaviour.

```bash
ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/actions/generate.php
# one class only (note: the folder is cleaned first): FX_ONLY=DeleteAction php …
```

Needs the alfakit monorepo with `composer install` (Testbench). Shared harness:
`../_php/server-lib.php` (fresh app per case, SQLite in memory, time frozen at
2026-01-01 12:00:00 UTC, UUIDs `00000000-0000-4000-8000-00000000000n`, seeded `Str::random`,
fixed `app.key`). Throwaway panel classes: `setup.inc.php` (also embedded in every file as
`setup`). Running it twice gives identical files.

## Fixture format

One file per class: `{class, source, methods, setup, helpers, cases, uncovered, normalised}`.

- `methods`: every public method with its PHP signature and `file:line`.
- `setup`: the panel classes (`FxActions\*`); `helpers`: the PHP of `fxa()` (how a case is
  placed, rendered, opened and run). Models/tables: `Fx\*` in `_php/server-lib.php`.
- `cases[]`: `name`, `php` (exactly what ran; `$app` is the test app), then for actions:
  - `schema`: the action as the page sent it (`Action::toSchema()` / `ActionGroup::toSchema()`),
    or the whole slot list when the case is about visibility/order (`'*'`);
    `{"<not rendered>": [...]}` = the action was not in the slot (hidden/unauthorised).
  - `modalRequest` + `modal`: `GET /fx/_alfakit/actions/modal?token&action&component&record|bulk&records`
    (`Action::toModalSchema()`), captured as `{status, headers, body}`.
  - `runRequest` + `run`: `POST /fx/_alfakit/actions` (Inertia) with
    `{token, action, component?, record?, bulk?, records?, allRecords?, data, arguments, confirmPassword?, mountedData?}`;
    `run` = `{status, headers.Location, flash.errors}` (array when run several times).
  - `nextPage` + `nextPageFlash`: the Inertia `flash` object of the page the redirect lands on
    (`alfakitAction`, `alfakitNotifications`).
  - `after`: database/session state after the run.
  - `tokens`: decrypted payloads of `<token#n>` placeholders (context, undo, upload policy).
  - Notification cases: `toArray`, `databaseMessage`, `broadcastMessage`, `storedRow`
    (the `notifications` row), `bellMenu` (`serializeDatabaseNotifications()`), `broadcast`.
- `uncovered`: public setters never called by a case (for subclasses only the methods the
  parent lacks; inherited ones are covered in `Action.json` / `BulkAction.json` / `ActionGroup.json`).
- `normalised`: what was replaced by placeholders.

Fixed context of every action case: panel `fx` (`login()`, `ActionsPage` at `/fx/actions`,
`PostResource` at `/fx/posts` with view/edit pages and `comments` (HasMany) / `tags`
(BelongsToMany) relation managers, `UserResource` at `/fx/users`), user #1 signed in
(password `password`), posts #1 Hello (comment #1, tag #1 attached with pivot note) and #2
World. Table rows are sorted by key descending, so the first row is post #2. Relation
manager tables come from the lazy prop (`X-Inertia-Partial-Data: alfakitLazy`).

## Files

| File | Class | Cases | Uncovered setters |
|---|---|---|---|
| `Action.json` | `Actions\Action` | 117 | clearConfigurations, context, fieldComponent, mutateFormData, mutateRecordDataUsing, opensDatabaseNotifications, parentAction, parentGroup, providePasswordConfirmation, requiresConfirmationResolved, schemaComponent, selectionTable, sendSuccessNotification, sendsAuthorizationNotification, skipsConfirmationWhenUndoable, splitPivotData |
| `ActionGroup.json` | `Actions\ActionGroup` | 16 | clearConfigurations, context, fieldComponent, parentGroup, schemaComponent |
| `AssociateAction.json` | `Actions\AssociateAction` | 3 | relationManager |
| `AttachAction.json` | `Actions\AttachAction` | 6 | allowsDuplicates, relationManager |
| `BulkAction.json` | `Actions\BulkAction` | 12 | receivesSelectedKeys, selectedRecordsQuery |
| `BulkActionGroup.json` | `Actions\BulkActionGroup` | 3 | - |
| `CreateAction.json` | `Actions\CreateAction` | 11 | offeredBeforeRecord |
| `DeleteAction.json` | `Actions\DeleteAction` | 8 | offeredBeforeRecord |
| `DeleteBulkAction.json` | `Actions\DeleteBulkAction` | 3 | offeredBeforeRecord |
| `DetachAction.json` | `Actions\DetachAction` | 2 | - |
| `DetachBulkAction.json` | `Actions\DetachBulkAction` | 2 | - |
| `DissociateAction.json` | `Actions\DissociateAction` | 2 | - |
| `DissociateBulkAction.json` | `Actions\DissociateBulkAction` | 2 | - |
| `EditAction.json` | `Actions\EditAction` | 9 | - |
| `ExportAction.json` | `Actions\ExportAction` | 4 | fake |
| `ExportBulkAction.json` | `Actions\ExportBulkAction` | 2 | fake, job |
| `ForceDeleteAction.json` | `Actions\ForceDeleteAction` | 3 | offeredBeforeRecord |
| `ForceDeleteBulkAction.json` | `Actions\ForceDeleteBulkAction` | 2 | offeredBeforeRecord |
| `HistoryAction.json` | `Actions\HistoryAction` | 3 | findVersion, offeredBeforeRecord |
| `ImpersonateAction.json` | `Actions\ImpersonateAction` | 2 | - |
| `ImportAction.json` | `Actions\ImportAction` | 2 | fake, job, startImport |
| `LocaleSwitcher.json` | `Actions\LocaleSwitcher` | 3 | - |
| `Notification.json` | `Notifications\Notification` | 28 | assertNotNotified, assertNotified, attachUndoToSent, clearConfigurations, countSent, fromDatabase, tenant |
| `NotificationAction.json` | `Notifications\Actions\Action` | 11 | clearConfigurations |
| `ReplicateAction.json` | `Actions\ReplicateAction` | 3 | offeredBeforeRecord |
| `RestoreAction.json` | `Actions\RestoreAction` | 3 | offeredBeforeRecord |
| `RestoreBulkAction.json` | `Actions\RestoreBulkAction` | 2 | offeredBeforeRecord |
| `ViewAction.json` | `Actions\ViewAction` | 4 | offeredBeforeRecord |

Total: 28 files, 268 cases.

Not covered, and why: `clearConfigurations`/`configureUsing` (global static config),
`context`/`schemaComponent`/`fieldComponent`/`parentAction`/`parentGroup`/`selectionTable`/
`splitPivotData`/`relationManager`/`selectedRecordsQuery` (wiring the page, table and
controller call; exercised indirectly by every page/relation-manager case),
`providePasswordConfirmation`/`mutateFormData`/`sendSuccessNotification` (called by the
controller during `run`), getters-like `opensDatabaseNotifications`/`requiresConfirmationResolved`/
`sendsAuthorizationNotification`/`skipsConfirmationWhenUndoable`/`allowsDuplicates`/
`receivesSelectedKeys`/`findVersion`, test helpers (`fake`, `assertNotified`,
`assertNotNotified`, `countSent`, `attachUndoToSent`), `Notification::tenant()` (needs a
tenancy panel; `forAllTenants()` is covered), `ImportAction::startImport`/`job` and the
import run (needs a CSV upload through the upload endpoint: endpoints folder),
`offeredBeforeRecord` on Create/Delete/… (same trait as EditAction, covered there),
`ExportBulkAction::job`. The undo endpoint itself (`POST /_alfakit/actions/undo`) and the
download link are in the endpoints folder; here only the undo token issued by a run.

## Server behaviour beyond JSON

| Behaviour | What happens | Source |
|---|---|---|
| Resolve | Token → page (`ResolvesContext`); `action` name, `parent>child` for nested modal actions; `component`: `page`/null, `table`, `table:name`, `relationManager:Class`, `widget:Class`, user/tenant menu, commands. Unknown action 404, empty name 400. | `Http/Controllers/ActionController.php:258-325`, `Pages/Concerns/HasActions.php` `resolveAction` |
| Record / selection | `record` → `$table->getRecord()` (404 if missing); bulk (`bulk=1` or `records[]`) → `whereKey(records)` within the table query (withTrashed for SoftDeletes), `allRecords=1` → filtered+sorted query; non-selectable rows dropped. Bulk outside a table 400. | `ActionController.php:279-357` |
| Modal | 403 unless visible and authorised; `mountUsing` halt/cancel → `{cancelled: true, notifications: [...]}` (200). Field actions POST the form state. | `ActionController.php:36-71` |
| Link actions | Executing an action with a URL → 400 "opens a URL and cannot be executed". | `ActionController.php:89` |
| Authorisation | Unauthorised: 403, or with `authorizationNotification()` a danger toast with the message + `alfakitAction.status = halted`. Hidden/disabled → 403. `authorize('ability')` = `Gate::inspect(ability, record)`: with no policy/gate the action is hidden (case "authorize ability string"). Prebuilt actions use the resource/policy (`Support/Authorization.php`: no policy → allowed unless `strictAuthorization()`). | `Actions/Action.php:518-534`, `Actions/Concerns/CanBeAuthorized.php:39-124` |
| Password confirmation | Input `confirmPassword`; missing/wrong → validation error on `confirmPassword` ("The password is incorrect."), 5 failures/min per user+IP (`alfakit-password-confirmation:sha1(id|ip)`) → throttled message; success stores `auth.password_confirmed_at` (real `time()`), remembered `rememberForMinutes` or `auth.password_timeout` (10800 s). Modal flag `passwordConfirmation: true` only while confirmation is due. | `Actions/Concerns/CanRequirePasswordConfirmation.php:23-130` |
| Rate limit | `rateLimit(max, decaySeconds=60)`, key `alfakit-action:sha1(panel|page class|action path|user:id or ip:IP)`; checked before validation, hit after validation; when exceeded: danger toast "Too many attempts" / "Please wait N seconds…" (`trans_choice`) and `halted` — still a 302, never 429. | `Actions/Concerns/CanBeRateLimited.php:60-125`, `Action.php:537,561` |
| Order of execution | authorise → password → rate limit → mount/apply client state → `beforeFormValidated` → validate → `afterFormValidated` → `mutateFormDataUsing` → hit rate limit → prepare undo → [transaction: `before` → handler → `after`] → success notification if none sent → issue undo. Fixture "lifecycle hooks order". | `Actions/Action.php:514-597` |
| Validation | Form errors → Laravel `ValidationException`: 302 back with session `errors` bag (`default`), no `alfakitAction` flash. | `Action.php:554` |
| Transactions | `databaseTransaction()` (or page/panel default) wraps hooks+handler in `DB::transaction`; an exception rolls back and surfaces as 500. | `Actions/Concerns/CanUseDatabaseTransactions.php:44-47` |
| Halt / cancel | `halt()` → flash `alfakitAction {name, status: halted}`; `cancel()` → `cancelled`; both 302 back. | `ActionController.php:100-110` |
| Success | Flash `alfakitAction {name, status: success, closeModal, deselectRecords (bulk), cancelParentActions, parentData, replaceMountedAction {name, arguments, hasModal}, download}` (nulls dropped); redirect to `successRedirectUrl` (`Support\Url::sanitize`; absolute https URLs are kept) else `back()`. A handler's own redirect is returned as is (still flashes). `wantsJson` without X-Inertia → `{result}` JSON. | `ActionController.php:112-154` |
| Downloads | A file response to an Inertia run is stored and returned as a signed one-time link `/_alfakit/actions/download/{hash}?expires&name&owner&type&signature` (lifetime `ActionDownload::LIFETIME` min) in `alfakitAction.download`. | `ActionController.php:116-119`, `Support/ActionDownload.php:45-80` |
| Undo | `undoable()` issues an undo token (encrypted `{n, p: panel, u: user, t: tenant, e: expiry}`) attached to the last (preferably success) toast as `undo {token, seconds, url}`, duration raised to ≥ seconds×1000. Strategies restore / snapshot (`undoTrackedAttributes`) / custom (`undoUsing`). | `Actions/Concerns/CanBeUndone.php:63-260`, `Notifications/Notification.php:363-398` |
| Notifications (toast) | `send()` → `Inertia::flash('alfakitNotifications', [...])` (session `inertia.flash_data`); delivered as page `flash.alfakitNotifications` on the next Inertia response. Default duration 6000, `persistent()` → `"persistent"`; status sets icon (`circle-check`, `circle-x`, `triangle-alert`, …) and iconColor. | `Notifications/Notification.php:38,268-345` |
| Notifications (database) | `sendToDatabase()` → row type `AlfaSix\Alfakit\Notifications\DatabaseNotification`, `data` = `toArray()` (+ tenant keys); bell menu = `fromDatabase()` (`id` = row id, `date` = created_at ISO-8601) + `readAt`. Foreign rows: body sanitised, unsafe action URLs dropped. | `Notification.php:293-330,442-487,511` |
| Notifications (broadcast) | `broadcast()` → `BroadcastNotification` via `broadcast`, type `alfakit.notification`, data = `toArray()`; bell refresh type `alfakit.database-notifications.sent` with `[]`. | `Notifications/BroadcastNotification.php`, `Notifications/Concerns/CanBeBroadcast.php` |
| Impersonation | Visible when the signed-in user implements `CanImpersonate`, the target is another user (id or class differs) and gates allow; run stores session `alfakit.impersonation.{panel}` = `{impersonator, back}`, logs in as target, migrates the session, redirects to `redirectTo` or the panel. | `Auth/Impersonation/Impersonation.php:34-90`, `Actions/ImpersonateAction.php` |
| Prebuilt CRUD | Create/Edit/View become links to resource pages when there is no form (`url`, no modal); Delete on an edit/view page redirects to the index; Delete/Restore/ForceDelete visibility depends on `trashed()`; relation-manager create/attach/associate go through the relationship (pivot columns split by `splitPivotData`). | `Actions/CreateAction.php`, `EditAction.php`, `DeleteAction.php`, `AttachAction.php`, `AssociateAction.php` |

## Translation keys the server put into JSON while these cases ran

Recorded through the translator (`alfakit::` keys), so they include keys of the page chrome
rendered around the actions. Files under `packages/alfakit/resources/lang/en/`.

- `actions.php` (73): associate.label, associate.modal.heading, associate.modal.submit, associate.notification, attach.label, attach.modal.heading, attach.modal.submit, attach.notification, bulk.some_failed, create.create_another, create.label, create.modal.heading, create.modal.submit, create.notification, delete.bulk.heading, delete.bulk.notification, delete.label, delete.modal.heading, delete.modal.submit, delete.notification, detach.label, detach.modal.heading, detach.modal.submit, detach.notification, detach_bulk.heading, detach_bulk.notification, dissociate.label, dissociate.modal.heading, dissociate.modal.submit, dissociate.notification, dissociate_bulk.heading, dissociate_bulk.notification, edit.label, edit.modal.heading, edit.modal.submit, edit.notification, force_delete.bulk.heading, force_delete.bulk.notification, force_delete.label, force_delete.modal.description, force_delete.modal.heading, force_delete.modal.submit, force_delete.notification, history.empty, history.events.baseline, history.events.updated, history.label, history.modal.close, history.modal.heading, history.restore.label, history.restore.modal.description, history.restore.modal.heading, history.restore.modal.submit, modal.cancel, modal.close, modal.confirm, modal.confirmation, modal.submit, password_confirmation.incorrect, rate_limited.body, rate_limited.title, replicate.label, replicate.modal.heading, replicate.modal.submit, replicate.notification, restore.bulk.heading, restore.bulk.notification, restore.label, restore.modal.heading, restore.modal.submit, restore.notification, view.label, view.modal.heading
- `export.php` (11): bulk_label, label, modal.column_labels, modal.columns, modal.description, modal.heading, modal.submit, notifications.completed.body, notifications.completed.download_csv, notifications.completed.download_xlsx, notifications.completed.title
- `forms.php` (7): actions.cancel, actions.save, modal_table_select.heading, modal_table_select.select, translatable.editing_language, wizard.next, wizard.previous
- `impersonation.php` (3): action, modal_description, modal_heading
- `import.php` (8): label, modal.columns, modal.example, modal.file, modal.heading, modal.max_rows, modal.skip_column, modal.submit
- `panel.php` (11): command_palette.placeholder, errors.403.body, errors.403.title, errors.404.body, errors.404.title, errors.default.body, errors.default.title, global_search.placeholder, resources.edit.breadcrumb, resources.edit.title, resources.list
- `tables.php` (12): columns.reset, columns.toggle, empty.heading, filters.apply, filters.label, filters.remove_all, filters.reset, grouping.trigger, reorder.start, reorder.stop, search.placeholder, selection.bulk_actions
- `ui.php` (4): (whole file), developed_by, table.deselect_all, table.select_all

Used in src/Actions and src/Notifications but not reached by a case (static grep):

`actions.bulk.all_failed`, `actions.bulk.unauthorized_records`, `actions.history.events.created`, `actions.history.events.deleted`, `actions.history.events.restored`, `actions.history.events.reverted`, `actions.history.restore.notification`, `actions.password_confirmation.throttled`, `actions.undo.done`, `export.notifications.completed.download_`, `export.notifications.completed.failed`, `export.notifications.max_rows.body`, `export.notifications.max_rows.title`, `export.notifications.started.body`, `export.notifications.started.title`, `forms.file_upload.unavailable`, `import.column_number`, `import.failures.record_not_found`, `import.failures.relationship_not_found`, `import.failures.unauthorized`, `import.failures.unexpected`, `import.notifications.completed.body`, `import.notifications.completed.download_failed_rows`, `import.notifications.completed.failed`, `import.notifications.completed.title`, `import.notifications.started.body`, `import.notifications.started.title`, `import.validation.max_rows`.

`ui.php` keys belong to the client bundle (`alfakit.translations`), except `developed_by` (credit footer HTML); "(whole file)" is the bundle load itself.

## Cases that encode behaviour fixed in 0.1.1 (PHP 0.2.15)

These fixtures were generated from PHP 0.2.13, before the fixes; regenerate them from PHP
0.2.15 or later.

- `Action.json` "run: successRedirectUrl external is sanitised?": PHP answered `302` to
  `https://evil.example/x` (an open redirect). Since 0.1.1 (PHP 0.2.15) an external success URL
  without `external: true` is ignored and the browser goes back. The fixture harness doesn't
  compare the `Location` (an external one isn't followed either way), so the case still passes;
  `tests/fixes_0_1_1.rs` holds the fixed expectation.
