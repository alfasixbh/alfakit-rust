# Table golden fixtures

Generated from the PHP package (`/Users/faizan/Herd/alfakit/packages/alfakit/src/Tables`, alfakit commit in each file's `generatedBy`) by running it in-process: Orchestra Testbench via AlfaKit's own `Tests\TestCase`, in-memory SQLite, one fresh app/database/session per case, `Carbon::setTestNow('2026-01-15 12:00:00')`, locale `en`, timezone `UTC`.

```bash
php crates/alfakit/tests/fixtures/tables/generate.php                 # all 459 cases, ~1 min
php crates/alfakit/tests/fixtures/tables/generate.php --filter Group  # subset (rewrites only those files)
ALFAKIT_FIXTURES_OUT=/tmp/x php .../generate.php                      # write elsewhere (two runs diff clean)
```

`ALFAKIT_ROOT` points at the alfakit checkout (default `/Users/faizan/Herd/alfakit`). The generator writes nothing into that repo.

## File format

`<Class>.json` (class basename; `Columns\Layout\Component` is `LayoutComponent.json`, the six enums share `Enums.json`):

| key | meaning |
|---|---|
| `class`, `type`, `extends` | PHP class, the JSON `type` string it emits, parent fixture |
| `methods` | every public fluent method (return `static`/`self`, plus `make`) declared by the class or its traits, by reflection: `name`, `signature`, `source` (file:line). Inherited ones are in the parent's file. Form-field subclasses list only methods under `src/Tables`. Not all change the JSON or query: `table`, `record`, `rowLoop`, `serializingRows`, `column`, `model`, `state`, `configure` are plumbing set by the owner; observed no-ops are visible in the cases (e.g. `Column::extraAttributes()`, SelectFilter option `icons/colors/descriptions/disableOptionWhen`, CheckboxColumn `editable(false)`). |
| `calledInOtherFixtures` | methods exercised by cases in another file (base classes) |
| `uncovered` / `uncoveredReasons` | methods no case calls, and why (only `configure()`: the `configureUsing()` hook) |
| `cases[]` | `name`, `php` (evaluated with the imports in `PRELUDE` in generate.php), optional `setup`, `state` (query string of `GET /admin/posts?…`), `headers`, `wrapper`, `json`, `sql`, `throws` |
| `normalised` | rules for values that are hashes, encodings or environment-dependent |

How `json` is produced:

* `php` returns a `Table`: `$table->state(TableState::fromRequest($request, $table->getQueryStringIdentifier()))->toSchema()`, the whole block unless the case has `pick` (then only those top-level keys).
* returns a column / filter / constraint / group: wrapped (see `wrapper`) in `Table::make()->query(Post::query())…->defaultSort('id')`; `json` keeps the relevant part (`column` + each record's `cell`; `filter` + `filterState` + `filterIndicators` + `recordKeys`; `constraint` + `ruleTree` …).
* returns anything else ("(server)" cases): that value, after `Serializable::value()`.
* `sql`: every query run during serialisation (or during the whole case for server cases), in order, `sql` + `bindings` (SQLite grammar; bindings after `prepareBindings`, so booleans are `1`/`0` and dates strings).
* `throws`: exception class, message and HTTP status for cases expected to abort.

Fixture files are written with `JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION`; key order is PHP's. `JSON_PRESERVE_ZERO_FRACTION` is the fixtures' flag, not the wire's: Inertia/Laravel encode `3.0` as `3` and escape `/`. Contract points the Rust port must copy:

* `Serializable::compact()` (Support/Serializable.php) drops `null` keys at the top level of each component/cell only; nested arrays keep their nulls (e.g. `emptyState.description: null`, `emptyState.actions: null`). `HasGroups`/`HasSavedViews` use `array_filter(!== null)` with the same effect.
* An empty PHP array is `[]` even where an object is meant: a cell whose keys are all null is `[]` (Delta's `rating` cell), `filters: []` in TableState, `state: []` of a saved view.
* Integer-like string keys stay strings in JSON objects (`{"1": "News"}`) but ternary/select options are lists of `{value, label}` with string values.
* Cell `state` of a `TextColumn` is the formatted string (`"5"` for an integer); other columns keep the raw type (`IconColumn`/`ViewColumn`/`TextInputColumn` give `5`, `true`).

## Seed data (every case)

users 1 Ada, 2 Bob · categories 1 News, 2 Art · tags 1 News, 2 Art · posts (`Post`, soft deletes):

| id | title | author | category | is_published | rating | status | published_at | other |
|---|---|---|---|---|---|---|---|---|
| 1 | Alpha | Ada | News | true | 5 | published | 2026-01-05 10:00 | content `First **post**`, meta `{color:red,priority:2}`, tags_list `[php,laravel]`, images `[posts/a.jpg, https://cdn.example.com/b.png]`, tags News+Art, 3 comments (sort 1,2,3) |
| 2 | Beta | Bob | Art | false | 3 | draft | null | tags_list `[rust]`, tag Art, 1 comment |
| 3 | Gamma | Ada | Art | true | 1 | draft | 2026-02-01 09:00 | content `Third`, meta `{color:blue}`, tags_list `[]`, images `[]` |
| 4 | Delta | — | — | false | null | archived | null | |
| 5 | Epsilon 50%_off | Bob | News | true | 4 | published | 2026-01-10 08:30 | |
| 6 | Zeta (trashed) | Ada | Art | false | 2 | draft | null | soft-deleted |

Fixtures used from the PHP test suite: models `Post`, `User`, `Category`, `Tag`, `Comment` (`tests/Fixtures/Models`), enum `PostStatus` (`tests/Fixtures/PageTable/PostStatus.php`, labels "Draft copy"/"Live"/"Archived", colours gray/success, icons pencil/circle-check), panel `admin` (`TestPanelProvider`).

## Classes

47 fixture files cover 52 PHP classes/enums (`Enums.json` holds the six enums). Endpoints are under the panel's `/_alfakit` prefix (`config('alfakit.system_route_prefix')`, Panel.php:2128-2145) and authorise from the encrypted context `token` (Http/Controllers/Concerns/ResolvesContext.php:23), not route middleware. Every table endpoint also takes `component` (`table`, `table:{name}`, `relationManager:{name}`, `widget:{name}`, TableController.php:123-141) and `tableQuery` (the page's query string, filtered by `TableQueryString`).

| class (file) | JSON type | endpoints at runtime | server behaviour beyond JSON (src/…) |
|---|---|---|---|
| Table | `Table` | `POST table/cell` (inline edit), `table/cells` (spreadsheet batch), `table/reorder`, `table/columns`, `table/totals`, `table/views`; `GET schema/options` (searchable select filters / remote SelectColumn options via `getFiltersSchema()`), `POST actions` (record/header/bulk actions, selection via `getSelectedRecords`) | pipeline `getFilteredSortedQuery` Tables/Table.php:329 (base-query filters → filters → search → column searches → grouping order → sort → eager loads + aggregates); search Table.php:368-433 (split on `\s+`, every term ANDed, columns ORed; `searchUsing` replaces); sort Table.php:457-547 (requested visible sortable column, else reorder column, else default; primary key tiebreak `desc` when no order); per page Table.php:1944; pagination modes Concerns/HasPaginationMode.php:82 (past-the-end page shows the last page, cursor needs named order columns, load-more/infinite = `limit page*perPage+1`); selection limits Table.php:1701-1747 (422); selection scope Table.php:1783; reorder writes Table.php:2052-2148 (swap held positions, renumber when tied, 404 for keys outside the query, transaction); deferred totals Concerns/CanDeferTotals.php:64,106; spreadsheet save Concerns/HasSpreadsheet.php:114 (authorize `update`, conflict check against `original`, atomic transaction, max 1000 changes); session persistence Concerns/PersistsStateInSession.php:149; saved/preset views Concerns/HasSavedViews.php:351,645; column order session Concerns/CanReorderColumns.php:69-111; custom `records()` search/sort/filter in PHP Concerns/HasCustomRecords.php:185-448; live updates channels need a realtime panel + user (Realtime/Concerns/HasLiveUpdates.php:87) |
| TableState | — (input) | every table request | Tables/TableState.php:50 (scalar-only hardening, `present` keys, `?group=` = explicit none, `loadDeferred` from `X-Inertia-Partial-Component`, `{id}_` prefix) |
| TableQueryString | — (input) | cell, cells, reorder, totals (with `page`/`cursor`), views | Tables/TableQueryString.php:23 (only table-state keys, optional identifier prefix, request query wins) |
| Column | class basename (custom subclasses keep their own name; subclasses of built-ins keep the built-in's) | — | sort Columns/Column.php:381-493 (relationship = correlated `(select … limit 1)`, aliased `alfakit_sort_*` under cursor pagination, nested tables aliased); search Column.php:558-581 + Support/SearchQuery.php:24 (`like ? escape '!'`, `%`/`_`/`!` escaped; `forceSearchCaseInsensitive` → `lower(col) like lower(term)`; pgsql: `cast(col as text) ilike`); aggregates Columns/Concerns/HasRelationshipAggregates.php:101 (`withCount`/`withExists`/`withAggregate`, search via raw sub-select); eager loads Table.php:549 |
| TextColumn | `TextColumn` | `table/cell` only with `editable()` in a `spreadsheet()` table (TableController.php:39) | formatting Support/Concerns/CanFormatState.php (date/money/numeric use the panel locale/timezone), `editState` only in spreadsheet tables; editable relationship columns need `updateStateUsing` |
| IconColumn | `IconColumn` | — | boolean defaults circle-check/success, circle-x/danger; list state → `icons[]` (Columns/IconColumn.php:122) |
| ImageColumn | `ImageColumn` | — | URLs via `Storage::disk()->url()` / `temporaryUrl()` for private visibility, `checkFileExistence` hits the disk (Columns/ImageColumn.php:196) |
| ColorColumn | `ColorColumn` | — | — |
| CheckboxColumn | `CheckboxColumn` | `POST table/cell` | state cast to bool; `updateState` Columns/Concerns/CanUpdateState.php:145 (403 disabled, 422 non-scalar, validation rules, hooks, `updateStateUsing`, else `setAttribute`+`save`); authorises `update` on the record (TableController.php:41) |
| ToggleColumn | `ToggleColumn` | `POST table/cell` | as CheckboxColumn |
| TextInputColumn | `TextInputColumn` | `POST table/cell` | `''` → null, numeric cast when `type('number')` |
| SelectColumn | `SelectColumn` | `POST table/cell`; `GET schema/options` (`__columnOptions.{name}` path) when options are searched on the server | validates against options/relationship (`In` rule), `ignoreRecord` (Columns/SelectColumn.php:333-482) |
| ViewColumn | `ViewColumn` (`component` = view name) | — | — |
| ColumnGroup | `columnGroups[]` | — | groups of visible columns only |
| LayoutComponent (Split, Stack, Grid, Panel) | `contentLayout[]` node `type` = `Split`/`Stack`/`Grid`/`Panel`, columns as `{type:"Column",name}` | — | a layout turns off `reorderableColumns` and `spreadsheet` |
| Summarizer, Sum, Average, Count, Range | `summaries.{page,all}.values.{column}[]`, `recordGroups[].summary` | `table/totals` with `deferTotals()` | queries wrap the filtered query: `select agg(attr) from (…) as alfakit_summary` (Columns/Summarizers/Summarizer.php:184); page summary only when the page holds fewer rows than the total; Count `icons()` groups by state |
| SelectColumnOptionsField | form field `SelectColumnOptionsField` in `getFiltersSchema()` under group `alfakit:column-options` | `GET schema/options` | HTML option labels sanitised when `allowOptionsHtml` |
| BaseFilter | filter `type` = class basename; form under `schema[]` with state paths `{filter}.{field}` | `GET schema/options` (searchable selects) | `isActive` decides `apply`; `baseQuery` always applies (also to `getRecord`/selection); closures typed `Builder` are skipped for custom records (Filters/BaseFilter.php) |
| Filter | `Filter` (field `isActive` Checkbox/Toggle) | — | custom forms start from a blank state of every field |
| SelectFilter | `SelectFilter` (field `value` or `values`) | `GET schema/options` when searchable without preload | Filters/SelectFilter.php:199 (`where`/`whereIn`, relationship `whereHas … whereIn owner key`, `__empty` → `whereDoesntHave` OR …) |
| EmptyOptionSelect | field `Select` | `GET schema/options` | `__empty` option first, also in search results matching its label |
| TernaryFilter | `TernaryFilter` (field `value`, options `1`/`0`) | — | Filters/TernaryFilter.php:120 (`where col = bool`, nullable → `whereNotNull`/`whereNull`, custom `queries`) |
| TrashedFilter | `TrashedFilter` | — | blank → `withoutTrashed`, `1` → `withTrashed`, `0` → `onlyTrashed`; no-op without SoftDeletes |
| Indicator | `filterIndicators[]` `{filter,label,removeField?,removable:false?}` | — | strings or Indicator objects from `indicateUsing` |
| QueryBuilder | `QueryBuilder` (field `query` of type `QueryBuilderRules`) | — | rule tree validation Filters/QueryBuilder.php:236 (maxDepth, maxRules budget, invalid rules dropped, combinator and/or); each rule in its own `where (…)`; more than 5 indicators → 4 + "and N more" |
| QueryBuilderRules | form field `QueryBuilderRules` (`constraints`, `maxDepth`, `constraintPickerColumns`, `constraintPickerWidth`) | — | — |
| Constraint + Text/Number/Date/Boolean/Select/Relationship | `constraints[].type` = `text`/`number`/`date`/`boolean`/`select`/`relationship`; operators `{name,label,input}` | — (relationship/select options are inlined in the constraint `options`) | Constraint.php:319 (dotted attribute or `relationship()` → `whereHas`; relationship `is_blank` → `whereDoesntHave(… not null)`); Text: `lower(col) like ?` **without escaping `%`/`_`** and negations `or col is null` (TextConstraint.php:49); Number: `not_equals` keeps nulls; Date: day/month/year bounds in the panel timezone (DateConstraint.php:105); Select: `is_not` keeps nulls; Relationship: `has` → `whereHas … whereIn key`, `has_min/has_max` counts (RelationshipConstraint.php:182) |
| Operator, IsRelatedToOperator | custom operators in `operators[]` with `input` (`none`/`text`/`number`/`date`/`datetime`/`month`/`year`/`select`) and `options` | — | `validateValue` per input (Operator.php:149); IsRelatedToOperator only configures the RelationshipConstraint (its relationship name is ignored) |
| Group | `groups[] {id,label}`, `grouping {group,label,direction,collapsible?,collapsedByDefault?,groupsOnly?}`, `recordGroups[] {key,title,description?,icon?,color?,summary?,collapsible?}`, `records[].group` | — | order Grouping/Group.php:407 (relationship → sub-select), scope by key Group.php:422 (date → day bounds in panel tz); groupsOnly reads every group (cursor, max 1000) or `groupQueryUsing` |
| TableView | `views.items[] {key,label,icon?,type:"preset",default?}` | `POST table/views` | view state fills absent request keys; explicit `?view=` marks them present; `modified` compares request keys with the view (Concerns/HasSavedViews.php:351-590) |
| SavedTableView | `views.items[] {key,label,icon?,type:"personal"/"shared",editable?,default?}` | `POST table/views` (`operation` default/create/update/rename/share/delete, `target`, `name`, `shared`, `none`; Http/Controllers/TableViewsController.php:35) | rows in `alfakit_table_views` scoped by panel, `getTableViewsKey()`, tenant; `visibleTo` = own + shared (Views/SavedTableView.php:85); max 50 per user; user default in `alfakit_user_preferences` |
| Enums | ColumnManagerLayout, ColumnManagerResetActionPosition, FiltersLayout, FiltersResetActionPosition, PaginationMode, RecordActionsPosition values | — | non-default values only are emitted for column-manager/reset positions |

Column visibility (the column manager) is not an endpoint: toggled columns travel in the `columns[]` query key (`columns=` = none shown) and, with `persistColumnsInSession()`, in the session; column order is `POST table/columns` + session.

Not tables but used by them (other fixture sets): actions (`Action`/`BulkAction`/`ActionGroup` JSON inside `recordActions`, `headerActions`, `bulkActions`, `emptyState.actions`, `triggerActions`), form fields inside filter `schema`, exports (`ExportAction` + `ImportExportController` download routes, Panel.php:2202).

## Not generated, and why

* **PostgreSQL / MySQL SQL**: SQLite only. Dialect branches to port by reading: `SearchQuery::contains` (pgsql `cast(col as text) ilike ? escape '!'`, Support/SearchQuery.php:24-38), `Column::applyAggregateSearch` (Columns/Column.php:586-610), DateConstraint bounds (DateConstraint.php:105-160).
* **Realtime channels** in `live`: the test panel has no realtime driver, so `live.channels` is always `[]` (RealtimeChannels::forModel).
* **Endpoint HTTP round trips** (`/_alfakit/table/*` with a context token): the cases call the methods those controllers call (`saveSpreadsheetChanges`, `reorderRecords`, `persistColumnOrder`, `getDeferredTotals`, `updateState`, `getFiltersSchema`) instead; the controllers add only context resolution, `TableQueryString::apply` and status codes (TableController.php).
* **Pivot state** (`Column::getPivotState`, a relation manager over a pivot) and tenancy-scoped keys: need a resource/relation-manager page; the PHP suite covers them in `PivotRelationManagersTest` / `TenancyTest`.
* **`configure()`** (all classes): runs `configureUsing()` callbacks at `make()`; no JSON of its own.
