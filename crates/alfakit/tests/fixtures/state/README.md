# Form state fixtures

How PHP AlfaKit fills a schema, what the browser receives, how browser state is merged
back, what is dehydrated for saving (with PHP types), and what reaches the database; plus the
formatting helpers behind `CanFormatState`. alfakit `13fa800c`, PHP 8.4.27, ICU 77.1,
Carbon 3.15.2, Laravel 13.45.

```bash
ALFAKIT_PATH=/path/to/alfakit php generate.php             # all files, one PHP process each
ALFAKIT_PATH=/path/to/alfakit php generate.php fields      # one file
```

Harness: `../_php/iws_bootstrap.php` (fixed clock `2026-12-08 12:00:00 UTC`, app timezone UTC,
panel timezone `Asia/Dubai`, currency `USD`; seed in each file's `seed`). Every case runs in a
DB transaction rolled back afterwards. Two runs from scratch produce identical files;
`versions.alfakit_dirty_src` records uncommitted package changes present at generation
(one output-neutral line in `Pages/Concerns/ComposesPageContent.php`). Files hold the wire
values (no `PRESERVE_ZERO_FRACTION`: a float `1000.0` prints `1000`), so read PHP types from
`dehydrated_types`, not from the number syntax.

| file | cases | content |
|---|---|---|
| schema-fill.json | 27 | fill modes (defaults, `fill([...])`, record), casts through `attributesToArray()`, `$hidden`, formatStateUsing/afterStateHydrated, dehydration flags, client state merge (hidden, read-only, disabled, unknown keys, live-revealed), validation, save flows |
| fields.json | 40 | per-field hydrate/dehydrate: TextInput, Textarea, Toggle, Checkbox, Radio, Select (incl. relationships), CheckboxList, ToggleButtons, Date/DateTime/TimePicker, MoneyInput, TagsInput, KeyValue, ColorPicker, Slider, Markdown/RichEditor, Repeater (JSON and HasMany), Section/Group `relationship()` (HasOne) |
| formatting.json | 93 | NumberFormat (`format`, `currency`, `fileSize`) × 7 locales, Currency (`format` × USD/EUR/JPY/BHD/INR, `decimals`, `normalize`, `toMinorUnits`, `fromMinorUnits`, `symbol`, `name`, `options`, `codes`), Html (`from`, `toText`, `sanitize`, `markdown`), Url, CssColor, Labels, RecordState, EnumState, Carbon formats used by entries |

Case `json` (state files): `payload_state` = `toPayload()['state']` after `fill()`;
`state_after_client` = raw state after `applyClientState($client)`; `dehydrated` =
`validate()` (or `getState()` when `context.flow` says so) and `dehydrated_types`
(`get_debug_type` per leaf: int/float/string/bool/null, `array(empty)`); `validation_errors`;
`db` = rows after `$record->fill($dehydrated)->save(); $schema->saveRelationships()` (orders
limited to dehydrated columns, timestamps removed). `methods` is one list of PHP signatures
prefixed `Schema::`, `HasState::`, `Field::` (incl. all field traits), `MoneyInput::`,
`DatePicker::` (state files) or the helper class (formatting.json, see `classes`), each with
`// file:line` under `src/`.
JSON escapes non-ASCII: ICU output contains U+00A0, U+202F, U+200E/U+200F.

## Server behaviour beyond the JSON (paths under `packages/alfakit/src/`)

| behaviour | where |
|---|---|
| `fill()` with a record reads `Arr::only($record->attributesToArray(), top-level field keys)`: casts serialised (dates ISO `…T…000000Z`, decimal strings, enums by value, JSON arrays), `$hidden` attributes become null | Schemas/Schema.php:487 |
| Then each field `hydrateState`: defaults when creating or when the key is absent; `formatStateUsing` only on present keys; relationships load; `afterStateHydrated` | Forms/Components/Concerns/HasState.php:485 |
| Empty defaults: Checkbox/Toggle `false`; multiple Select, CheckboxList, TagsInput, KeyValue, multiple ToggleButtons `[]`; multiple Slider `[min, max]` | Forms/Components/Checkbox.php:43, Forms/Components/Select.php:566, Forms/Components/Slider.php:692 |
| Payload: hidden fields' values removed; Carbon in DatePicker state formatted with the picker's format; changed read-only values travel encrypted under `__alfakitReadOnly` | Schemas/Schema.php:1020, Schemas/Schema.php:44 |
| Client merge: hidden and read-only fields keep the server value; fields revealed by a live toggle get the server value; unknown keys stay in raw state but are never dehydrated | Schemas/Schema.php:542 |
| Dehydrated when: `saved()` and (`dehydrated()` explicit, or not disabled) and (not hidden, or `dehydratedWhenHidden()`); order: `beforeStateDehydrated` hooks, `dehydrateStateUsing`, type mutation, `mutateDehydratedStateUsing`; relationship components' paths removed | Forms/Components/Concerns/HasState.php:547, Forms/Components/Concerns/HasState.php:568, Schemas/Schema.php:808 |
| TextInput: strip characters, trim only with `trim()`, `''` → null, `integer()` → int, `numeric()` → `$state + 0` (int or float), non-numeric left as is | Forms/Components/TextInput.php:435 |
| DatePicker: format default `Y-m-d`, `Y-m-d H:i[:s]`, `H:i[:s]`; only date+time values are shifted (storage tz = app tz ↔ picker/panel tz); dehydrate without shift re-parses with `Carbon::parse` (a `d/m/Y` value is read month-first: `01/03/2026` → `03/01/2026`; the `date` cast then re-parses it back, see `date_picker_day_first_format_round_trip`); unparsable left for validation | Forms/Components/DatePicker.php:274, Forms/Components/DatePicker.php:297, Forms/Components/DatePicker.php:317 |
| MoneyInput: hydrate `fromMinorUnits` (string) or `number_format(decimals(currency), '.', '')`; dehydrate `toMinorUnits` (int, half-up) or rounded decimal string; non-numeric kept | Forms/Components/MoneyInput.php:78, Forms/Components/MoneyInput.php:97, Support/Currency.php:184, Support/Currency.php:194 |
| Select: multiple → list; `''`/null → null; `boolean()` → bool; BelongsTo loads the FK, BelongsToMany loads keys as strings and `sync()`s on save | Forms/Components/Select.php:571, Forms/Components/Select.php:589, Forms/Components/Select.php:619 |
| CheckboxList → `array_values`; relationship like Select | Forms/Components/CheckboxList.php:306, Forms/Components/CheckboxList.php:342 |
| TagsInput: separator string ↔ list; dehydrate drops non-scalars and blanks (trims only with `trim()`) | Forms/Components/TagsInput.php:108, Forms/Components/TagsInput.php:135 |
| KeyValue: rows `[{key, value}]` → map (last duplicate wins, blank/non-scalar keys dropped); map → blank keys dropped; non-array → `[]` | Forms/Components/KeyValue.php:325 |
| Slider: numbers cast, multiple sorted; ColorPicker/MarkdownEditor/Textarea `''` → null; RichEditor state stored as sent | Forms/Components/Slider.php:697, Forms/Components/ColorPicker.php:60 |
| Repeater relationship: payload items are the related rows' `attributesToArray()` (all columns); save updates items whose key matches an existing record, creates the rest, deletes missing, `orderColumn` = item index | Forms/Components/Repeater.php:976, Forms/Components/Repeater.php:1132 |
| `Section`/`Group` `->relationship('note')`: state under the relation name, saved to the related record (created when missing), removed from parent data | Schemas/Components/Concerns/EntanglesStateWithSingularRelationship.php:222 |
| Edit flow: `$record->fill($data)->save()` then `saveRelationships()` | Resources/Pages/EditRecord.php:380 |
| NumberFormat: ICU `NumberFormatter` per locale/style/precision (cache ≤ 256), `maxPrecision` sets MAX_FRACTION_DIGITS, precision sets FRACTION_DIGITS; negative values that round to zero print unsigned; fileSize via MessageFormatter unit skeletons | Support/NumberFormat.php:29, Support/NumberFormat.php:41, Support/NumberFormat.php:62, Support/NumberFormat.php:128 |
| Currency decimals from ICU (`en@currency=XXX`), unknown → 2; codes from ICU supplemental data | Support/Currency.php:54, Support/Currency.php:108 |
| Html: `from` escapes (`e()`), Htmlable raw; `markdown` = CommonMark with HTML escaped and unsafe links dropped, then sanitised; `sanitize` skips strings without `<`/`&` | Support/Html.php:35, Support/Html.php:65, Support/Html.php:85 |

## Not generated

- FileUpload, Builder, IconPicker, CodeEditor, MorphToSelect, OneTimeCodeInput and translatable (`CanBeTranslatable`) state: FileUpload needs real uploads and temporary-file storage; the others are covered by the forms fixtures area. Their dehydration rules are in the PHP files listed by `grep -n mutateDehydratedState Forms/Components/*.php`.
- Repeater BelongsToMany pivot items and `mutateRelationshipData*` hooks.
- Read-only state token round trip (`__alfakitReadOnly` is encrypted with a random IV).
