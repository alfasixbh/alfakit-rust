# Widget and dashboard fixtures

Golden JSON of widgets (`Widget`, `Stat`, `StatsOverviewWidget`, `ChartWidget`, `TableWidget`,
custom view widgets) and of dashboards over HTTP (lazy loading, polling, customisation,
filters), produced by the PHP package (alfakit `13fa800c`, PHP 8.4.27, ICU 77.1, Laravel 13.45).

```bash
ALFAKIT_PATH=/path/to/alfakit php generate.php            # all files, one PHP process each
ALFAKIT_PATH=/path/to/alfakit php generate.php dashboard  # one file
```

Harness: `../_php/iws_bootstrap.php` (Testbench, SQLite in memory, seeded orders, fixed clock
`2026-12-08 12:00:00 UTC`, fixed `APP_KEY`, panel `admin` at `/admin`, timezone `Asia/Dubai`,
currency `USD`, `Dashboard` registered, env `production`). Widget classes are declared from
PHP source in `generate.php` in namespace `Fx\Widgets`, so ids read `fx-widgets-…`
(`Widget::idFromClass` kebab-cases the FQCN with `\` → space). Each case's `php` holds the
class source(s) and the expression or the panel config + request list.

| file | tier | cases | methods |
|---|---|---|---|
| widget.json | unit (`toSchema`/`toLazySchema`, request bound) | 25 | 58 |
| stat.json | unit | 28 | 39 |
| stats-overview-widget.json | unit | 7 | 12 |
| chart-widget.json (8 chart types, filters, empty state, filters form) | unit | 30 | 49 |
| table-widget.json | unit | 3 | 7 |
| dashboard.json (methods prefixed `Dashboard::`, `HasWidgets::`, `HasFiltersForm::`, `HasFiltersAction::`, `DashboardFilters::`, `FilterAction::`, `DashboardLayout::`, `InteractsWithPageFilters::`, `InteractsWithPageTable::`, `HasFiltersSchema::`) | HTTP through the kernel, user 1 signed in | 20 | 100 |

`methods` here include protected hooks and properties (`getStats`, `getData`, `$sort`,
`$isLazy`, `$columnSpanOptions`, `$component`…): they are the widget API.
HTTP cases keep only widget-related parts of the Inertia response: `status`, `location`,
`component`, `deferredProps`, `page.title`, `page.headerActions`, `page.content`,
`alfakitLazy`, `alfakitPoll`, and `page.keys`. Responses are decoded keeping empty objects
as `{}` (none occur in the kept parts; empty PHP arrays arrive as `[]`). `normalised`:
`customize.token` (encrypted, random IV) → `<encrypted>`. Method signatures end with
`// file:line` under `src/`. Values match the wire after parsing; files use unescaped slashes
(the wire escapes `/`). `versions.alfakit_dirty_src`: an uncommitted, output-neutral change to
`Pages/Concerns/ComposesPageContent.php` (`?? []` removed) was present at generation.

## Server behaviour beyond the JSON (paths under `packages/alfakit/src/`)

| behaviour | where |
|---|---|
| Widget keys: `type,key,id,component,props,columnSpan,live` then `getSchemaProps()`; nulls dropped; `props` is `[]` (JSON array) for an empty `getViewData()` | Widgets/Widget.php:312 |
| `type` = `View` when `$component` set, else class basename (Stats → `StatsOverviewWidget`, Chart → `Chart`, Table → `TableWidget`) | Widgets/Widget.php:294 |
| `columnSpan` always an object: int/string → `{default: v}` | Widgets/Widget.php:215 |
| Id with `make([...])` properties: `{id}--` + first 8 hex of `md5(json_encode(fingerprint(props)))`; PHP `json_encode` default flags (escaped `/` and `\uXXXX`), models → `[class, key]`, enums → `[class, name]`, closures → `"closure"`, objects → class; property order matters | Widgets/Widget.php:147, Widgets/Widget.php:161 |
| `make()` only accepts public, non-static, writable declared properties (else InvalidArgumentException) | Widgets/Widget.php:85 |
| Lazy placeholder: `type,key,id,component,columnSpan,lazy:true`; sent only on full page loads (`rendersLazyPlaceholders` = no `X-Inertia-Partial-Component`); the page then has `deferredProps.alfakitLazy`, loaded as `alfakitLazy: {"widget:<id>": schema}` | Widgets/Widget.php:332, Pages/Page.php:867, Pages/Page.php:918 |
| Polls: partial reload of `alfakitPoll` with `X-Alfakit-Poll: widget:<id>,…` (max 50 targets, unknown ones omitted) | Pages/Page.php:928 |
| Widgets block: `{type: Widgets, key: widgets|headerWidgets|footerWidgets, columns, widgets}`; int columns → `{default: 1, lg: n}`; sorted by `$sort` (default −1); `canView()` false dropped; page `getWidgetData()` fills declared public props unless given to `make()` | Pages/Concerns/HasWidgets.php:127, Pages/Concerns/HasWidgets.php:61 |
| `live()`: `{channels, debounce, fallbackPollingInterval}`; `live()` method default debounce 1000, property default 500; negative → 0; channels only on `realtime()` panels with a user: `alfakit.{panel}.{tenant segment}.{model segment}` (`alfakit.admin._.Fx-Order` without tenancy, observed) | Realtime/Concerns/HasLiveUpdates.php:87, Realtime/RealtimeChannels.php:160 |
| Stat: `label`, `value` always present (scalar or stringified); `placeholder` only when value null/`''`; `descriptionIconPosition` only `after`; `chart` re-indexed to a list; `chartColor` falls back to `color`; URL sanitised | Widgets/StatsOverviewWidget/Stat.php:168 |
| StatsOverviewWidget default span `full`; int `columns` → `{default: 1, md: n}` | Widgets/StatsOverviewWidget.php:78 |
| Chart select filter: `?widgetFilters[<id>]=v` (or the `tableQuery` input on internal endpoints); unknown value → first key | Widgets/ChartWidget.php:139, Widgets/ChartWidget.php:327 |
| Chart filters form: filled with defaults, `?chartFilters[<id>][field]` merged (unknown keys ignored), validated, invalid → defaults; `$this->filters` = dehydrated state | Widgets/ChartWidget.php:284 |
| Trigger actions sent only for overridden `filtersApplyAction`/`filtersResetAction` (hidden → `{hidden: true}`) | Widgets/ChartWidget.php:378 |
| Empty chart (`getData() === []` or `isEmpty()`): `data: []`, `empty: true`, `assistiveContent` omitted, `emptyState` with visible actions only (omitted entirely when nothing is set) | Widgets/ChartWidget.php:424, Widgets/ChartWidget.php:459 |
| `assistiveContent`: string escaped, Htmlable raw | Widgets/ChartWidget.php:435 |
| TableWidget: `component: "widget:<id>"`, table query-string identifier = widget id, widget `live` moved onto the table | Widgets/TableWidget.php:30, Widgets/TableWidget.php:54 |
| Customizable dashboard: block adds `customize{endpoint, token, customized, layout, defaultLayout, library}`; layout entries `{id, span, hidden}`; spans limited to allowed options (`$columnSpanOptions`, default 1..max) plus the widget's default; `'full'` = max columns; span → `columnSpan` `'full'` where the grid has ≤ span columns | Pages/Dashboard/Concerns/IsCustomizable.php:131, Pages/Dashboard/Concerns/IsCustomizable.php:250, Pages/Dashboard/Concerns/IsCustomizable.php:307, Pages/Dashboard/Concerns/IsCustomizable.php:356 |
| Layout endpoint `POST {panel}/_alfakit/dashboard/layout {token, layout|reset}`: list ≤ 200, ids from the library, span int or `'full'` (422 otherwise); stored per panel/dashboard slug/user morph/user id/tenant key in `alfakit_dashboard_layouts` | Http/Controllers/DashboardLayoutController.php:26 |
| Dashboard filters (form or `FilterAction`): kept in session key `alfakit-dashboard-filters.{panel}[.tenant-{key}].md5(DashboardClass)`; with `$persistsFiltersInSession = false` in `?filters[...]` (non-string keys dropped), apply/reset redirect to the page URL (Referer on internal endpoints) | Pages/Dashboard/Concerns/HasFiltersForm.php:67, Pages/Dashboard/DashboardFilters.php:30, Pages/Dashboard/DashboardFilters.php:90 |
| Filters form block: `Form` block first, actions `applyFilters` (hidden when every field is live and session-kept) and `resetFilters` (only when filters are applied); `liveFilters: true` when a field is live | Pages/Dashboard/Concerns/HasFiltersForm.php:179, Pages/Dashboard/Concerns/HasFiltersForm.php:205 |
| `FilterAction` badge = count of non-empty applied filters | Pages/Dashboard/Actions/FilterAction.php:42 |
| `InteractsWithPageTable` uses the page table query with tab/filters/search from the URL, sort removed | Widgets/Concerns/InteractsWithPageTable.php:94 |

## Not generated

- `live()` channel names under tenancy and for `ApiRecord` models (no tenant panel / API resource here).
- Mounting `FilterAction`'s slide-over (modal schema, fill) and other action endpoint traffic: belongs to the actions/endpoints fixtures; only the header-action schema is here.
- Starter-kit host dashboards (`<AlfakitWidgets />`, `/_alfakit/standalone/components`): only the `tableQuery` input path of `pageQuery()` is covered (chart-widget `select_filter_from_table_query_input`).
- Full `Table` schemas inside TableWidget are reproduced as-is but are specified by the tables fixtures.
