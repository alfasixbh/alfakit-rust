# Infolist entry fixtures

Golden JSON of `Entry::toSchema()` for every infolist entry, produced by the PHP package
(alfakit `13fa800c`, PHP 8.4.27, ICU 77.1, Carbon 3.15.2, Laravel 13.45). The Rust port must
emit the same JSON values (same keys, same key order, `[]` vs `{}`, ints vs floats as
shown). Files are pretty-printed with unescaped slashes and non-ASCII escaped; the wire uses
`json_encode` defaults (`\/`), so compare parsed values, not bytes.

```bash
ALFAKIT_PATH=/path/to/alfakit php generate.php             # all files, one PHP process each
ALFAKIT_PATH=/path/to/alfakit php generate.php text-entry  # one file
```

`generate.php` uses `../_php/iws_bootstrap.php` (Testbench app, SQLite in memory, seeded
records, `Carbon::setTestNow('2026-12-08 12:00:00 UTC')`, `APP_KEY` fixed, app timezone UTC,
panel `admin` with timezone `Asia/Dubai` and currency `USD`, env `production`). Two runs from
scratch produce identical files. `versions.alfakit_dirty_src` lists uncommitted source changes
present at generation (`Pages/Concerns/ComposesPageContent.php`, a `?? []` removal that does
not affect these outputs).

## File format

| key | meaning |
|---|---|
| `class` | PHP class under test |
| `methods` | PHP signatures declared on the class, its traits and parents (entry.json: everything incl. `Component`; subclasses: up to, excluding, `Entry`), each with `// file:line` under `src/` |
| `seed` | the records the cases read (`Fx\Order#1` full, `#2` empty; casts listed) |
| `cases[].php` | the exact expression evaluated (namespace `Fx`; `Status`/`Priority`/`Size` are test enums, see bootstrap) |
| `cases[].context` | clock, timezones, currency, locale, record, operation, setup snippet |
| `cases[].json` | `Schema::make()->components([...])->operation('view')->record($r)->toSchema()[0]` (or the whole list with `output` = all; `{exception, message}` when `throws`) |
| `normalised` | JSON paths rewritten after generation (`<alfakit>` path in an exception message) |

| file | cases | methods |
|---|---|---|
| entry.json (shared Entry/Component keys, via TextEntry) | 58 | 126 |
| text-entry.json | 175 | 73 |
| icon-entry.json | 19 | 15 |
| image-entry.json | 25 | 26 |
| color-entry.json | 13 | 9 |
| key-value-entry.json | 8 | 2 |
| repeatable-entry.json | 15 | 6 |
| code-entry.json | 14 | 8 |
| view-entry.json | 7 | 5 |

## Server behaviour beyond the JSON (paths under `packages/alfakit/src/`)

| behaviour | where |
|---|---|
| Key order: Component keys (`type,key,id,label,disabled,columns,columnSpan,columnStart,columnOrder,grow,extraAttributes,meta,context`) then `getSchemaProps()`, then Entry keys (`name,state,url,openUrlInNewTab,tooltip,helperText,hint,hintIcon,hintColor,inlineLabel,placeholder,extraEntryWrapperAttributes,alignment,slots,…actions`); nulls dropped by `Serializable::compact` (`[]`/`false` kept) | Schemas/Components/Component.php:99, Infolists/Components/Entry.php:294, Support/Serializable.php:50 |
| Key = own state path, else `{parentKey}.{kebab-type}-{index}` | Schemas/Components/Concerns/HasKey.php:28 |
| Default label from name: relationship segments, trailing `name/title/label` dropped, `_id/Id/_uuid/_ulid` stripped, acronyms upper-cased | Support/Labels.php:59 |
| `columnSpan(int)` serialises as `{lg: n}`; `'full'` as `{default: 'full'}` | Schemas/Components/Concerns/HasColumnSpan.php:115 |
| State: `getStateUsing`/`state()` closure, else `RecordState::get($record, name)` (dot paths through relations; lists flattened, nulls removed), else container raw state; `default()` applies when null, `''` or `[]` | Infolists/Components/Entry.php:195, Support/RecordState.php:16 |
| `$hidden` model attributes are still read by entries (`secret`) | Infolists/Components/Entry.php:195 |
| URL sanitised (only http, https, mailto, tel, relative, `//`; entities and invisible chars decoded first) | Infolists/Components/Entry.php:104, Support/Url.php:26 |
| `helperText`/`hint` strings HTML-escaped, `Htmlable` passed raw | Infolists/Components/Entry.php:307 |
| `alignment`: `left`→`start`, `right`→`end` | Infolists/Components/Entry.php:280 |
| `extraEntryWrapperAttributes(merge: true)` uses `array_merge` (later `class` replaces, not joined) | Infolists/Components/Entry.php:177 |
| TextEntry formatting pipeline (one item): enum case → `formatStateUsing` → enum label → null/`''` → Htmlable+html returns raw → `boolean` → date/since → money/numeric → `(string)` → `limit` → `words` → markdown → prefix/suffix (escaped when markdown) → sanitise when html | Support/Concerns/CanFormatState.php:315 |
| Carbon state with no `date()` becomes `(string)` = `Y-m-d H:i:s` in UTC (no panel tz); inside ViewEntry/props it is the JSON form `2026-03-02T22:30:00.000000Z` | Support/Concerns/CanFormatState.php:315, Support/Serializable.php |
| Dates shown in `timezone()` else the panel timezone; `date()`=`M j, Y`, `dateTime()`=`M j, Y H:i`, `time()`=`H:i` via `translatedFormat`; iso via `isoFormat` (`L`, `LLL`, `LT`); unparsable string returned unchanged; unix int not parsed | Support/Concerns/CanFormatState.php:444, Support/Concerns/HasDateTooltipsAndIsoFormats.php:193 |
| Date tooltips fill `tooltip` only when `tooltip()` is unset | Infolists/Components/TextEntry.php:164, Support/Concerns/HasDateTooltipsAndIsoFormats.php:101 |
| Money: currency = closure/arg else panel's, upper-cased, must be 3 letters (else InvalidArgumentException); `inMinorUnits` divides by 10^decimals(currency); `divideBy`; `decimalPlaces` overrides precision; an int 4th positional arg is `decimalPlaces`; ICU currency formatter, negative zero shown unsigned | Support/Concerns/CanFormatState.php:351, Support/Currency.php:171, Support/NumberFormat.php:41 |
| Numeric: fixed separators → `number_format` (+ trailing-zero trim with `maxDecimalPlaces`); else ICU decimal (default max 3 fraction digits); a locale code as 2nd positional arg is the locale | Support/Concerns/CanFormatState.php:373, Support/Concerns/CanFormatState.php:416, Support/NumberFormat.php:29 |
| Lists: Collection→array, `separator` splits strings, null/`''` items dropped, keys dropped, each item formatted, `limitList` adds translated "and N more"; `expandableLimitedList` sends all items + `listLimit` | Support/Concerns/CanFormatState.php:487, Support/Concerns/HasDateTooltipsAndIsoFormats.php:165 |
| Per-related-record closures (`tags.name`): one value when all agree, else `itemColors`/`itemIcons`/`itemUrls` lists | Support/Concerns/EvaluatesPerRelatedRecord.php:51, Infolists/Components/TextEntry.php:107 |
| Enum state: label from `HasLabel` else headlined case name; colour/icon from enum when not set; lists → `itemColors`/`itemIcons` when they differ | Support/EnumState.php:66, Support/Concerns/HasEnumState.php:62 |
| Aggregates (`counts`, `sum`, …) are loaded onto the record on first read (`loadCount`/`loadAggregate`) | Infolists/Components/TextEntry.php:69 |
| IconEntry boolean defaults `circle-check`/`success`, `circle-x`/`danger`; a string state names the icon | Infolists/Components/IconEntry.php:83 |
| Temporary URLs expire at `now()->addMinutes(default)->endOfHour()` (here 12:59:59 UTC) | Support/TemporaryUrls.php:45 |
| ImageEntry (disks in the file's `disks` key): absolute URLs kept; paths → disk `url()` or `temporaryUrl()` when visibility private (errors → dropped); `checkFileExistence` drops missing; default image only when nothing left; alt closure per image → `alts` unless all equal | Infolists/Components/ImageEntry.php:178, Infolists/Components/ImageEntry.php:224, Infolists/Components/ImageEntry.php:243 |
| ColorEntry keeps only safe CSS colours (hex 3/4/6/8, functional notations with numeric args, 3–20 letter names) | Infolists/Components/ColorEntry.php:24, Support/Colors/CssColor.php:26 |
| KeyValueEntry: non-array state → `[]` (JSON array, also for maps when empty); labels default to `forms.key_value.*` translations | Infolists/Components/KeyValueEntry.php:29 |
| RepeatableEntry: `schema`/`state` removed; each item is a fresh `Schema` (model → record, array → raw state, scalar → `{value}`); child template is first serialised once against the parent record (typed closures for the item model throw `TypeError`, see `typed_item_closure_throws_template_pass`) | Infolists/Components/RepeatableEntry.php:73 |
| CodeEntry: arrays/Arrayable/JsonSerializable printed with `JSON_PRETTY_PRINT|UNESCAPED_SLASHES|UNESCAPED_UNICODE` (override `jsonFlags`), grammar defaults to `json` for structured state, lower-cased | Infolists/Components/CodeEntry.php:105, Infolists/Components/CodeEntry.php:145 |
| ViewEntry: state passed through `Serializable::value` (models via `toArray()` incl. `pivot`) | Infolists/Components/ViewEntry.php:70 |
| Content slots: strings → `Text`, Htmlable → `Html`, actions prepared with the record (`record` key) | Schemas/Components/Concerns/HasContentSlots.php:184 |

## Not generated

- Tenancy-scoped aggregates and `Icons::registerSet` sets: covered by other fixture areas (panel/tenancy).
- `ImageEntry` on S3-style disks (only local public/private disks here).
- Entry field actions beyond one hint/slot action: action schemas belong to the actions fixtures.

## Cases that encode behaviour fixed in 0.1.1 (PHP 0.2.15)

`FIXED_SINCE_0_1_1` in `tests/infolists_entries.rs` replaces these expected values until the
fixtures are regenerated from PHP 0.2.15 or later:

- `entry/extra_entry_wrapper_attributes`: with `merge: true` the classes are joined, `a b`
  (PHP's `Attributes::merge()`); the fixture has `b`.
