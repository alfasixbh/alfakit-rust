# Form field and schema layout fixtures

Golden JSON produced by the PHP AlfaKit package (`packages/alfakit`, v0.2.13 tree) for every
form field (`src/Forms/Components`) and schema layout component (`src/Schemas/Components`).
The Rust port must serialise the same configurations to the same JSON.

## Regenerating

```bash
php generate.php                                   # alfakit checkout at ../../../../../../alfakit
ALFAKIT_PATH=/path/to/alfakit php generate.php     # or point at it
php generate.php Select Section                    # only some fixtures
```

- `generate.php` boots the package's own Testbench case (`tests/TestCase.php`: same container,
  config, fixture models and migrations as `composer test`, SQLite in memory) in process.
  It writes nothing in the alfakit checkout.
- `cases.php` holds the cases. Each `php` value is a PHP expression evaluated after the import
  prelude at the top of `generate.php` (`PRELUDE`) and is stored in the fixture unchanged.
- Each case runs in a rolled-back transaction with time frozen at `2026-01-15 10:00:00`, so
  record ids start at 1. Two consecutive runs produce byte-identical files.

## Fixture format

```jsonc
{
  "class": "AlfaSix\\Alfakit\\Forms\\Components\\Select",
  "extends": "...Field",
  "type": ["Select"],                    // `type` strings seen in the cases
  "inheritsMethodsFrom": ["_Component", "_Field"],
  "methods": ["options(Arrayable|Closure|array|string|null $options)", ...],  // fluent methods that change the JSON
  "methodDetails": {"options": {"from": "Select (HasOptions)", "affects": ["options"], "when": "..."}},
  "methodsWithoutObservedJsonEffect": [...],  // server-only (validation, saving, queries, hooks)
  "runtimeStateMethods": [...],               // addItem(), moveItem()... used by actions, not configuration
  "normalised": ["uploadPolicy"],
  "keysNotCoveredByCases": [...],             // literal keys in getSchemaProps() that no case emits
  "cases": [{
    "name": "all_options",
    "php": "Select::make('status')->options([...])->searchable()",
    "context": {"operation": "edit", "record": "Post::query()->create([...])", "state": {...}, "siblings": [...]},
    "json": { ... },            // the component's entry in Schema::toSchema() (null = not rendered)
    "payloadState": { ... },    // toPayload()['state'] when a record, state or default is involved
    "validationRules": {...},   // Schema::getValidator()->getRules() (objects as class names / string form)
    "dehydratedState": {...},   // Schema::getState(false): what a save receives
    "decrypted": {"uploadPolicy": {...}}  // plaintext of normalised encrypted values
  }]
}
```

- `_Component.json` and `_Field.json` cover the base-class options (label, key, id, columns,
  columnSpan/Start/Order, grow, extraAttributes, meta, exposeContext, dense, gap, disabled,
  hidden/visible/*On, deferLoading; required, readOnly, autofocus, placeholder, helperText,
  hint*, live, extra*Attributes, content slots, prefix/suffix/hint actions). Class fixtures list
  only their own methods.
- `json` is taken from the root `Schema::toSchema()` (not `$component->toSchema()` alone) so
  generated keys (`section-0`, `tabs-0.tab-0`) and hidden components (dropped: `json` is `null`)
  are as the renderer receives them. Siblings (`context.siblings`) are rendered but not stored.
- `Block`, `Tab` and `Step` only serialise inside their parent: their `json` is the
  `Builder`/`Tabs`/`Wizard` output. `MorphToSelect\Type` is covered by `MorphToSelect.json`,
  `Repeater\TableColumn` and `Repeater\ItemAction` by `Repeater.json` (`table_layout`,
  `custom_item_actions`), `RichEditor\ToolbarButtonGroup` by `RichEditor.json`.
- `methods` is built from three sources, recorded per method in `methodDetails`:
  1. a reflection probe: each public method returning `static` is called with synthetic
     arguments on a bare and a richer baseline and the JSON compared (`affects`);
  2. ablation: every `->method(...)` call in every case is removed in turn and the case
     re-rendered; a JSON difference adds the keys and the case (`seenInCases`);
  3. a curated `CONDITIONAL` table in `generate.php` (from reading `getSchemaProps()`), giving
     the condition (`when`); entries no probe or case confirmed are marked `unverified: true`
     (11 left: FileUpload `disk`/`visibility`/`orientImagesFromExif`, ModalTableSelect
     `getOptionLabelUsing`/`getOptionLabelFromRecordUsing`, Select `create`/`editOptionModalHeading`
     and `getSearchResultsUsing`, Field `hintActions`/`prefixActions`/`suffixAction`).
- Ambient context of every case: no current panel (`alfakit()->setCurrentPanel(null)`), locale
  `en`, timezone UTC, a guest session (upload-policy owner `session:<id>`), `public` disk URL
  `http://localhost/storage`, app key from `tests/TestCase.php`, `Relation::$morphMap` empty.
  Panel-dependent output (`panelLocales()`, panel locale/currency) is not covered.

## Normalised values and encoding

| Key | Why | Normalised to |
|---|---|---|
| `FileUpload.uploadPolicy`, `RichEditor/MarkdownEditor.fileAttachments.uploadPolicy` | `Crypt::encryptString(json)` (random IV) of `{max, types, owner, exp}` (`src/Support/UploadPolicy.php:32-46`) | `"<encrypted>"`; plaintext in `decrypted` with `owner` = `session:<session id>` (or `user:<id>`), `exp` = `<unix time + 43200>` |

Nothing else varied between runs (no tokens in field/layout JSON; action schemas here carry no
context token). `Wizard.goToStep.id` is a fresh ULID per request (`src/Schemas/Components/Wizard.php:298`)
but only exists after a `goToStep` request, so no case shows it.

Encoding notes for the port:
- PHP `json_encode` without `JSON_PRESERVE_ZERO_FRACTION`: `1.0` is written `1` (Slider `step`).
- `null` entries are removed (`Serializable::compact`, `src/Support/Serializable.php:50`); `false`
  is kept where the PHP code writes `?: null` only for true-ish flags (e.g. `wrapOptionLabels: false`,
  `scrollable: false`, `gap: false`, `appendFiles: false`), so absent != false.
- PHP arrays with keys `0..n-1` encode as JSON lists, other keys as objects: `selectedLabels`
  (`{"1": "Ada"}`), `options` (always a list of `{value, label, ...}`; values are strings),
  `extraAttributes`, `meta`, `templateState`, `itemActions` are objects. An empty map is `[]` in
  PHP JSON (e.g. `files: []`, `options: []`).
- `Serializable::compact()` drops nulls at the top level of each component only: nested
  arrays keep them (`blocks[].icon: null`, `items[].label: null`, `fileAttachments.directory: null`,
  `context.basePath: null`).
- Key order is the PHP insertion order: base `Component::toSchema()` keys, then
  `getSchemaProps()`, then (fields) `name`, `statePath`, `required`... (`src/Forms/Components/Field.php:54`).
- Icons are resolved through the alias table: `heroicon-o-globe-alt` -> `globe` (`src/Support/Icons.php`).

## Classes

Paths are relative to `packages/alfakit/src`. Endpoints are under the panel prefix
`/_alfakit` (`Panel.php:2127-2178`); every request carries the encrypted SchemaContext token.

| Fixture | `type` | Endpoints at runtime | Server-side behaviour beyond the JSON |
|---|---|---|---|
| _Component | (any) | `POST schema/deferred` for `deferLoading()` (`Http/Controllers/DeferredSchemaController.php:26`); `POST actions` / `actions/modal` for embedded actions (`Http/Controllers/ActionController.php:74`, `:36`) | `toSchema()` `Schemas/Components/Component.php:99`; visibility/disabled evaluated per request; closures get `$record,$state,$get,$set,$operation,$model` (`Component.php:156`, `:174`); `relationship()` on Group/Section/Fieldset/Tab/Step loads and saves a singular relation (`Schemas/Components/Concerns/EntanglesStateWithSingularRelationship.php:222`, `:313`) |
| _Field | (any field) | `POST schema/refresh` when `live` is set (`Http/Controllers/SchemaController.php:43`); `POST schema/validate` per wizard step (`SchemaController.php:80`) | rules `Forms/Components/Concerns/HasValidationRules.php:618` (`required`/`nullable` + `getTypeValidationRules()` + `rules()`); hydrate/dehydrate `Concerns/HasState.php:485`, `:568`, `:592`; live debounce default `HasState.php:341-362`; hidden fields' state stripped from the payload (`Schemas/Schema.php:1026`) |
| TextInput | TextInput | refresh if live | type rules `Forms/Components/TextInput.php:344`, e.g. `["nullable","email","string"]`, `["nullable","numeric","min:0","max:1000.5"]`, `["nullable","integer"]`, `["nullable","string","regex:/^[0-9]+$/"]` (tel), `["nullable","string","min:6","max:6"]` (length); dehydration cleans the state (`stripCharacters`, trim), `''`→null, casts `integer()` to int and `numeric()` to a number `TextInput.php:435`; `translatable()` makes the state a locale map with per-locale rules `Concerns/CanBeTranslatable.php:146`, `:166`, `:236` |
| Textarea | Textarea | refresh if live | rules `Textarea.php:98`; trim `Textarea.php:123`; translatable as above |
| Checkbox | Checkbox | refresh if live | rule `boolean` (+accepted/declined) `Checkbox.php:48`; state cast to bool, `false` when empty `Checkbox.php:43`, `:63` |
| Toggle | Toggle | refresh if live | as Checkbox: `Toggle.php:97`, `:102`, `:117` |
| CheckboxList | CheckboxList | refresh if live; options are inline (searchable filters client-side) | rules `array` + `in:` options (disabled refused) `CheckboxList.php:347`, `:352`; `[]` when empty `:301`; `relationship()` syncs a BelongsToMany (with `pivotData`) `CheckboxList.php:318`; dehydrate `:342` |
| Radio | Radio | refresh if live | rule `in:` options minus disabled `Radio.php:46`; dehydrate `:37`; `boolean()` casts |
| Select | Select | `GET schema/options` for searchable selects without preload, `getSearchResultsUsing()` and relationship search (`SchemaController.php:147`, `:188`; `Select.php:480`); `POST actions` + `actions/modal` for create/edit option forms | rules `in:` options / exists on the relationship query `Select.php:636`, `:715`; `relationship()` saves BelongsTo / syncs BelongsToMany `Select.php:589`; dehydrate (multiple -> list, casts) `:619`; empty state `:566`; `optionsLimit` caps search results server-side |
| ModalTableSelect | ModalTableSelect | `GET schema/options?table=1` returns the picker table (`SchemaController.php:197`; `ModalTableSelect.php:142`), filters' own option search `SchemaController.php:154`; `POST actions/modal` for the select action | keys validated against the (tenant-scoped) query; labels via `ModalTableSelect.php:277`; props `ModalTableSelect.php:313` |
| Hidden | Hidden | none | state kept server-side like any field (not stripped: it is not `hidden()`) |
| ColorPicker | ColorPicker | refresh if live | rule `hex_color` or an rgb/rgba/hsl regex `ColorPicker.php:45`; dehydrate `:60` |
| CodeEditor | CodeEditor | refresh if live | rules e.g. `["nullable","string","max:5000"]` `CodeEditor.php:96` |
| DatePicker | DatePicker | refresh if live | rules `date`, after/before bounds, disabled dates (closure rule) `DatePicker.php:391`; hydrate normalises strings/Carbon into the picker format and timezone `:345`; dehydrate converts back (`denormalizeDate`, `format()`) `:378`; display formatting `:492`; Carbon set after hydration re-formatted in the payload (`Schemas/Schema.php:1031`) |
| DateTimePicker | DateTimePicker | as DatePicker | as DatePicker (time + seconds) |
| TimePicker | TimePicker | as DatePicker | as DatePicker (time only) |
| FileUpload | FileUpload | `POST uploads` / `DELETE uploads` and chunked `uploads/chunks*` (`Http/Controllers/UploadController.php:28`, `:42`, `:57-156`) with the `uploadPolicy` token; temporary keys `tmp:<ulid>` | on save moves temporary files to `disk/directory` `FileUpload.php:1382`, deletes removed files, stores original names (`storeFileNamesIn`); file rules on upload, count rules on submit `FileUpload.php:1550`, `:1572`; hydrate `:1108`; URLs via disk `url()`/`temporaryUrl()` sanitised `:1530` |
| IconPicker | IconPicker | `GET schema/options` (search, set, page) `SchemaController.php:183`; `IconPicker.php:253` | rule: icon in the allowed sets `IconPicker.php:281`; dehydrate `:293`; `perPage`, `allowedIcons`, `exclude` only shape search results |
| KeyValue | KeyValue | refresh if live; item actions run in the browser unless marked `"server": true` (as Repeater) | rules `array` `KeyValue.php:348`; non-array state dehydrates to `[]` `:325`; `[]` when empty `:320` |
| MoneyInput | MoneyInput | refresh if live | rules `numeric`, `decimal:0,<currency decimals>` `MoneyInput.php:112`; hydrate formats to the currency's decimals (or from minor units) `:78`; dehydrate rounds to a decimal string, or to integer minor units with `minorUnits()` `:97` |
| OneTimeCodeInput | OneTimeCodeInput | refresh if live | rule `digits:<length>` `OneTimeCodeInput.php:53`; dehydrate `:58` |
| Slider | Slider | refresh if live | rules `Slider.php:721`, `:755`, e.g. `["nullable","numeric","min:1","max:9"]` (range 0..10 with `rangePadding([1,1])`); multiple: `array`, `min:1`, a closure rule for the differences, and `required|numeric|min|max` per handle; dehydrate casts `:697`; `pipList` computed server-side (`pipsFilter`) `:767` |
| TagsInput | TagsInput | refresh if live | rules `array` + nested rules `TagsInput.php:143`, `:148`; `separator()` splits a stored string on hydrate and joins on dehydrate; tags trimmed, blanks dropped `:108`, `:135` |
| ToggleButtons | ToggleButtons | refresh if live | rules `in:` / array distinct `ToggleButtons.php:180`, `:195`; dehydrate `:157` |
| Repeater | Repeater | none by default: built-in item actions (add, delete, clone, move, reorder, collapse) run in the browser unless customised with a modal/handler/hooks, which the schema marks `"server": true` (`Forms/Components/Repeater/ItemAction.php:55-79`), then `POST actions` with `arguments.item`; `extraItemActions()` always `POST actions`; `POST schema/deferred` for `deferLoading()` | per-item hydrate/dehydrate `Repeater.php:924`, `:1012`; nested rules/attributes/messages by item path `:1389`, `:1439`, `:1452`; min/max items `:1296`; HasMany/BelongsToMany save with `orderColumn` `:1132`; `toSchema()` drops `schema`, items carry their own `:1479`, `:1516` |
| Builder | Builder | as Repeater | block-typed items `{type, data}`; rules include `type in:` blocks `Builder.php:539`, `:581`; hydrate `:469`; previews rendered server-side (`Builder/Block.php:201`) |
| Block | (inside Builder) | as Builder | label/summary closures get `$state`/`$index` (`Builder/Block.php`); `maxItems` enforced by the Builder rules |
| RichEditor | RichEditor | `POST uploads` for attachments (policy token); custom blocks (`customBlock:{id}`) and plugin editor actions are field actions: `POST actions` / `actions/modal`; mention search and block previews use `GET schema/options` with `mention`/`search` (`Forms/Components/RichEditor/Concerns/HasRichContentExtensions.php:28-30`, `:362`; `Http/Controllers/Concerns/ServesRichEditorOptions.php:36`) | hydrate signs private attachment URLs and refreshes mention labels `RichEditor.php:568`; dehydrate unsigns URLs, drops tampered attachments and disallowed links `:771`; rules `:495`; rich-content attribute save `:699` |
| MarkdownEditor | MarkdownEditor | as RichEditor | `html` preview rendered server-side from the markdown state `MarkdownEditor.php:25`; dehydrate `:45` |
| MorphToSelect | Fieldset / Group | `POST schema/refresh` (type select is live; key select appears after a type is chosen); `GET schema/options` for a searchable key select | fills `{name}_type` and `{name}_id` from the record and clears the key on type change `MorphToSelect.php:240`, `:291`, `:395`, `:430`; serialised as its child schema `:516` |
| Section | Section | `POST schema/deferred` (`deferLoading()`), `POST actions` (header/footer actions) | `relationship()`/`statePath()` as _Component; `persistCollapsed` key derived from the heading `Section.php:347` |
| Fieldset | Fieldset | as Section | as Group (`Fieldset.php:44`) |
| Grid | Grid | deferred | none |
| Group | Group | deferred | relationship / statePath (see _Component) |
| Flex | Flex | none | none (`Flex.php:158`) |
| Split | Flex | none | alias of Flex (`Split.php`) |
| FusedGroup | FusedGroup | none | children's errors listed below the group (renderer) |
| Tabs | Tabs | `POST schema/deferred` for `deferLoading()` tabs (`DeferredSchemaController.php:39`) | `activeTab`/query-string key `Tabs.php:149` |
| Tab | (inside Tabs) | `POST schema/deferred` for a deferred tab's content, and with `only=badge` for a `deferBadge()` badge (`Http/Controllers/DeferredSchemaController.php:38-42`) | badge closures evaluated per request; `modifyQueryUsing` is for list-page tabs, not schemas (`Tabs/Tab.php:157`) |
| Wizard | Wizard | `POST schema/validate` per step (`SchemaController.php:80`), `POST actions` for the submit action | step validation hooks; `goToStep` (`Wizard.php:298`) |
| Step | (inside Wizard) | as Wizard | `beforeValidation`/`afterValidation` hooks run on `schema/validate` (`Wizard/Step.php`) |
| Callout | Callout | `POST actions` for actions/controls | none (`Callout.php:251`) |
| EmptyState | EmptyState | `POST actions` | none (`EmptyState.php:121`) |
| Text | Text | none | none (`Text.php:144`) |
| Html | Html | none | strings are sanitised server-side, Htmlable trusted unless `sanitize()` (`Html.php:48`, `Support/Html.php`) |
| Icon | Icon | none | icon alias resolution (`Icon.php:58`) |
| Image | Image | none | CSS length normalisation (`Image.php:112`) |
| Placeholder | Placeholder | none | content closure evaluated per request (`Placeholder.php:53`) |
| UnorderedList | UnorderedList | none | `columns` forced to null (`UnorderedList.php:69`) |
| Actions | Actions | `POST actions`, `actions/modal` | hidden actions dropped, container `disabled()` disables each (`Actions.php:208`) |
| View | View | none | `component` is the frontend registry key (`View.php:49`) |
| EmbeddedSchema | EmbeddedSchema | none | marker: the page splits its content around it (top level only) |
| EmbeddedTable | EmbeddedTable | none | marker for a list page's table |
| EmbeddedRelationManagers | EmbeddedRelationManagers | none | marker for relation managers on edit/view pages |

## Gaps

- `keysNotCoveredByCases` lists keys a class can emit that no case shows: DatePicker time keys
  (see DateTimePicker), Builder `preview` (see Block `preview_html`), MarkdownEditor
  toolbar groups/floating toolbars (see RichEditor), `Split`/`UnorderedList` `columns` (always
  null), `FileUpload.orientImagesFromExif` (only when the server lacks GD/exif),
  `Wizard.goToStep` (only after a goToStep request), TimePicker `hoursStep`/`defaultFocusedDate`.
- `methodsWithoutObservedJsonEffect` may still hold a method whose effect needs a setup no case
  builds; most entries are validation, saving, query or hook configuration.
- FileUpload `positions` normalises `left`/`right` to `start`/`end` (`positions` case).
- Helper classes without their own fixture, covered through a parent: `MorphToSelect\Type`
  (MorphToSelect), `Repeater\TableColumn` and `Repeater\ItemAction` (Repeater, Builder,
  KeyValue), `RichEditor\ToolbarButtonGroup`, `MentionProvider`, custom blocks and plugins
  (RichEditor `toolbar_button_groups`, `custom_blocks_mentions_plugins`, using the package's
  test fixtures `HeroBlock` and `HighlightPlugin`).

## Cases that encode behaviour fixed in 0.1.1 (PHP 0.2.15)

`FIXED_SINCE_0_1_1` in `tests/forms_fixtures.rs` replaces these expected values until the
fixtures are regenerated from PHP 0.2.15 or later:

- `TimePicker/bounds_and_steps`: `minDate` / `maxDate` `09:00` / `17:30` are sent in the field's
  format, `09:00:00` / `17:30:00` (PHP's `formatBoundForDisplay()` now reformats string bounds,
  for day-first dates). The `after_or_equal:` / `before_or_equal:` names in `validationRules`
  became closures in PHP; the crate keeps the names.
