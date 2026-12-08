<?php

/*
 * Golden fixtures for form state: how a schema is filled (defaults, an array, a record with
 * casts and relationships), what the browser receives (`toPayload().state`), how browser
 * state is merged back (`applyClientState`), what is dehydrated for saving (`getState()` /
 * `validate()`, with PHP types), and what lands in the database after
 * `$record->fill($data)->save(); $schema->saveRelationships()` (the EditRecord flow).
 * Plus the formatting helpers behind `CanFormatState` (NumberFormat, Currency, Html, Url…).
 *
 *   php generate.php [fixture]
 */

declare(strict_types=1);

require __DIR__.'/../_php/iws_bootstrap.php';

use AlfaSix\Alfakit\Schemas\Schema;
use Illuminate\Support\Facades\DB;
use Illuminate\Validation\ValidationException;

/**
 * @param  array{mode?: string, record?: string, fill?: array<string, mixed>, client?: array<string, mixed>, save?: bool, tables?: list<string>, locale?: string, operation?: string, model?: string}  $ctx
 */
function state_case(string $name, string $php, array $ctx = []): array
{
    fx_use_panel();
    $previousLocale = app()->getLocale();

    if (isset($ctx['locale'])) {
        app()->setLocale($ctx['locale']);
    }

    DB::beginTransaction();

    $recordName = $ctx['record'] ?? null;
    $record = match ($recordName) {
        'order' => Fx\Order::query()->find(1),
        'empty' => Fx\Order::query()->find(2),
        'ada' => Fx\User::query()->find(1),
        default => null,
    };

    $components = fx_eval($php, ['record' => $record]);
    $schema = Schema::make()->components($components)->operation($ctx['operation'] ?? ($record !== null ? 'edit' : 'create'));

    if ($record !== null) {
        $schema->record($record);
    } elseif (isset($ctx['model'])) {
        $schema->model($ctx['model']);
    }

    $schema->fill(array_key_exists('fill', $ctx) ? $ctx['fill'] : null);

    $out = [];
    $out['payload_state'] = $schema->toPayload()['state'] ?? [];

    if (array_key_exists('client', $ctx)) {
        $schema->applyClientState($ctx['client']);
        $out['state_after_client'] = $schema->getRawState();
    }

    try {
        $dehydrated = ($ctx['validate'] ?? true) ? $schema->validate() : $schema->getState();
        $out['dehydrated'] = $dehydrated;
        $out['dehydrated_types'] = fx_types($dehydrated);
    } catch (ValidationException $e) {
        $out['validation_errors'] = $e->errors();
        $dehydrated = null;
    }

    if (($ctx['save'] ?? false) && $dehydrated !== null) {
        $target = $record ?? new ($ctx['model'] ?? Fx\Order::class);
        $target->fill($dehydrated)->save();
        $schema->record($target)->saveRelationships();
        $out['db'] = [];

        foreach ($ctx['tables'] ?? ['orders'] as $table) {
            $query = DB::table($table);

            if ($table === 'orders') {
                $query->where('id', $target->getKey());
            }

            $rows = array_map(static fn (object $row): array => array_diff_key((array) $row, array_flip(['created_at', 'updated_at'])), $query->get()->all());
            $out['db'][$table] = $table === 'orders'
                ? array_map(static fn (array $row): array => array_intersect_key($row, array_flip(array_merge(['id'], array_keys($dehydrated)))), $rows)
                : $rows;
        }
    }

    DB::rollBack();
    app()->setLocale($previousLocale);

    $context = fx_context([
        'record' => $record === null ? null : $record::class.'#'.$record->getKey(),
        'model' => $ctx['model'] ?? null,
        'operation' => $ctx['operation'] ?? ($record !== null ? 'edit' : 'create'),
        'fill' => array_key_exists('fill', $ctx) ? ($ctx['fill'] ?? 'null') : ($record !== null ? 'fill() from record' : 'fill() with defaults'),
        'client' => $ctx['client'] ?? null,
        'flow' => ($ctx['save'] ?? false) ? 'validate(); $record->fill($data)->save(); $schema->saveRelationships()' : ((($ctx['validate'] ?? true) ? 'validate()' : 'getState()').' (not saved)'),
    ]);

    return ['name' => $name, 'php' => $php, 'context' => array_filter($context, static fn ($v) => $v !== null), 'json' => $out];
}

/**
 * @param  list<array{0: string, 1: string, 2?: array<string, mixed>}>  $cases
 */
function state_fixture(string $class, array $cases, array $methodsOf = [], array $extra = []): array
{
    fx_app();
    fx_seed();

    $methods = [];

    foreach ($methodsOf as $label => $target) {
        foreach (fx_methods(...$target) as $method) {
            $methods[] = $label.'::'.$method;
        }
    }

    return [
        'class' => $class,
        'versions' => fx_versions(),
        'seed' => fx_seed_description(),
        'methods' => $methods,
        ...$extra,
        'cases' => array_map(static fn (array $c): array => state_case($c[0], $c[1], $c[2] ?? []), $cases),
        'normalised' => [],
    ];
}

/**
 * Helper cases: `$php` is an expression whose value is the JSON.
 */
function helper_case(string $name, string $php, array $ctx = []): array
{
    $previous = app()->getLocale();

    if (isset($ctx['locale'])) {
        app()->setLocale($ctx['locale']);
    }

    try {
        $json = fx_eval($php);
    } catch (Throwable $e) {
        $json = ['exception' => $e::class, 'message' => $e->getMessage()];
    }

    app()->setLocale($previous);

    return ['name' => $name, 'php' => $php, 'context' => array_filter(['app.locale' => $ctx['locale'] ?? 'en'], static fn ($v) => $v !== null), 'json' => $json];
}

$orderEdit = ['record' => 'order'];

$builders = [
    'schema-fill' => fn () => state_fixture(Schema::class, [
        // Fill modes.
        ['create_defaults', "[TextInput::make('title')->default('New order'), TextInput::make('number'), Toggle::make('is_paid'), Checkbox::make('agree'), Select::make('tags')->multiple()->options(['a' => 'A']), CheckboxList::make('flags')->options(['x' => 'X']), TagsInput::make('tags_list'), KeyValue::make('meta'), ToggleButtons::make('size')->options(['s' => 'S'])->multiple(), Slider::make('range')->range(0, 10)->multiple()]", ['validate' => false]],
        ['create_default_closure_and_now', "[DatePicker::make('ordered_on')->default(now()), DateTimePicker::make('shipped_at')->default(fn () => now()->addHour()), TextInput::make('number')->default(fn () => 'ORD-'.str_pad('7', 4, '0', STR_PAD_LEFT))]", ['validate' => false]],
        ['fill_array', "[TextInput::make('title')->default('ignored'), TextInput::make('number'), Toggle::make('is_paid')]", ['fill' => ['title' => 'Given', 'extra' => 'kept in state, not dehydrated'], 'validate' => false]],
        ['fill_array_missing_key_uses_default', "[TextInput::make('title')->default('Default title'), TextInput::make('number')]", ['fill' => ['number' => 'N-1'], 'validate' => false]],
        ['fill_record_only_field_keys', "[TextInput::make('number'), TextInput::make('title')]", $orderEdit + ['validate' => false]],
        ['fill_record_hidden_attribute_is_null', "[TextInput::make('secret')]", $orderEdit + ['validate' => false]],
        ['fill_record_casts', "[TextInput::make('total_cents'), TextInput::make('amount'), TextInput::make('ratio'), Toggle::make('is_paid'), TextInput::make('status'), TextInput::make('priority'), Hidden::make('ordered_on'), Hidden::make('shipped_at'), Hidden::make('paid_at'), Hidden::make('cutoff'), Hidden::make('meta'), Hidden::make('options'), Hidden::make('payload'), Hidden::make('created_at')]", $orderEdit + ['validate' => false]],
        ['fill_record_default_not_applied', "[TextInput::make('title')->default('ignored on edit')]", ['record' => 'order', 'validate' => false]],
        ['fill_record_null_attribute_default_not_applied', "[TextInput::make('title')->default('ignored on edit')]", ['record' => 'empty', 'validate' => false]],
        ['fill_record_missing_attribute_uses_default', "[TextInput::make('not_a_column')->default('from default')]", ['record' => 'order', 'validate' => false]],
        ['nested_state_path_from_json', "[TextInput::make('meta.color'), TextInput::make('meta.nested.a'), Group::make([TextInput::make('size')])->statePath('meta')]", $orderEdit + ['validate' => false]],
        ['format_state_using_on_fill', "[TextInput::make('number')->formatStateUsing(fn (\$state) => strtolower(\$state)), TextInput::make('title')->formatStateUsing(fn () => 'never on create')]", $orderEdit + ['validate' => false]],
        ['format_state_using_skipped_on_create_defaults', "[TextInput::make('title')->default('Default')->formatStateUsing(fn (\$state) => 'formatted')]", ['validate' => false]],
        ['after_state_hydrated_sets_sibling', "[TextInput::make('number')->afterStateHydrated(fn (\$state, \$set) => \$set('title', 'from '.\$state)), TextInput::make('title')]", $orderEdit + ['validate' => false]],
        ['hidden_field_not_in_payload', "[TextInput::make('number'), TextInput::make('secret_note')->default('admin only')->hidden()]", ['validate' => false]],
        // Dehydration flags.
        ['dehydration_flags', "[TextInput::make('a')->default('a'), TextInput::make('b')->default('b')->disabled(), TextInput::make('c')->default('c')->disabled()->dehydrated(), TextInput::make('d')->default('d')->dehydrated(false), TextInput::make('e')->default('e')->hidden(), TextInput::make('f')->default('f')->hidden()->dehydratedWhenHidden(), TextInput::make('g')->default('g')->saved(false), Hidden::make('h')->default('h')]", ['validate' => false]],
        ['dehydrate_state_using_and_mutate', "[TextInput::make('number')->dehydrateStateUsing(fn (\$state) => strtoupper(\$state))->mutateDehydratedStateUsing(fn (\$state) => \$state.'!'), TextInput::make('qty')->integer()->default('7')->mutateDehydratedStateUsing(fn (\$state) => \$state * 2)]", ['fill' => ['number' => 'abc'], 'validate' => false]],
        ['before_state_dehydrated', "[TextInput::make('number')->beforeStateDehydrated(fn (\$state, \$set) => \$set('title', 'set before dehydrate')), TextInput::make('title')]", ['fill' => ['number' => 'x'], 'validate' => false]],
        // Client state.
        ['client_hidden_field_keeps_server_value', "[TextInput::make('number'), TextInput::make('internal')->default('server')->hidden()]", ['client' => ['number' => 'from browser', 'internal' => 'tampered'], 'validate' => false]],
        ['client_read_only_keeps_server_value', "[TextInput::make('number')->readOnly(), TextInput::make('title')]", $orderEdit + ['client' => ['number' => 'tampered', 'title' => 'New title'], 'validate' => false]],
        ['client_disabled_not_dehydrated', "[TextInput::make('number')->disabled(), TextInput::make('title')]", $orderEdit + ['client' => ['number' => 'tampered', 'title' => 'T'], 'validate' => false]],
        ['client_unknown_keys_kept_in_state_not_dehydrated', "[TextInput::make('title')]", ['client' => ['title' => 'T', 'is_admin' => true], 'validate' => false]],
        ['client_live_revealed_field_gets_server_default', "[Toggle::make('more')->live(), TextInput::make('detail')->default('server default')->visible(fn (\$get) => \$get('more'))]", ['client' => ['more' => true], 'validate' => false]],
        // Validation.
        ['validation_errors', "[TextInput::make('title')->required(), TextInput::make('qty')->integer()->minValue(1), Select::make('status')->options(['a' => 'A'])]", ['client' => ['title' => '', 'qty' => '0', 'status' => 'zzz']]],
        ['validation_passes_returns_dehydrated', "[TextInput::make('title')->required()->maxLength(10), TextInput::make('qty')->integer()]", ['client' => ['title' => '  Hello  ', 'qty' => '12']]],
        // Save flow.
        ['save_scalar_fields', "[TextInput::make('title'), TextInput::make('total_cents')->integer(), TextInput::make('amount')->numeric(), Toggle::make('is_paid'), Select::make('status')->options(['draft' => 'Draft', 'published' => 'Published']), DatePicker::make('ordered_on'), DateTimePicker::make('shipped_at'), TagsInput::make('tags_list'), KeyValue::make('meta')]", $orderEdit + ['client' => ['title' => 'Edited', 'total_cents' => '999', 'amount' => '10.5', 'is_paid' => false, 'status' => 'published', 'ordered_on' => '2026-04-05', 'shipped_at' => '2026-04-05 10:00:00', 'tags_list' => [' x ', '', 'y'], 'meta' => [['key' => 'a', 'value' => '1'], ['key' => '', 'value' => 'dropped']]], 'save' => true]],
        ['create_and_save', "[TextInput::make('number')->required(), MoneyInput::make('total_cents')->currency('USD')->minorUnits(), Select::make('category_id')->relationship('category', 'name'), Select::make('tags')->relationship('tags', 'name')->multiple()]", ['model' => Fx\Order::class, 'client' => ['number' => 'ORD-9', 'total_cents' => '12.34', 'category_id' => '1', 'tags' => ['2', '3']], 'save' => true, 'tables' => ['orders', 'order_tag']]],
    ], [
        'Schema' => [Schema::class, null],
        'HasState' => [AlfaSix\Alfakit\Forms\Components\Concerns\HasState::class, null, true],
    ]),

    'fields' => fn () => state_fixture(AlfaSix\Alfakit\Forms\Components\Field::class, [
        // TextInput.
        ['text_input_from_int_and_decimal_columns', "[TextInput::make('total_cents'), TextInput::make('amount'), TextInput::make('ratio')]", $orderEdit + ['validate' => false]],
        ['text_input_numeric_integer_dehydrate', "[TextInput::make('a')->numeric(), TextInput::make('b')->numeric(), TextInput::make('c')->integer(), TextInput::make('d')->integer(), TextInput::make('e')->numeric(), TextInput::make('f')]", ['client' => ['a' => '12.50', 'b' => '1e3', 'c' => '42', 'd' => 'abc', 'e' => '', 'f' => 12], 'validate' => false]],
        ['text_input_trim_and_strip', "[TextInput::make('a'), TextInput::make('b')->trim(), TextInput::make('c')->stripCharacters([',', ' ']), TextInput::make('d')->numeric()->stripCharacters(',')]", ['client' => ['a' => '  padded  ', 'b' => '  trimmed  ', 'c' => '1, 234', 'd' => '1,234.5'], 'validate' => false]],
        ['textarea_trim_empty', "[Textarea::make('a'), Textarea::make('b'), Textarea::make('c')->trim(), Textarea::make('d')->trim()]", ['client' => ['a' => "  line\n  ", 'b' => '   ', 'c' => "  line\n  ", 'd' => '   '], 'validate' => false]],
        // Booleans.
        ['toggle_checkbox_from_record', "[Toggle::make('is_paid'), Checkbox::make('is_paid_copy')->default(true)]", $orderEdit + ['validate' => false]],
        ['toggle_checkbox_dehydrate', "[Toggle::make('a'), Toggle::make('b'), Checkbox::make('c'), Checkbox::make('d')]", ['client' => ['a' => '1', 'b' => '0', 'c' => 'on', 'd' => null], 'validate' => false]],
        ['radio_boolean_and_plain', "[Radio::make('a')->boolean(), Radio::make('b')->boolean(), Radio::make('c')->options(['x' => 'X'])]", ['client' => ['a' => '1', 'b' => '', 'c' => 'x'], 'validate' => false]],
        // Selects.
        ['select_enum_cast_value', "[Select::make('status')->options(Status::class), Select::make('priority')->options(Priority::class)]", $orderEdit + ['validate' => false]],
        ['select_dehydrate_single_multiple_boolean', "[Select::make('a')->options(['1' => 'One']), Select::make('b')->options(['x' => 'X'])->multiple(), Select::make('c')->options(['x' => 'X'])->multiple(), Select::make('d')->boolean(), Select::make('e')->options(['x' => 'X'])]", ['client' => ['a' => '1', 'b' => 'x', 'c' => null, 'd' => '0', 'e' => ''], 'validate' => false]],
        ['select_belongs_to_relationship', "[Select::make('customer_id')->relationship('customer', 'name'), Select::make('category_id')->relationship('category', 'name')]", $orderEdit + ['validate' => false]],
        ['select_belongs_to_many_load_and_sync', "[Select::make('tags')->relationship('tags', 'name')->multiple()]", $orderEdit + ['client' => ['tags' => ['1', '3']], 'save' => true, 'tables' => ['order_tag']]],
        ['checkbox_list_relationship_sync', "[CheckboxList::make('tags')->relationship('tags', 'name')]", $orderEdit + ['client' => ['tags' => ['2']], 'save' => true, 'tables' => ['order_tag']]],
        ['checkbox_list_plain_dehydrate', "[CheckboxList::make('a')->options(['x' => 'X', 'y' => 'Y']), CheckboxList::make('b')->options(['x' => 'X'])]", ['client' => ['a' => ['y' => 'y', 'x' => 'x'], 'b' => 'x'], 'validate' => false]],
        ['toggle_buttons', "[ToggleButtons::make('a')->options(['x' => 'X']), ToggleButtons::make('b')->options(['x' => 'X', 'y' => 'Y'])->multiple(), ToggleButtons::make('c')->boolean()]", ['client' => ['a' => '', 'b' => ['y'], 'c' => 'true'], 'validate' => false]],
        // Dates.
        ['date_picker_from_date_cast', "[DatePicker::make('ordered_on')]", $orderEdit + ['validate' => false]],
        ['date_time_picker_shifts_to_panel_timezone', "[DateTimePicker::make('shipped_at'), DateTimePicker::make('paid_at')->seconds(false)]", $orderEdit + ['validate' => false]],
        ['time_picker_no_shift', "[TimePicker::make('cutoff'), TimePicker::make('cutoff_copy')->default('08:05')]", $orderEdit + ['validate' => false]],
        ['date_picker_custom_format_and_timezone', "[DatePicker::make('ordered_on')->format('d/m/Y'), DateTimePicker::make('shipped_at')->timezone('America/New_York'), DateTimePicker::make('created_at')->format('Y-m-d\\\\TH:i')]", $orderEdit + ['validate' => false]],
        ['date_pickers_dehydrate_to_storage_timezone', "[DatePicker::make('ordered_on'), DateTimePicker::make('shipped_at'), TimePicker::make('cutoff'), DateTimePicker::make('blank')]", ['client' => ['ordered_on' => '2026-04-05', 'shipped_at' => '2026-04-05 03:00:00', 'cutoff' => '09:30', 'blank' => ''], 'validate' => false]],
        ['date_picker_day_first_format_round_trip', "[DatePicker::make('ordered_on')->format('d/m/Y')]", $orderEdit + ['client' => ['ordered_on' => '01/03/2026'], 'save' => true]],
        ['date_picker_unparsable_left_for_validation', "[DatePicker::make('ordered_on')]", ['client' => ['ordered_on' => 'not a date']]],
        ['date_picker_carbon_default_payload', "[DateTimePicker::make('at')->default(Carbon::parse('2026-01-01 20:30:00', 'UTC'))]", ['validate' => false]],
        // Money.
        ['money_input_decimal_column', "[MoneyInput::make('amount')->currency('USD')]", $orderEdit + ['validate' => false]],
        ['money_input_minor_units', "[MoneyInput::make('total_cents')->currency('USD')->minorUnits(), MoneyInput::make('jpy')->currency('JPY')->minorUnits()->default(1234), MoneyInput::make('bhd')->currency('BHD')->minorUnits()->default(1234), MoneyInput::make('neg')->currency('USD')->minorUnits()->default(-5)]", $orderEdit + ['validate' => false]],
        ['money_input_currency_from_get', "[TextInput::make('currency'), MoneyInput::make('amount')->currency(fn (\$get) => \$get('currency'))]", $orderEdit + ['validate' => false]],
        ['money_input_dehydrate', "[MoneyInput::make('a')->currency('USD'), MoneyInput::make('b')->currency('USD')->minorUnits(), MoneyInput::make('c')->currency('JPY')->minorUnits(), MoneyInput::make('d')->currency('BHD')->minorUnits(), MoneyInput::make('e')->currency('USD'), MoneyInput::make('f')->currency('USD')]", ['client' => ['a' => '12.345', 'b' => '12.345', 'c' => '1234.6', 'd' => '1.2345', 'e' => '', 'f' => 'abc'], 'validate' => false]],
        ['money_input_save_minor_units', "[MoneyInput::make('total_cents')->currency('USD')->minorUnits(), MoneyInput::make('amount')->currency('EUR')]", $orderEdit + ['client' => ['total_cents' => '99.99', 'amount' => '0.5'], 'save' => true]],
        // JSON-ish fields.
        ['tags_input_array_and_separator', "[TagsInput::make('tags_list'), TagsInput::make('title')->separator(' ')]", $orderEdit + ['validate' => false]],
        ['tags_input_dehydrate', "[TagsInput::make('a'), TagsInput::make('b')->separator(','), TagsInput::make('c')]", ['client' => ['a' => [' x', '', 'y', ['nested']], 'b' => ['p', ' q '], 'c' => null], 'validate' => false]],
        ['key_value_from_array_cast', "[KeyValue::make('meta'), KeyValue::make('options')]", $orderEdit + ['validate' => false]],
        ['key_value_dehydrate_rows_and_map', "[KeyValue::make('a'), KeyValue::make('b'), KeyValue::make('c')]", ['client' => ['a' => [['key' => 'k', 'value' => 'v'], ['key' => 'k', 'value' => 'dup wins'], ['key' => 5, 'value' => null], ['key' => ['x'], 'value' => 'bad key']], 'b' => ['x' => '1', '' => 'blank key'], 'c' => 'not an array'], 'validate' => false]],
        ['color_picker_and_slider', "[ColorPicker::make('color'), ColorPicker::make('blank'), Slider::make('one')->range(0, 100), Slider::make('two')->range(0, 100)->multiple()]", ['client' => ['color' => '#ff8800', 'blank' => '', 'one' => '42', 'two' => ['80', '20']], 'validate' => false]],
        ['markdown_and_rich_editor', "[MarkdownEditor::make('notes'), RichEditor::make('body'), MarkdownEditor::make('blank')]", ['client' => ['notes' => '**x**', 'body' => '<p>Hello <script>x</script><strong>w</strong></p>', 'blank' => ''], 'validate' => false]],
        ['rich_editor_from_record', "[RichEditor::make('notes')]", $orderEdit + ['validate' => false]],
        // Repeaters and relationships.
        ['repeater_json_column', "[Repeater::make('payload.list')->simple(TextInput::make('v')), Repeater::make('lines')->schema([TextInput::make('sku'), TextInput::make('qty')->integer()])->default([['sku' => 'A', 'qty' => 1]])]", ['validate' => false]],
        ['repeater_has_many_relationship_fill', "[Repeater::make('items')->relationship()->schema([TextInput::make('name'), MoneyInput::make('price_cents')->currency('USD')->minorUnits(), TextInput::make('qty')->integer()])]", $orderEdit + ['validate' => false]],
        ['repeater_has_many_relationship_save', "[Repeater::make('items')->relationship()->orderColumn('sort')->schema([TextInput::make('name'), MoneyInput::make('price_cents')->currency('USD')->minorUnits(), TextInput::make('qty')->integer()])]", $orderEdit + ['client' => ['items' => [['id' => 2, 'name' => 'Pen (edited)', 'price_cents' => '3.00', 'qty' => '5'], ['name' => 'Ink', 'price_cents' => '7.5', 'qty' => '1']]], 'save' => true, 'tables' => ['order_items']]],
        ['section_has_one_relationship', "[TextInput::make('number'), Section::make('Note')->relationship('note')->schema([Textarea::make('body')])]", $orderEdit + ['client' => ['number' => 'ORD-0001', 'note' => ['body' => '  Ring twice  ']], 'save' => true, 'tables' => ['orders', 'order_notes']]],
        ['section_has_one_relationship_create_related', "[Section::make('Note')->relationship('note')->schema([Textarea::make('body')])]", ['record' => 'empty', 'client' => ['note' => ['body' => 'First note']], 'save' => true, 'tables' => ['order_notes']]],
        ['group_has_one_on_user', "[TextInput::make('name'), Group::make([TextInput::make('bio'), TextInput::make('twitter')])->relationship('profile')]", ['record' => 'ada', 'validate' => false]],
    ], [
        'Field' => [AlfaSix\Alfakit\Forms\Components\Field::class, AlfaSix\Alfakit\Schemas\Components\Component::class],
        'MoneyInput' => [AlfaSix\Alfakit\Forms\Components\MoneyInput::class, AlfaSix\Alfakit\Forms\Components\TextInput::class, true],
        'DatePicker' => [AlfaSix\Alfakit\Forms\Components\DatePicker::class, AlfaSix\Alfakit\Forms\Components\Field::class, true],
    ]),

    'formatting' => function (): array {
        fx_app();
        fx_seed();
        fx_use_panel();
        $amounts = [0, 1234.5, -1234.5, 0.005, 1234567.891];
        $locales = ['en', 'de', 'fr', 'ar', 'hi_IN', 'ja', 'pt_BR'];
        $cases = [];

        foreach ($locales as $locale) {
            $cases[] = helper_case("number_format_default_{$locale}", 'array_map(fn ($n) => NumberFormat::format($n, locale: '.var_export($locale, true).'), '.var_export($amounts, true).')');
            $cases[] = helper_case("number_format_precision_2_{$locale}", 'array_map(fn ($n) => NumberFormat::format($n, 2, locale: '.var_export($locale, true).'), '.var_export($amounts, true).')');
            $cases[] = helper_case("number_format_max_precision_1_{$locale}", 'array_map(fn ($n) => NumberFormat::format($n, maxPrecision: 1, locale: '.var_export($locale, true).'), '.var_export($amounts, true).')');

            foreach (['USD', 'EUR', 'JPY', 'BHD', 'INR'] as $currency) {
                $cases[] = helper_case("currency_format_{$currency}_{$locale}", 'array_map(fn ($n) => Currency::format($n, '.var_export($currency, true).', '.var_export($locale, true).'), '.var_export($amounts, true).')');
            }

            $cases[] = helper_case("currency_symbol_name_{$locale}", "array_map(fn (\$c) => [Currency::symbol(\$c, ".var_export($locale, true)."), Currency::name(\$c, ".var_export($locale, true).')], [\'USD\', \'EUR\', \'GBP\', \'JPY\', \'BHD\', \'AED\', \'INR\', \'CHF\'])');
            $cases[] = helper_case("file_size_{$locale}", 'array_map(fn ($b) => NumberFormat::fileSize($b, locale: '.var_export($locale, true).'), [0, 1, 1023, 1024, 1536, 1048576, 5368709120, 1099511627776 * 2048])');
        }

        array_push($cases,
            helper_case('currency_format_minor_units', "[Currency::format(123456, 'USD', 'en', inMinorUnits: true), Currency::format(123456, 'JPY', 'en', inMinorUnits: true), Currency::format(123456, 'BHD', 'en', inMinorUnits: true), Currency::format(-5, 'USD', 'en', inMinorUnits: true), Currency::format(null, 'USD', 'en')]"),
            helper_case('currency_format_default_currency_and_locale', "[Currency::format(10), Currency::default()]"),
            helper_case('currency_format_app_locale_de', "Currency::format(1234.5, 'EUR')", ['locale' => 'de']),
            helper_case('currency_decimals', "array_map(fn (\$c) => Currency::decimals(\$c), ['USD' => 'USD', 'JPY' => 'JPY', 'BHD' => 'BHD', 'KWD' => 'KWD', 'CLP' => 'CLP', 'ISK' => 'ISK', 'XXX' => 'XXX', 'ZZZ' => 'ZZZ', 'usd' => 'usd'])"),
            helper_case('currency_normalize', "array_map(function (\$c) { try { return Currency::normalize(\$c); } catch (\\Throwable \$e) { return get_class(\$e).': '.\$e->getMessage(); } }, [' usd ', 'eur', 'US', 'USDT', '12A'])"),
            helper_case('currency_to_minor_units', "[Currency::toMinorUnits('12.345', 'USD'), Currency::toMinorUnits(12.344, 'USD'), Currency::toMinorUnits('-0.005', 'USD'), Currency::toMinorUnits('1234.6', 'JPY'), Currency::toMinorUnits('1.2345', 'BHD'), Currency::toMinorUnits(1.005, 'USD'), Currency::toMinorUnits('0.285', 'USD')]"),
            helper_case('currency_from_minor_units', "[Currency::fromMinorUnits(123456, 'USD'), Currency::fromMinorUnits(5, 'USD'), Currency::fromMinorUnits(-5, 'USD'), Currency::fromMinorUnits(-123456, 'BHD'), Currency::fromMinorUnits(7, 'BHD'), Currency::fromMinorUnits(1234, 'JPY'), Currency::fromMinorUnits(0, 'USD')]"),
            helper_case('currency_options_subset', "Currency::options(['usd', 'EUR', 'JPY'], 'en')"),
            helper_case('currency_codes_count_and_sample', "(fn (\$codes) => ['count' => count(\$codes), 'first' => array_slice(\$codes, 0, 5), 'has_USD' => in_array('USD', \$codes, true)])(Currency::codes())"),
            helper_case('html_from', "[Html::from('a < b & \"c\"'), Html::from(new HtmlString('<b>x</b>')), Html::from(null), Html::from(12), Html::from(\"it's\")]"),
            helper_case('html_to_text', "[Html::toText('<b>Bold</b> &amp; <i>it</i>'), Html::toText(new HtmlString('<p>x</p><p>y</p>')), Html::toText(null), Html::toText('a &lt; b')]"),
            helper_case('html_sanitize', "[
                Html::sanitize('<p onclick=\"x()\">Hi <script>alert(1)</script><a href=\"javascript:alert(1)\">j</a> <a href=\"https://e.com\" target=\"_blank\">e</a></p>'),
                Html::sanitize('<img src=\"https://e.com/a.png\" onerror=\"x()\"><img src=\"data:image/png;base64,AAAA\"><iframe src=\"https://e.com\"></iframe>'),
                Html::sanitize('<span style=\"color:red;background:url(x)\">s</span><mark>m</mark><table><tr><td colspan=\"2\">t</td></tr></table>'),
                Html::sanitize('<h1 class=\"x\" id=\"y\">h</h1><ul><li>a</li></ul><pre><code class=\"language-php\">x</code></pre>'),
                Html::sanitize(null),
            ]"),
            helper_case('html_markdown', "[Html::markdown('# Title\n\n**b** _i_ `c` [l](https://e.com) [j](javascript:x)\n\n<b>raw</b>'), Html::markdown('| a | b |\n|---|---|\n| 1 | 2 |'), Html::markdown('<b>raw</b>', sanitize: false), Html::markdown('line1\nline2')]"),
            helper_case('url_sanitize', "array_map(fn (\$u) => Url::sanitize(\$u), ['https://e.com', 'http://e.com', '/rel', 'rel/path', '#frag', '?q=1', 'mailto:a@b.c', 'tel:+1', 'ftp://e.com', 'javascript:alert(1)', 'JaVaScRiPt:x', ' java\tscript:x', \"\u{200B}javascript:x\", 'javascript&colon;x', 'javascript&amp;colon;x', '//e.com', '/\\\\e.com', 'data:text/html,x', 'vbscript:x', '', '   ', 'a:b/c', 'https:', 'x?y:z'])"),
            helper_case('url_sanitize_custom_schemes', "[Url::sanitize('ftp://e.com', ['ftp']), Url::sanitize('//e.com', ['mailto']), Url::sanitize('https://e.com', ['mailto'])]"),
            helper_case('css_color_sanitize', "array_map(fn (\$c) => \\AlfaSix\\Alfakit\\Support\\Colors\\CssColor::sanitize(\$c), ['#abc', '#abcd', '#aabbcc', '#aabbccdd', '#abcde', 'rgb(1,2,3)', 'rgba(1, 2, 3, 0.5)', 'rgb(1 2 3 / 50%)', 'hsl(120deg 50% 50%)', 'hwb(1 2% 3%)', 'lab(50% 40 59.5)', 'oklch(0.7 0.1 none)', 'color(srgb 1 0 0)', 'red', 'transparent', 'currentColor', 'a', 'verylongcolornamethatexceeds', 'rgb(calc(1),2,3)', 'rgb(1,2,3);x', 'var(--a)', 12, null, ' blue '])"),
            helper_case('labels_from_name', "array_map(fn (\$n) => \\AlfaSix\\Alfakit\\Support\\Labels::fromName(\$n), ['name', 'first_name', 'firstName', 'author.name', 'author.title', 'category_id', 'author_uuid', 'userId', 'api_key', 'html_url', 'meta.seo_title', 'iban', 'is_vat_registered', 'created_at', 'kebab-case-name', 'a__b', '_id', 'address.street.line_1', 'x.label'])"),
            helper_case('labels_from_name_form_field', "array_map(fn (\$n) => \\AlfaSix\\Alfakit\\Support\\Labels::fromName(\$n, isRelationshipPath: false), ['author.name', 'meta.seo_title', 'items.0.price'])"),
            helper_case('record_state_get', "(function () { \$o = Order::query()->find(1); return [
                'scalar' => RecordState::get(\$o, 'number'),
                'json_path' => RecordState::get(\$o, 'meta.nested.a'),
                'belongs_to' => RecordState::get(\$o, 'customer.name'),
                'nested_has_one' => RecordState::get(\$o, 'customer.profile.bio'),
                'many' => RecordState::get(\$o, 'tags.name'),
                'many_ids' => RecordState::get(\$o, 'items.qty'),
                'missing' => RecordState::get(\$o, 'nope.x'),
                'array_list' => RecordState::get(['a' => [['b' => 1], ['b' => 2]]], 'a.1.b'),
                'empty_path' => RecordState::get(['x' => 1], ''),
            ]; })()"),
            helper_case('enum_state', "[\\AlfaSix\\Alfakit\\Support\\EnumState::options(Status::class), \\AlfaSix\\Alfakit\\Support\\EnumState::options(Priority::class), \\AlfaSix\\Alfakit\\Support\\EnumState::options(Size::class), \\AlfaSix\\Alfakit\\Support\\EnumState::resolve('3', Priority::class)?->name, \\AlfaSix\\Alfakit\\Support\\EnumState::resolve('x', Priority::class), \\AlfaSix\\Alfakit\\Support\\EnumState::resolve('Small', Size::class)?->name]"),
            helper_case('carbon_formats_used_by_entries', "(function () { \$d = Carbon::parse('2026-03-02 22:30:00', 'UTC')->setTimezone('Asia/Dubai'); return ['M j, Y' => \$d->translatedFormat('M j, Y'), 'M j, Y H:i' => \$d->translatedFormat('M j, Y H:i'), 'H:i' => \$d->translatedFormat('H:i'), 'L' => \$d->isoFormat('L'), 'LLL' => \$d->isoFormat('LLL'), 'LT' => \$d->isoFormat('LT'), 'diff' => \$d->diffForHumans(), 'json' => json_encode(\$d), 'string' => (string) \$d]; })()"),
            helper_case('carbon_formats_locale_de', "(function () { \$d = Carbon::parse('2026-03-02 22:30:00', 'UTC')->setTimezone('Asia/Dubai'); return ['M j, Y' => \$d->translatedFormat('M j, Y'), 'L' => \$d->isoFormat('L'), 'LLL' => \$d->isoFormat('LLL'), 'LT' => \$d->isoFormat('LT'), 'diff' => \$d->diffForHumans()]; })()", ['locale' => 'de']),
            helper_case('carbon_formats_locale_ar', "(function () { \$d = Carbon::parse('2026-03-02 22:30:00', 'UTC')->setTimezone('Asia/Dubai'); return ['M j, Y' => \$d->translatedFormat('M j, Y'), 'L' => \$d->isoFormat('L'), 'LLL' => \$d->isoFormat('LLL'), 'LT' => \$d->isoFormat('LT'), 'diff' => \$d->diffForHumans()]; })()", ['locale' => 'ar']),
        );

        return [
            'class' => AlfaSix\Alfakit\Support\NumberFormat::class,
            'classes' => [AlfaSix\Alfakit\Support\NumberFormat::class, AlfaSix\Alfakit\Support\Currency::class, AlfaSix\Alfakit\Support\Html::class, AlfaSix\Alfakit\Support\Url::class, AlfaSix\Alfakit\Support\Colors\CssColor::class, AlfaSix\Alfakit\Support\Labels::class, AlfaSix\Alfakit\Support\RecordState::class, AlfaSix\Alfakit\Support\EnumState::class, AlfaSix\Alfakit\Support\Concerns\CanFormatState::class],
            'versions' => fx_versions(),
            'methods' => array_merge(...array_map(
                static fn (array $t): array => array_map(static fn (string $m): string => class_basename($t[0]).'::'.$m, fx_methods(...$t)),
                [[AlfaSix\Alfakit\Support\NumberFormat::class], [AlfaSix\Alfakit\Support\Currency::class], [AlfaSix\Alfakit\Support\Html::class], [AlfaSix\Alfakit\Support\Url::class], [AlfaSix\Alfakit\Support\Colors\CssColor::class], [AlfaSix\Alfakit\Support\Labels::class], [AlfaSix\Alfakit\Support\RecordState::class], [AlfaSix\Alfakit\Support\EnumState::class], [AlfaSix\Alfakit\Support\Concerns\CanFormatState::class, null, true]],
            )),
            'notes' => ['Strings depend on ICU (see versions.icu): NBSP U+00A0, NNBSP U+202F and RLM U+200F appear in money and numbers; JSON keeps them escaped.'],
            'cases' => $cases,
            'normalised' => [],
        ];
    },
];

fx_main(__FILE__, $builders, $argv);
