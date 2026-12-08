<?php

/*
 * Golden fixtures for infolist entries: `php generate.php [fixture]`.
 * Each case evaluates its `php` snippet (an entry), puts it in a root `Schema` with
 * `operation('view')` bound to the case's record (or raw state), and stores `toSchema()[0]`.
 */

declare(strict_types=1);

require __DIR__.'/../_php/iws_bootstrap.php';

use AlfaSix\Alfakit\Infolists\Components;
use AlfaSix\Alfakit\Schemas\Components\Component;
use AlfaSix\Alfakit\Schemas\Schema;

/**
 * @param  array{record?: string, rawState?: array<string, mixed>, locale?: string, setup?: string, all?: bool, operation?: string}  $ctx
 * @return array<string, mixed>
 */
function entry_case(string $name, string $php, array $ctx = []): array
{
    $app = app();
    $previousLocale = $app->getLocale();
    fx_use_panel();

    if (isset($ctx['locale'])) {
        $app->setLocale($ctx['locale']);
    }

    if (isset($ctx['setup'])) {
        fx_eval($ctx['setup'].'; return null;');
    }

    $recordName = $ctx['record'] ?? 'order';
    $record = match ($recordName) {
        'order' => Fx\Order::query()->find(1),
        'empty' => Fx\Order::query()->find(2),
        'ada' => Fx\User::query()->find(1),
        'none' => null,
    };

    try {
        $component = fx_eval($php, ['record' => $record]);
        $schema = Schema::make()->components(is_array($component) ? $component : [$component])->operation($ctx['operation'] ?? 'view');

        if ($record !== null) {
            $schema->record($record);
        } else {
            $schema->rawState($ctx['rawState'] ?? []);
        }

        $json = $schema->toSchema();
        $json = ($ctx['all'] ?? false) ? $json : ($json[0] ?? null);
    } catch (Throwable $e) {
        if (! ($ctx['throws'] ?? false)) {
            throw $e;
        }

        // The message names the eval()'d closure: keep its first sentence only.
        $json = ['exception' => $e::class, 'message' => preg_replace('/\{closure:[^}]*\}/', '{closure}', $e->getMessage())];
    }

    $context = fx_context([
        'record' => $record === null ? null : $record::class.'#'.$record->getKey(),
        'rawState' => $ctx['rawState'] ?? null,
        'operation' => $ctx['operation'] ?? 'view',
        'setup' => $ctx['setup'] ?? null,
        'throws' => ($ctx['throws'] ?? false) ?: null,
        'output' => ($ctx['all'] ?? false) ? 'Schema::toSchema() (all visible components)' : 'Schema::toSchema()[0]',
    ]);
    $app->setLocale($previousLocale);

    return ['name' => $name, 'php' => $php, 'context' => array_filter($context, static fn ($v) => $v !== null), 'json' => $json];
}

/**
 * @param  list<array{0: string, 1: string, 2?: array<string, mixed>}>  $cases
 */
function entry_fixture(string $class, ?string $stopAt, array $cases, array $notes = []): array
{
    fx_app();
    fx_seed();
    fx_use_panel();

    return [
        'class' => $class,
        'versions' => fx_versions(),
        'seed' => fx_seed_description(),
        'methods' => fx_methods($class, $stopAt),
        'notes' => $notes ?: null,
        'disks' => $class === Components\ImageEntry::class ? ['default' => 'public', 'public' => ['driver' => 'local', 'url' => 'http://localhost/storage', 'visibility' => 'public'], 'private' => ['driver' => 'local', 'serve' => true, 'visibility' => 'private', 'url' => '(none)'], 'note' => 'no files exist on either disk; temporary URLs are signed with the fixed APP_KEY and expire FX_NOW + the default expiry'] : null,
        'cases' => array_map(static fn (array $c): array => entry_case($c[0], $c[1], $c[2] ?? []), $cases),
        'normalised' => [],
    ];
}

$builders = [
    'entry' => fn () => entry_fixture(Components\Entry::class, null, [
        ['minimal_text_entry', "TextEntry::make('number')"],
        ['label_from_relationship_path', "TextEntry::make('customer.name')"],
        ['label_from_nested_relationship', "TextEntry::make('customer.profile.bio')"],
        ['label_strips_id_suffix', "TextEntry::make('category_id')"],
        ['label_acronyms', "TextEntry::make('website_url')->state('x')"],
        ['label_camel_case', "TextEntry::make('createdAt')->state('x')"],
        ['label_explicit', "TextEntry::make('number')->label('Order #')"],
        ['label_closure_record', "TextEntry::make('number')->label(fn (Order \$record) => 'No. '.\$record->getKey())"],
        ['label_hidden', "TextEntry::make('number')->hiddenLabel()"],
        ['label_translated', "TextEntry::make('number')->label('alfakit::forms.key_value.key')->translateLabel()"],
        ['state_missing_attribute', "TextEntry::make('does_not_exist')"],
        ['state_constant', "TextEntry::make('anything')->state('Fixed value')"],
        ['state_closure_record', "TextEntry::make('computed')->state(fn (Order \$record) => \$record->number.'/'.\$record->items()->count())"],
        ['getStateUsing_closure', "TextEntry::make('computed')->getStateUsing(fn (\$record) => strtoupper(\$record->number))"],
        ['default_applies_on_null', "TextEntry::make('title')->default('Untitled')", ['record' => 'empty']],
        ['default_ignored_when_filled', "TextEntry::make('number')->default('Untitled')"],
        ['default_on_empty_array', "TextEntry::make('tags_list')->default(['none'])", ['record' => 'empty']],
        ['raw_state_injection', "TextEntry::make('status')->formatStateUsing(fn (\$state, \$rawState) => \$rawState.' / '.\$state->value)"],
        ['placeholder_on_null', "TextEntry::make('title')->placeholder('—')", ['record' => 'empty']],
        ['placeholder_when_filled', "TextEntry::make('number')->placeholder('—')"],
        ['url_string', "TextEntry::make('number')->url('https://example.com/orders/1')"],
        ['url_closure_new_tab', "TextEntry::make('number')->url(fn (Order \$record) => '/admin/orders/'.\$record->id, true)"],
        ['url_open_in_new_tab_method', "TextEntry::make('number')->url('/x')->openUrlInNewTab()"],
        ['url_javascript_dropped', "TextEntry::make('number')->url('javascript:alert(1)')"],
        ['url_entity_encoded_javascript_dropped', "TextEntry::make('number')->url('java&#x09;script&colon;alert(1)')"],
        ['url_protocol_relative', "TextEntry::make('number')->url('//cdn.example.com/x')"],
        ['url_mailto', "TextEntry::make('number')->url('mailto:a@example.com')"],
        ['url_data_dropped', "TextEntry::make('number')->url('data:text/html,<b>x</b>')"],
        ['url_blank_is_null', "TextEntry::make('number')->url('   ')"],
        ['tooltip', "TextEntry::make('number')->tooltip('Order number')"],
        ['helper_text_string_is_escaped', "TextEntry::make('number')->helperText('Use <b>this</b> & that')"],
        ['helper_text_htmlable', "TextEntry::make('number')->helperText(new HtmlString('<b>bold</b>'))"],
        ['hint_and_icon_and_color', "TextEntry::make('number')->hint('Hint text')->hintIcon('info')->hintColor('warning')"],
        ['hint_icon_alias', "TextEntry::make('number')->hintIcon('app::info')", ['setup' => "\\AlfaSix\\Alfakit\\Support\\Icons::register(['app::info' => 'circle-help'])"]],
        ['inline_label', "TextEntry::make('number')->inlineLabel()"],
        ['schema_inline_label', "TextEntry::make('number')->inlineLabel(null)"],
        ['extra_entry_wrapper_attributes', "TextEntry::make('number')->extraEntryWrapperAttributes(['class' => 'a', 'data-x' => '1'])->extraEntryWrapperAttributes(['class' => 'b'], merge: true)"],
        ['extra_attributes', "TextEntry::make('number')->extraAttributes(['class' => 'font-bold', 'data-test' => 'n'])"],
        ['alignment_enum', "TextEntry::make('number')->alignment(Alignment::Center)"],
        ['alignment_left_maps_to_start', "TextEntry::make('number')->alignment('left')"],
        ['alignment_right_maps_to_end', "TextEntry::make('number')->alignment('right')"],
        ['align_end', "TextEntry::make('number')->alignEnd()"],
        ['align_justify_false', "TextEntry::make('number')->alignJustify(false)"],
        ['column_span_int', "TextEntry::make('number')->columnSpan(2)"],
        ['column_span_full', "TextEntry::make('number')->columnSpanFull()"],
        ['column_span_responsive', "TextEntry::make('number')->columnSpan(['default' => 1, 'md' => 2, 'xl' => 'full'])->columnStart(['md' => 2])->columnOrder(['default' => 2])"],
        ['id_key_meta', "TextEntry::make('number')->id('order-number')->key('k1')->meta(['x' => 1])"],
        ['disabled', "TextEntry::make('number')->disabled()"],
        ['hidden_entry_is_left_out', "[TextEntry::make('number')->hidden(), TextEntry::make('title')]", ['all' => true]],
        ['visible_closure_on_record', "[TextEntry::make('number')->visible(fn (Order \$record) => \$record->is_paid), TextEntry::make('title')->visible(fn (Order \$record) => ! \$record->is_paid)]", ['all' => true]],
        ['hidden_on_view_operation', "[TextEntry::make('number')->hiddenOn('view'), TextEntry::make('title')]", ['all' => true]],
        ['slots_text_and_action', "TextEntry::make('number')->aboveLabel('Above')->afterLabel(Action::make('copy')->label('Copy'))->belowContent(new HtmlString('<i>below</i>'), 'end')"],
        ['hint_action', "TextEntry::make('number')->hintAction(Action::make('refresh')->icon('refresh-cw'))"],
        ['expose_context', "TextEntry::make('number')->exposeContext(record: ['number', 'customer.name'], data: ['x' => 1])"],
        ['type_override', "TextEntry::make('number')->type('MyEntry')"],
        ['no_record_reads_raw_state', "TextEntry::make('name')", ['record' => 'none', 'rawState' => ['name' => 'From state']]],
        ['no_record_nested_raw_state', "TextEntry::make('a.b')", ['record' => 'none', 'rawState' => ['a' => ['b' => 'deep']]]],
        ['hidden_attribute_still_readable', "TextEntry::make('secret')"],
    ], ['Entry is abstract: cases use TextEntry (the smallest concrete entry) to show the shared Entry/Component keys.', 'methods include every Component method (labels, column spans, visibility, keys, ids, meta, extra attributes, slots, field actions); no other fixture folder lists them.']),

    'text-entry' => fn () => entry_fixture(Components\TextEntry::class, Components\Entry::class, [
        // Plain text, limits, affixes.
        ['plain', "TextEntry::make('title')"],
        ['limit', "TextEntry::make('title')->limit(10)"],
        ['limit_custom_end', "TextEntry::make('title')->limit(10, '...')"],
        ['limit_longer_than_state', "TextEntry::make('number')->limit(50)"],
        ['limit_multibyte', "TextEntry::make('x')->state('Zoë – naïve café ☕ déjà vu')->limit(8)"],
        ['words', "TextEntry::make('title')->words(3)"],
        ['words_custom_end', "TextEntry::make('title')->words(3, ' [more]')"],
        ['limit_closure', "TextEntry::make('title')->limit(fn (\$state) => strlen(\$state) > 20 ? 5 : null)"],
        ['prefix_suffix', "TextEntry::make('number')->prefix('#')->suffix(' (EUR)')"],
        ['prefix_closure_state', "TextEntry::make('number')->prefix(fn (\$state) => strlen(\$state).':')"],
        ['format_state_using', "TextEntry::make('number')->formatStateUsing(fn (string \$state) => strtolower(\$state))"],
        ['format_state_using_record', "TextEntry::make('number')->formatStateUsing(fn (\$state, Order \$record) => \$state.' for '.\$record->customer->name)"],
        ['format_state_using_returns_null', "TextEntry::make('number')->formatStateUsing(fn () => null)->placeholder('n/a')"],
        ['integer_state_becomes_string', "TextEntry::make('total_cents')"],
        ['float_state_becomes_string', "TextEntry::make('ratio')"],
        ['decimal_cast_state', "TextEntry::make('amount')"],
        ['bool_true_state_plain', "TextEntry::make('is_paid')"],
        ['bool_false_state_plain', "TextEntry::make('is_paid')", ['record' => 'empty']],
        ['empty_string_state_is_null', "TextEntry::make('x')->state('')->placeholder('—')"],
        ['zero_state_kept', "TextEntry::make('x')->state(0)"],
        ['placeholder', "TextEntry::make('title')->placeholder('No title')", ['record' => 'empty']],
        // Dates.
        ['datetime_cast_raw_carbon', "TextEntry::make('shipped_at')"],
        ['date_cast_raw_carbon', "TextEntry::make('ordered_on')"],
        ['immutable_datetime_raw', "TextEntry::make('paid_at')"],
        ['created_at_raw', "TextEntry::make('created_at')"],
        ['date_default_format', "TextEntry::make('shipped_at')->date()"],
        ['date_on_date_cast_shifts_to_panel_tz', "TextEntry::make('ordered_on')->date()"],
        ['date_custom_format', "TextEntry::make('shipped_at')->date('Y-m-d')"],
        ['date_explicit_timezone', "TextEntry::make('shipped_at')->date('Y-m-d H:i T', 'America/New_York')"],
        ['datetime_default', "TextEntry::make('shipped_at')->dateTime()"],
        ['datetime_custom', "TextEntry::make('shipped_at')->dateTime('d/m/Y H:i:s')"],
        ['datetime_then_timezone', "TextEntry::make('shipped_at')->dateTime()->timezone('Asia/Tokyo')"],
        ['timezone_closure', "TextEntry::make('shipped_at')->dateTime()->timezone(fn () => 'UTC')"],
        ['time_default', "TextEntry::make('shipped_at')->time()"],
        ['time_on_time_string', "TextEntry::make('cutoff')->time()"],
        ['date_on_plain_string', "TextEntry::make('x')->state('2026-01-15 08:00:00')->dateTime()"],
        ['date_on_unix_int', "TextEntry::make('x')->state(1767225600)->dateTime()"],
        ['date_on_unparsable_string_unchanged', "TextEntry::make('title')->date()"],
        ['date_on_null_placeholder', "TextEntry::make('shipped_at')->date()->placeholder('Not shipped')", ['record' => 'empty']],
        ['since_minutes', "TextEntry::make('paid_at')->since()"],
        ['since_months', "TextEntry::make('shipped_at')->since()"],
        ['since_future', "TextEntry::make('x')->state('2027-01-01 00:00:00')->since()"],
        ['since_locale_fr', "TextEntry::make('shipped_at')->since()", ['locale' => 'fr']],
        ['iso_date_default', "TextEntry::make('shipped_at')->isoDate()"],
        ['iso_datetime_default', "TextEntry::make('shipped_at')->isoDateTime()"],
        ['iso_time_default', "TextEntry::make('shipped_at')->isoTime()"],
        ['iso_custom', "TextEntry::make('shipped_at')->isoDate('dddd D MMMM YYYY')"],
        ['iso_datetime_locale_de', "TextEntry::make('shipped_at')->isoDateTime()", ['locale' => 'de']],
        ['iso_datetime_locale_ar', "TextEntry::make('shipped_at')->isoDateTime()", ['locale' => 'ar']],
        ['datetime_translated_locale_de', "TextEntry::make('shipped_at')->dateTime('l j F Y H:i')", ['locale' => 'de']],
        ['datetime_translated_locale_ar', "TextEntry::make('shipped_at')->dateTime()", ['locale' => 'ar']],
        ['date_tooltip', "TextEntry::make('shipped_at')->since()->dateTooltip()"],
        ['datetime_tooltip_custom', "TextEntry::make('shipped_at')->since()->dateTimeTooltip('Y-m-d H:i')"],
        ['time_tooltip', "TextEntry::make('shipped_at')->date()->timeTooltip()"],
        ['iso_datetime_tooltip', "TextEntry::make('shipped_at')->date()->isoDateTimeTooltip()"],
        ['since_tooltip', "TextEntry::make('shipped_at')->dateTime()->sinceTooltip()"],
        ['tooltip_wins_over_date_tooltip', "TextEntry::make('shipped_at')->date()->dateTooltip()->tooltip('Explicit')"],
        ['date_tooltip_on_null', "TextEntry::make('shipped_at')->dateTooltip()", ['record' => 'empty']],
        // Money.
        ['money_panel_currency', "TextEntry::make('amount')->money()"],
        ['money_eur', "TextEntry::make('amount')->money('EUR')"],
        ['money_lowercase_code', "TextEntry::make('amount')->money('eur')"],
        ['money_jpy_rounds', "TextEntry::make('amount')->money('JPY')"],
        ['money_bhd_three_decimals', "TextEntry::make('amount')->money('BHD')"],
        ['money_divide_by', "TextEntry::make('total_cents')->money('USD', divideBy: 100)"],
        ['money_minor_units_usd', "TextEntry::make('total_cents')->money('USD', inMinorUnits: true)"],
        ['money_minor_units_jpy', "TextEntry::make('total_cents')->money('JPY', inMinorUnits: true)"],
        ['money_minor_units_bhd', "TextEntry::make('total_cents')->money('BHD', inMinorUnits: true)"],
        ['money_locale_de', "TextEntry::make('amount')->money('EUR', locale: 'de')"],
        ['money_locale_fr', "TextEntry::make('amount')->money('EUR', locale: 'fr')"],
        ['money_locale_ar', "TextEntry::make('amount')->money('USD', locale: 'ar')"],
        ['money_locale_hi_in', "TextEntry::make('x')->state(12345678.9)->money('INR', locale: 'hi_IN')"],
        ['money_app_locale_de', "TextEntry::make('amount')->money('USD')", ['locale' => 'de']],
        ['money_decimal_places_zero', "TextEntry::make('amount')->money('USD', decimalPlaces: 0)"],
        ['money_decimal_places_three', "TextEntry::make('amount')->money('USD', decimalPlaces: 3)"],
        ['money_filament_positional_int_decimals', "TextEntry::make('total_cents')->money('USD', 100, null, 0)"],
        ['money_minor_units_with_decimal_places', "TextEntry::make('total_cents')->money('USD', inMinorUnits: true, decimalPlaces: 0)"],
        ['money_currency_closure_record', "TextEntry::make('amount')->money(fn (Order \$record) => \$record->currency)"],
        ['money_negative', "TextEntry::make('x')->state(-1234.5)->money('USD')"],
        ['money_negative_rounds_to_zero', "TextEntry::make('x')->state(-0.001)->money('USD')"],
        ['money_numeric_string', "TextEntry::make('x')->state('99.999')->money('USD')"],
        ['money_invalid_currency_throws', "TextEntry::make('amount')->money('US')", ['throws' => true]],
        ['money_non_numeric_unchanged', "TextEntry::make('number')->money('USD')"],
        ['money_locale_closure_nl', "TextEntry::make('amount')->money('EUR', locale: fn () => 'nl')"],
        // Numbers.
        ['numeric_default', "TextEntry::make('ratio')->numeric()"],
        ['numeric_large_default', "TextEntry::make('x')->state(1234567.891)->numeric()"],
        ['numeric_two_places', "TextEntry::make('x')->state(1234567.891)->numeric(2)"],
        ['numeric_zero_places', "TextEntry::make('x')->state(1234567.5)->numeric(0)"],
        ['numeric_fixed_places_pads', "TextEntry::make('x')->state(3)->numeric(2)"],
        ['numeric_max_places', "TextEntry::make('x')->state(3.10)->numeric(maxDecimalPlaces: 2)"],
        ['numeric_max_places_rounds', "TextEntry::make('ratio')->numeric(maxDecimalPlaces: 2)"],
        ['numeric_separators', "TextEntry::make('x')->state(1234567.891)->numeric(2, ',', '.')"],
        ['numeric_space_thousands', "TextEntry::make('x')->state(1234567.891)->numeric(decimalSeparator: ',', thousandsSeparator: ' ')"],
        ['numeric_separators_max_places_trims', "TextEntry::make('x')->state(12.5)->numeric(decimalSeparator: ',', maxDecimalPlaces: 3)"],
        ['numeric_separators_max_places_integer', "TextEntry::make('x')->state(12.0)->numeric(decimalSeparator: ',', maxDecimalPlaces: 3)"],
        ['numeric_locale_positional', "TextEntry::make('x')->state(1234567.891)->numeric(2, 'de')"],
        ['numeric_locale_named_ar', "TextEntry::make('x')->state(1234567.891)->numeric(locale: 'ar')"],
        ['numeric_locale_fr', "TextEntry::make('x')->state(1234567.891)->numeric(2, locale: 'fr')"],
        ['numeric_locale_hi_in', "TextEntry::make('x')->state(1234567.891)->numeric(locale: 'hi_IN')"],
        ['numeric_app_locale_de', "TextEntry::make('x')->state(1234567.891)->numeric()", ['locale' => 'de']],
        ['numeric_negative_zero', "TextEntry::make('x')->state(-0.0001)->numeric(2)"],
        ['numeric_non_numeric_unchanged', "TextEntry::make('number')->numeric()"],
        ['numeric_with_suffix', "TextEntry::make('ratio')->numeric(1)->suffix(' %')"],
        // Booleans.
        ['boolean_true', "TextEntry::make('is_paid')->boolean()"],
        ['boolean_false', "TextEntry::make('is_paid')->boolean()", ['record' => 'empty']],
        ['boolean_string_state', "TextEntry::make('number')->boolean()"],
        // HTML / markdown.
        ['html_sanitised', "TextEntry::make('notes')->html()"],
        ['html_unsanitised', "TextEntry::make('notes')->html(sanitize: false)"],
        ['plain_text_not_sanitised', "TextEntry::make('notes')"],
        ['markdown', "TextEntry::make('notes')->markdown()"],
        ['markdown_prose', "TextEntry::make('notes')->markdown()->prose()"],
        ['markdown_prefix_escaped', "TextEntry::make('number')->markdown()->prefix('<b>')->suffix(' & co')"],
        ['html_prefix_sanitised_together', "TextEntry::make('number')->html()->prefix('<em>')->suffix('</em><script>x</script>')"],
        ['html_htmlable_from_format_trusted', "TextEntry::make('number')->html()->formatStateUsing(fn (\$state) => new HtmlString('<b onclick=\"x()\">'.\$state.'</b>'))"],
        ['htmlable_without_html_flag', "TextEntry::make('number')->formatStateUsing(fn (\$state) => new HtmlString('<b>'.\$state.'</b>'))"],
        ['markdown_wins_over_html', "TextEntry::make('notes')->html()->markdown()"],
        ['markdown_limit_before_render', "TextEntry::make('notes')->markdown()->limit(20)"],
        ['html_false_closure', "TextEntry::make('notes')->html(fn () => false)"],
        // Lists.
        ['list_json_array', "TextEntry::make('tags_list')"],
        ['list_line_breaks', "TextEntry::make('tags_list')->listWithLineBreaks()"],
        ['list_bulleted', "TextEntry::make('tags_list')->bulleted()"],
        ['list_limit', "TextEntry::make('tags_list')->limitList(2)"],
        ['list_limit_not_exceeded', "TextEntry::make('tags_list')->limitList(10)"],
        ['list_limit_expandable', "TextEntry::make('tags_list')->limitList(2)->expandableLimitedList()"],
        ['list_expandable_without_limit', "TextEntry::make('tags_list')->expandableLimitedList()"],
        ['list_item_formatting', "TextEntry::make('tags_list')->formatStateUsing(fn (\$state) => ucfirst(\$state))->limit(3)"],
        ['list_separator_string', "TextEntry::make('x')->state('red, green,,blue ')->separator(',')"],
        ['list_separator_custom', "TextEntry::make('x')->state('a|b')->separator('|')->badge()"],
        ['list_nulls_and_blanks_dropped', "TextEntry::make('x')->state(['a', null, '', 'b', 0])"],
        ['list_empty_array', "TextEntry::make('x')->state([])->placeholder('none')"],
        ['list_nested_array_state', "TextEntry::make('meta')"],
        ['list_collection_state', "TextEntry::make('options')"],
        ['list_numbers_money', "TextEntry::make('x')->state([1, 2.5, 1000])->money('USD')"],
        ['list_locale_more_label', "TextEntry::make('tags_list')->limitList(1)", ['locale' => 'de']],
        // Relationships.
        ['belongs_to_attribute', "TextEntry::make('customer.name')"],
        ['has_one_through_relation', "TextEntry::make('customer.profile.twitter')"],
        ['belongs_to_missing', "TextEntry::make('customer.name')->placeholder('Guest')", ['record' => 'empty']],
        ['belongs_to_many_list', "TextEntry::make('tags.name')"],
        ['has_many_list_money_minor', "TextEntry::make('items.price_cents')->money('USD', inMinorUnits: true)"],
        ['relationship_list_badge_color_per_item', "TextEntry::make('tags.name')->badge()->color(fn (Tag \$relatedRecord) => \$relatedRecord->color)"],
        ['relationship_list_color_same_for_all', "TextEntry::make('tags.name')->badge()->color(fn () => 'primary')"],
        ['relationship_list_icon_per_item', "TextEntry::make('tags.name')->icon(fn (\$state) => \$state === 'go' ? 'zap' : 'tag')"],
        ['relationship_list_url_per_item', "TextEntry::make('tags.name')->url(fn (Tag \$relatedRecord) => '/tags/'.\$relatedRecord->id)"],
        ['relationship_list_url_unsafe_item', "TextEntry::make('tags.name')->url(fn (\$state) => \$state === 'php' ? 'javascript:x' : '/t/'.\$state)"],
        ['relationship_list_url_same_for_all', "TextEntry::make('tags.name')->url(fn () => '/tags')"],
        ['relationship_list_format_related_record', "TextEntry::make('tags.name')->formatStateUsing(fn (\$state, Tag \$relatedRecord) => \$relatedRecord->id.':'.\$state)"],
        ['relationship_list_limit_list', "TextEntry::make('tags.name')->limitList(1)->expandableLimitedList()"],
        ['relationship_list_with_get_state_using_not_per_item', "TextEntry::make('tags.name')->state(['x', 'y'])->color(fn (\$state) => is_array(\$state) ? 'info' : 'gray')"],
        // Aggregates.
        ['counts', "TextEntry::make('tags_count')->counts('tags')"],
        ['counts_constrained', "TextEntry::make('tags_count')->counts(['tags' => fn (\$query) => \$query->where('name', '!=', 'go')])"],
        ['exists', "TextEntry::make('tags_exists')->exists('tags')->boolean()"],
        ['sum', "TextEntry::make('items_sum_qty')->sum('items', 'qty')"],
        ['avg', "TextEntry::make('items_avg_price_cents')->avg('items', 'price_cents')->numeric(2)"],
        ['max_money', "TextEntry::make('items_max_price_cents')->max('items', 'price_cents')->money('USD', inMinorUnits: true)"],
        ['min', "TextEntry::make('items_min_qty')->min('items', 'qty')"],
        // Enums.
        ['enum_cast_label_color_icon', "TextEntry::make('status')"],
        ['enum_cast_badge', "TextEntry::make('status')->badge()"],
        ['enum_color_override', "TextEntry::make('status')->badge()->color('danger')->icon('flag')"],
        ['enum_int_backed_headline_label', "TextEntry::make('priority')"],
        ['enum_option_on_raw_string', "TextEntry::make('size')->enum(Size::class)"],
        ['enum_option_backed_string_value', "TextEntry::make('x')->state('published')->enum(Status::class)"],
        ['enum_option_unknown_value', "TextEntry::make('x')->state('archived')->enum(Status::class)"],
        ['enum_list_mixed_colors', "TextEntry::make('x')->state(['draft', 'published'])->enum(Status::class)->badge()"],
        ['enum_list_same_color', "TextEntry::make('x')->state([Status::Draft, Status::Draft])->badge()"],
        ['enum_case_state_format_using', "TextEntry::make('status')->formatStateUsing(fn (Status \$state) => \$state->name)"],
        // Text style.
        ['badge_color_string', "TextEntry::make('number')->badge()->color('success')"],
        ['color_enum', "TextEntry::make('number')->color(Color::Danger)"],
        ['color_closure_state', "TextEntry::make('is_paid')->color(fn (bool \$state) => \$state ? 'success' : 'danger')"],
        ['icon_and_position', "TextEntry::make('number')->icon('hash')->iconPosition(IconPosition::After)->iconColor('primary')"],
        ['icon_default_position', "TextEntry::make('number')->icon('hash')"],
        ['size_weight_font_clamp', "TextEntry::make('title')->size('lg')->weight('bold')->fontFamily('mono')->lineClamp(2)->wrap()"],
        ['copyable', "TextEntry::make('number')->copyable()"],
        ['copyable_message_duration', "TextEntry::make('number')->copyable(message: 'Copied!', duration: 2000)"],
        ['copy_message_methods', "TextEntry::make('number')->copyable()->copyMessage('Done')->copyMessageDuration(500)"],
        ['copyable_false', "TextEntry::make('number')->copyable(false)"],
        ['prose_without_html', "TextEntry::make('number')->prose()"],
    ]),

    'icon-entry' => fn () => entry_fixture(Components\IconEntry::class, Components\Entry::class, [
        ['boolean_true', "IconEntry::make('is_paid')->boolean()"],
        ['boolean_false', "IconEntry::make('is_paid')->boolean()", ['record' => 'empty']],
        ['boolean_null_state', "IconEntry::make('title')->boolean()", ['record' => 'empty']],
        ['boolean_truthy_string', "IconEntry::make('number')->boolean()"],
        ['boolean_custom_icons_colors', "IconEntry::make('is_paid')->boolean()->trueIcon('thumbs-up')->trueColor('info')->falseIcon('thumbs-down')->falseColor('gray')"],
        ['boolean_custom_false', "IconEntry::make('is_paid')->boolean()->falseIcon('thumbs-down')->falseColor('gray')", ['record' => 'empty']],
        ['state_names_icon', "IconEntry::make('x')->state('mail')"],
        ['state_icon_alias_resolved', "IconEntry::make('x')->state('app::paid')", ['setup' => "\\AlfaSix\\Alfakit\\Support\\Icons::register(['app::paid' => 'badge-check'])"]],
        ['explicit_icon_and_color', "IconEntry::make('number')->icon('hash')->color('primary')"],
        ['icon_closure_state', "IconEntry::make('is_paid')->icon(fn (bool \$state) => \$state ? 'check' : 'x')"],
        ['enum_cast_icon_color', "IconEntry::make('status')"],
        ['enum_option_on_string', "IconEntry::make('x')->state('draft')->enum(Status::class)"],
        ['enum_without_icon_contract', "IconEntry::make('priority')"],
        ['icon_overrides_enum', "IconEntry::make('status')->icon('star')"],
        ['size_string', "IconEntry::make('is_paid')->boolean()->size('lg')"],
        ['size_enum', "IconEntry::make('is_paid')->boolean()->size(\\AlfaSix\\Alfakit\\Support\\Enums\\Size::ExtraLarge)"],
        ['array_state_not_boolean', "IconEntry::make('tags_list')"],
        ['placeholder_null', "IconEntry::make('title')->placeholder('—')", ['record' => 'empty']],
        ['tooltip_url', "IconEntry::make('is_paid')->boolean()->tooltip('Paid')->url('/orders/1')"],
    ]),

    'image-entry' => fn () => entry_fixture(Components\ImageEntry::class, Components\Entry::class, [
        ['array_public_disk', "ImageEntry::make('images')"],
        ['single_path', "ImageEntry::make('x')->state('avatars/ada.png')"],
        ['absolute_url_kept', "ImageEntry::make('website')"],
        ['empty_state', "ImageEntry::make('images')", ['record' => 'empty']],
        ['default_image_url', "ImageEntry::make('images')->defaultImageUrl('/img/placeholder.png')", ['record' => 'empty']],
        ['default_image_url_closure', "ImageEntry::make('images')->defaultImageUrl(fn (Order \$record) => '/img/'.\$record->number.'.png')", ['record' => 'empty']],
        ['check_file_existence_falls_back', "ImageEntry::make('images')->checkFileExistence()->defaultImageUrl('/img/missing.png')"],
        ['private_disk_temporary_url', "ImageEntry::make('x')->state('secret/a.png')->disk('private')"],
        ['visibility_private_on_public_disk', "ImageEntry::make('x')->state('a.png')->visibility('private')"],
        ['visibility_public_on_private_disk', "ImageEntry::make('x')->state('a.png')->disk('private')->visibility('public')"],
        ['circular_square', "ImageEntry::make('images')->circular()->square()"],
        ['size_height_width', "ImageEntry::make('images')->size(40)->height('3rem')->width(120)"],
        ['filament_size_aliases', "ImageEntry::make('images')->imageSize('2rem')->imageHeight(30)->imageWidth('4rem')"],
        ['stacked_limit', "ImageEntry::make('images')->stacked()->limit(2)"],
        ['limited_remaining_text', "ImageEntry::make('images')->stacked()->limit(1)->limitedRemainingText()"],
        ['limited_remaining_text_size', "ImageEntry::make('images')->limit(1)->limitedRemainingText(true, 'md')"],
        ['limited_remaining_text_hidden', "ImageEntry::make('images')->limit(1)->limitedRemainingText(false)"],
        ['ring_overlap_clamped', "ImageEntry::make('images')->stacked()->ring(3)->overlap(12)"],
        ['ring_negative_clamped', "ImageEntry::make('images')->ring(-2)"],
        ['alt_string', "ImageEntry::make('images')->alt('Product photo')"],
        ['alt_closure_per_image', "ImageEntry::make('images')->alt(fn (?string \$state) => 'Photo '.basename((string) \$state))"],
        ['alt_closure_same_for_all', "ImageEntry::make('images')->alt(fn () => 'Same')"],
        ['alt_closure_default_image', "ImageEntry::make('images')->defaultImageUrl('/p.png')->alt(fn (?string \$state) => \$state ?? 'placeholder')", ['record' => 'empty']],
        ['extra_img_attributes', "ImageEntry::make('images')->extraImgAttributes(['loading' => 'lazy'])->extraImgAttributes(['class' => 'rounded'], merge: true)"],
        ['collection_state', "ImageEntry::make('x')->state(collect(['a.png', '', null, 'b.png']))"],
    ]),

    'color-entry' => fn () => entry_fixture(Components\ColorEntry::class, Components\Entry::class, [
        ['hex', "ColorEntry::make('color')"],
        ['null_state', "ColorEntry::make('color')->placeholder('—')", ['record' => 'empty']],
        ['rgb_space_syntax', "ColorEntry::make('x')->state('rgb(255 136 0 / 50%)')"],
        ['oklch', "ColorEntry::make('x')->state('oklch(70% 0.1 200)')"],
        ['hsl_commas', "ColorEntry::make('x')->state(' hsl(30, 100%, 50%) ')"],
        ['named_color', "ColorEntry::make('x')->state('rebeccapurple')"],
        ['url_rejected', "ColorEntry::make('x')->state('url(https://evil.test/x.png)')"],
        ['var_rejected', "ColorEntry::make('x')->state('var(--brand)')"],
        ['injection_rejected', "ColorEntry::make('x')->state('red; background: url(x)')"],
        ['hex_bad_length_rejected', "ColorEntry::make('x')->state('#12345')"],
        ['array_filters_unsafe', "ColorEntry::make('x')->state(['#fff', 'url(x)', 'blue', 12])"],
        ['non_string_rejected', "ColorEntry::make('x')->state(42)"],
        ['copyable_and_text_styles', "ColorEntry::make('color')->copyable()->copyMessage('Copied')->copyMessageDuration(800)->size('sm')"],
    ]),

    'key-value-entry' => fn () => entry_fixture(Components\KeyValueEntry::class, Components\Entry::class, [
        ['array_cast', "KeyValueEntry::make('meta')"],
        ['collection_cast', "KeyValueEntry::make('options')"],
        ['null_becomes_empty_array', "KeyValueEntry::make('meta')", ['record' => 'empty']],
        ['scalar_becomes_empty_array', "KeyValueEntry::make('number')"],
        ['list_state', "KeyValueEntry::make('tags_list')"],
        ['labels', "KeyValueEntry::make('meta')->keyLabel('Property')->valueLabel('Setting')"],
        ['default_labels_locale_de', "KeyValueEntry::make('meta')", ['locale' => 'de']],
        ['default_labels_locale_ar', "KeyValueEntry::make('meta')", ['locale' => 'ar']],
    ]),

    'repeatable-entry' => fn () => entry_fixture(Components\RepeatableEntry::class, Components\Entry::class, [
        ['has_many_models', "RepeatableEntry::make('items')->schema([TextEntry::make('name'), TextEntry::make('price_cents')->money('USD', inMinorUnits: true), TextEntry::make('qty')])"],
        ['state_closure_per_item_record', "RepeatableEntry::make('items')->schema([TextEntry::make('line')->state(fn (\$record) => \$record->qty.' × '.\$record->name), TextEntry::make('order.number')])"],
        ['not_contained_grid_int', "RepeatableEntry::make('items')->schema([TextEntry::make('name')])->contained(false)->grid(3)"],
        ['grid_array', "RepeatableEntry::make('items')->schema([TextEntry::make('name')])->grid(['default' => 1, 'md' => 2])"],
        ['columns_explicit', "RepeatableEntry::make('items')->schema([TextEntry::make('name'), TextEntry::make('qty')])->columns(3)"],
        ['table_layout', "RepeatableEntry::make('items')->schema([TextEntry::make('name'), TextEntry::make('qty')->alignEnd()])->table([TableColumn::make('Product'), TableColumn::make('Qty')->alignment('end')->width('6rem')])"],
        ['json_list_of_scalars', "RepeatableEntry::make('tags_list')->schema([TextEntry::make('value')->badge()])"],
        ['json_list_of_objects', "RepeatableEntry::make('lines')->state([['sku' => 'A', 'qty' => 1], ['sku' => 'B', 'qty' => 2]])->schema([TextEntry::make('sku'), TextEntry::make('qty')->numeric(2)])"],
        ['belongs_to_many', "RepeatableEntry::make('tags')->schema([TextEntry::make('name'), TextEntry::make('id')])"],
        ['empty_relationship', "RepeatableEntry::make('items')->schema([TextEntry::make('name')])", ['record' => 'empty']],
        ['null_json', "RepeatableEntry::make('tags_list')->schema([TextEntry::make('value')])", ['record' => 'empty']],
        ['nested_repeatable', "RepeatableEntry::make('lines')->state([['sku' => 'A', 'parts' => [['n' => 'x'], ['n' => 'y']]]])->schema([TextEntry::make('sku'), RepeatableEntry::make('parts')->schema([TextEntry::make('n')])])"],
        ['hidden_child', "RepeatableEntry::make('items')->schema([TextEntry::make('name'), TextEntry::make('qty')->hidden(fn (\$record) => \$record->qty > 5)])"],
        ['typed_item_closure_throws_template_pass', "RepeatableEntry::make('items')->schema([TextEntry::make('line')->state(fn (OrderItem \$record) => \$record->name)])", ['throws' => true]],
        ['label_and_placeholder', "RepeatableEntry::make('items')->label('Lines')->schema([TextEntry::make('name')])->placeholder('No lines')", ['record' => 'empty']],
    ]),

    'code-entry' => fn () => entry_fixture(Components\CodeEntry::class, Components\Entry::class, [
        ['json_cast_array_pretty', "CodeEntry::make('payload')"],
        ['array_cast_unicode_and_slashes', "CodeEntry::make('meta')"],
        ['collection_state', "CodeEntry::make('options')"],
        ['json_flags_compact', "CodeEntry::make('payload')->jsonFlags(0)"],
        ['string_state_no_grammar', "CodeEntry::make('notes')"],
        ['grammar_string_lowercased', "CodeEntry::make('notes')->grammar('PHP')"],
        ['grammar_enum', "CodeEntry::make('notes')->grammar(\\AlfaSix\\Alfakit\\Forms\\Components\\CodeEditor\\Enums\\Language::Markdown)"],
        ['explicit_grammar_on_array', "CodeEntry::make('payload')->grammar('yaml')"],
        ['themes', "CodeEntry::make('payload')->lightTheme('github-light')->darkTheme('github-dark')"],
        ['copyable', "CodeEntry::make('payload')->copyable()->copyMessage('Copied JSON')->copyMessageDuration(1200)"],
        ['null_state', "CodeEntry::make('payload')", ['record' => 'empty']],
        ['backed_enum_state', "CodeEntry::make('status')"],
        ['int_state', "CodeEntry::make('total_cents')"],
        ['empty_array_state', "CodeEntry::make('x')->state([])"],
    ]),

    'view-entry' => fn () => entry_fixture(Components\ViewEntry::class, Components\Entry::class, [
        ['view_and_data', "ViewEntry::make('items')->view('OrderTimeline')->viewData(['compact' => true])"],
        ['component_and_props_aliases', "ViewEntry::make('number')->component('Badge')->props(fn (Order \$record, \$state) => ['state' => \$state, 'paid' => \$record->is_paid])"],
        ['no_view_no_props', "ViewEntry::make('number')"],
        ['empty_props_omitted', "ViewEntry::make('number')->view('X')->viewData([])"],
        ['array_state_passthrough', "ViewEntry::make('meta')->view('MetaView')"],
        ['model_collection_state', "ViewEntry::make('tags')->view('Tags')"],
        ['carbon_state', "ViewEntry::make('shipped_at')->view('When')"],
    ]),
];

fx_main(__FILE__, $builders, $argv);
