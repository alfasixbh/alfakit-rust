<?php

/**
 * Regenerates the form-field and schema-layout golden fixtures from the PHP AlfaKit
 * package, in process, inside the package's own Testbench test case (same container,
 * config, fixture models and migrations as `composer test`).
 *
 *     php generate.php                       # alfakit checkout next to alfakit-rust
 *     ALFAKIT_PATH=/path/to/alfakit php generate.php
 *
 * Writes <Class>.json next to this script. Nothing is written in the alfakit checkout
 * (Testbench boots from a temporary copy of its skeleton; the database is SQLite in memory).
 */

declare(strict_types=1);

error_reporting(E_ALL);

$alfakit = getenv('ALFAKIT_PATH') ?: dirname(__DIR__, 6).'/alfakit';
$out = getenv('FIXTURES_OUT') ?: __DIR__;

if (! is_file($alfakit.'/vendor/autoload.php')) {
    fwrite(STDERR, "AlfaKit checkout not found at {$alfakit} (set ALFAKIT_PATH)\n");
    exit(1);
}

require $alfakit.'/vendor/autoload.php';

final class FixtureHarness extends AlfaSix\Alfakit\Tests\TestCase
{
    public function boot(): void
    {
        $this->setUp();
    }
}

(new FixtureHarness('fixtures'))->boot();

// The imports every case's `php` is evaluated with.
const PRELUDE = <<<'PHP'
use AlfaSix\Alfakit\Actions\Action;
use AlfaSix\Alfakit\Forms\Components\{Builder, Checkbox, CheckboxList, CodeEditor, ColorPicker, DatePicker, DateTimePicker, FileUpload, Hidden, IconPicker, KeyValue, MarkdownEditor, ModalTableSelect, MoneyInput, MorphToSelect, OneTimeCodeInput, Radio, Repeater, RichEditor, Select, Slider, TagsInput, TextInput, Textarea, TimePicker, Toggle, ToggleButtons};
use AlfaSix\Alfakit\Forms\Components\Builder\Block;
use AlfaSix\Alfakit\Forms\Components\CodeEditor\Enums\Language;
use AlfaSix\Alfakit\Forms\Components\MorphToSelect\Type;
use AlfaSix\Alfakit\Forms\Components\Repeater\TableColumn;
use AlfaSix\Alfakit\Forms\Components\RichEditor\{MentionProvider, ToolbarButtonGroup};
use AlfaSix\Alfakit\Tests\Fixtures\FormsB\Blocks\HeroBlock;
use AlfaSix\Alfakit\Tests\Fixtures\RichContent\HighlightPlugin;
use AlfaSix\Alfakit\Forms\Components\Slider\Enums\{Behavior, PipsMode};
use AlfaSix\Alfakit\Schemas\Components\{Actions, Callout, EmbeddedRelationManagers, EmbeddedSchema, EmbeddedTable, EmptyState, Fieldset, Flex, FusedGroup, Grid, Group, Html, Icon, Image, Placeholder, Section, Split, Tabs, Text, UnorderedList, View, Wizard};
use AlfaSix\Alfakit\Schemas\Components\Tabs\Tab;
use AlfaSix\Alfakit\Schemas\Components\Wizard\Step;
use AlfaSix\Alfakit\Schemas\Components\Utilities\{Get, Set};
use AlfaSix\Alfakit\Support\Enums\{Alignment, IconPosition, Size, VerticalAlignment, Width};
use AlfaSix\Alfakit\Tables\Table;
use AlfaSix\Alfakit\Tables\Columns\TextColumn;
use AlfaSix\Alfakit\Tests\Fixtures\Models\{Category, Comment, Post, Tag, User};
use AlfaSix\Alfakit\Tests\Fixtures\FormsMorph\{Note, Product, Tables};
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\Storage;
use Illuminate\Support\HtmlString;
PHP;

/** Methods that change the item state at runtime (actions, tests), not the configuration. */
const RUNTIME_METHODS = ['addItem', 'addBlock', 'addRow', 'deleteItem', 'deleteRow', 'cloneItem', 'moveItem', 'reorderItems', 'reorderRows', 'updateItems', 'setItemStateAt', 'state'];

/**
 * JSON effects the reflection probe cannot observe with synthetic arguments:
 * [method => [[keys], condition]], per fixture name ('*' for all).
 */
const CONDITIONAL = [
    '*' => [
        'label' => [['label'], 'components whose type shows a label (Text, Html, Icon... never send one)'],
        'hiddenLabel' => [['label'], 'removes label'],
        'schema' => [['schema'], 'children'],
        'components' => [['schema'], 'children'],
        'hintAction' => [['hintActions'], 'an Action'], 'hintActions' => [['hintActions'], 'Actions'],
        'prefixAction' => [['prefixActions'], 'an Action'], 'prefixActions' => [['prefixActions'], 'Actions'],
        'suffixAction' => [['suffixActions'], 'an Action'], 'suffixActions' => [['suffixActions'], 'Actions'],
        'markAsRequired' => [['required'], 'markAsRequired(false) on a required() field drops `required` (the asterisk); default true'],
        'deferLoading' => [['schema', 'deferred', 'deferredPaths'], 'only while DeferredLoading renders placeholders (first page render)'],
        'rootHeadingLevel' => [['schema.*.headingLevel'], 'heading level of nested Sections'],
    ],
    'Block' => [
        'preview' => [['items.*.preview'], 'Builder::blockPreviews() and an item of this block'],
        'previewComponent' => [['blocks.*.previewComponent', 'items.*.previewComponent'], 'Builder::blockPreviews()'],
    ],
    'Builder' => [
        'blockSearchDebounce' => [['blockSearchDebounce'], 'searchable()'], 'searchDebounce' => [['blockSearchDebounce'], 'searchable()'],
        'searchPrompt' => [['blockSearchPrompt'], 'searchable()'], 'noSearchResultsMessage' => [['blockNoSearchResultsMessage'], 'searchable()'],
        'extraItemActions' => [['items.*.actions'], 'items'],
        'cloneAction' => [['itemActions.clone', 'items.*.itemActions'], 'cloneable()'], 'collapseAction' => [['itemActions'], 'collapsible()'],
        'expandAction' => [['itemActions'], 'collapsible()'], 'collapseAllAction' => [['itemActions'], 'collapsible()'], 'expandAllAction' => [['itemActions'], 'collapsible()'],
    ],
    'Repeater' => [
        'simple' => [['simple', 'template', 'items'], 'a Field'], 'table' => [['table'], 'TableColumn list'], 'compact' => [['compact'], 'table()'],
        'extraItemActions' => [['items.*.actions'], 'items'],
        'cloneAction' => [['itemActions.clone', 'items.*.itemActions'], 'cloneable()'], 'collapseAction' => [['itemActions'], 'collapsible()'],
        'expandAction' => [['itemActions'], 'collapsible()'], 'collapseAllAction' => [['itemActions'], 'collapsible()'], 'expandAllAction' => [['itemActions'], 'collapsible()'],
    ],
    'CheckboxList' => [
        'selectAllAction' => [['selectAllAction'], 'bulkToggleable(); closure receiving the Action'], 'deselectAllAction' => [['deselectAllAction'], 'bulkToggleable(); closure receiving the Action'],
        'disableOptionWhen' => [['options.*.disabled'], 'options'], 'gridDirection' => [['gridDirection'], 'columns()/gridColumns()'],
        'getOptionLabelFromRecordUsing' => [['options'], 'relationship()'], 'getOptionDescriptionFromRecordUsing' => [['options.*.description'], 'relationship()'],
    ],
    'Radio' => ['disableOptionWhen' => [['options.*.disabled'], 'options']],
    'ToggleButtons' => ['disableOptionWhen' => [['options.*.disabled'], 'options'], 'gridDirection' => [['gridDirection'], 'columns()/gridColumns()']],
    'Select' => [
        'disableOptionWhen' => [['options.*.disabled'], 'options'], 'preload' => [['options'], 'relationship() + searchable()'],
        'getSearchResultsUsing' => [['options', 'searchable'], 'makes the select remote-searchable'], 'getOptionLabelUsing' => [['selectedLabels'], 'searchable() with a value'],
        'getOptionLabelsUsing' => [['selectedLabels'], 'multiple() searchable() with values'], 'getOptionLabelFromRecordUsing' => [['options', 'selectedLabels'], 'relationship()'],
        'createOptionForm' => [['suffixActions'], 'adds the createOption action'], 'editOptionForm' => [['suffixActions'], 'adds the editOption action (with a selected record)'],
        'createOptionAction' => [['suffixActions.*'], 'createOptionForm()'], 'editOptionAction' => [['suffixActions.*'], 'editOptionForm()'],
        'createOptionModalHeading' => [['suffixActions.*'], 'createOptionForm() (modal content is fetched)'], 'editOptionModalHeading' => [['suffixActions.*'], 'editOptionForm()'],
        'reorderable' => [['reorderable'], 'multiple()'], 'searchDebounce' => [['searchDebounce'], 'searchable()'],
    ],
    'ModalTableSelect' => [
        'selectAction' => [['selectActionLabel', 'selectActionIcon'], 'closure receiving the Action'], 'recordTitleAttribute' => [['selectedLabels'], 'a value'],
        'getOptionLabelUsing' => [['selectedLabels'], 'a value'], 'getOptionLabelsUsing' => [['selectedLabels'], 'multiple() with values'], 'getOptionLabelFromRecordUsing' => [['selectedLabels'], 'a value'],
    ],
    'MorphToSelect' => [
        'searchable' => [['schema.1.searchable', 'schema.1.options'], 'a type chosen'], 'preload' => [['schema.1.options'], 'a type chosen and searchable()'],
        'modifyTypeSelectUsing' => [['schema.0'], 'closure receiving the Select'], 'modifyKeySelectUsing' => [['schema.1'], 'closure receiving the Select'],
    ],
    'FileUpload' => [
        'imageAspectRatio' => [['imageAspectRatio'], 'image()'], 'panelAspectRatio' => [['panelAspectRatio'], "a valid 'w:h' ratio"],
        'removeUploadedFileButtonPosition' => [['positions'], "'left'|'right'|..."], 'uploadProgressIndicatorPosition' => [['positions'], "'left'|'right'|..."],
        'loadingIndicatorPosition' => [['positions'], "'left'|'right'|..."], 'uploadButtonPosition' => [['positions'], "'left'|'center'|'right'|..."],
        'imageEditorViewportWidth' => [['imageEditor'], 'imageEditor()'], 'imageEditorViewportHeight' => [['imageEditor'], 'imageEditor()'],
        'getOpenableFileUrlUsing' => [['files.*.openUrl'], 'stored files'], 'getDownloadableFileUrlUsing' => [['files.*.downloadUrl'], 'stored files'],
        'storeFileNamesIn' => [['files.*.name'], 'stored files'], 'disk' => [['files.*.url'], 'stored files'],
        'visibility' => [['files.*.url'], 'stored files (temporary URLs on private disks)'], 'fetchFileInformation' => [['files.*.size', 'files.*.missing'], 'stored files'],
        'orientImagesFromExif' => [['orientImagesFromExif'], 'only when the server cannot orient (no GD/exif)'],
    ],
    'Flex' => ['from' => [['from'], "a breakpoint name ('sm'..'2xl')"]],
    'Split' => ['from' => [['from'], "a breakpoint name ('sm'..'2xl')"]],
    'IconPicker' => ['previewSize' => [['previewSize'], "'sm'|'md'|'lg'"]],
    'KeyValue' => ['reorderAction' => [['itemActions.reorder'], 'reorderable()']],
    'MoneyInput' => ['currency' => [['currency', 'decimals'], 'an ISO 4217 code']],
    'RichEditor' => [
        'disableToolbarButtons' => [['toolbarButtons'], 'button names'], 'floatingToolbars' => [['floatingToolbars'], "['node' => [buttons]]"],
        'textColors' => [['textColors'], "a 'textColor' toolbar button"], 'customTextColors' => [['customTextColors'], "a 'textColor' toolbar button"],
        'customBlocks' => [['customBlocks', 'toolbarButtons'], 'RichContentCustomBlock classes'], 'mentions' => [['mentions'], 'MentionProvider list'],
        'mergeTagLabels' => [['mergeTags'], 'mergeTags()'], 'plugins' => [['toolbarButtons'], 'RichContentPlugin list'],
    ],
    'MarkdownEditor' => [
        'disableToolbarButtons' => [['toolbarButtons'], 'button names'], 'textColors' => [['textColors'], "a 'textColor' toolbar button"],
        'mergeTagLabels' => [['mergeTags'], 'mergeTags()'],
    ],
    'Section' => ['headerActions' => [['headerActions'], 'Actions'], 'footerActions' => [['footerActions'], 'Actions']],
    'Callout' => ['actions' => [['actions'], 'Actions']],
    'EmptyState' => ['actions' => [['actions'], 'Actions']],
    'Slider' => [
        'nonLinearPoints' => [['nonLinearPoints'], "['50%' => value]"], 'pipsValues' => [['pipList'], 'pips()'], 'steppedPips' => [['pipList'], 'pips()'],
        'range' => [['min', 'max'], 'min < max'],
    ],
    'Tab' => ['iconPosition' => [['iconPosition'], 'an icon (other components do not serialise iconPosition)'], 'deferBadge' => [['badgeDeferred'], 'a badge, while DeferredLoading renders placeholders']],
    'Tabs' => ['tabs' => [['schema'], 'Tab list']],
    'Wizard' => ['steps' => [['schema'], 'Step list'], 'submitAction' => [['submitAction', 'submitActionHtml'], 'an Action or Htmlable']],
];

const FROZEN_NOW = '2026-01-15 10:00:00';
const JSON_FLAGS = JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;

use AlfaSix\Alfakit\Forms\Components\Field;
use AlfaSix\Alfakit\Schemas\Components\Component;
use AlfaSix\Alfakit\Schemas\Schema;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\Relation;
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\Crypt;
use Illuminate\Support\Facades\DB;

function evaluatePhp(string $code, array $vars = []): mixed
{
    extract($vars);

    return eval(PRELUDE."\n".$code);
}

/**
 * Runs $callback inside a transaction rolled back afterwards, with time frozen and
 * global state reset, so every case starts from the same empty database.
 */
function isolated(Closure $callback): mixed
{
    DB::beginTransaction();
    Carbon::setTestNow(FROZEN_NOW);
    Relation::$morphMap = [];
    alfakit()->setCurrentPanel(null);

    try {
        return $callback();
    } finally {
        DB::rollBack();
        Carbon::setTestNow();
        Relation::$morphMap = [];
    }
}

/**
 * Laravel-encrypted strings (base64 JSON with iv/value/mac) become "<encrypted>"; the
 * decrypted payloads are returned by path so the port can check what it must encrypt.
 *
 * @param  array<string, mixed>  $found
 */
function normalise(mixed $value, string $path, array &$found): mixed
{
    if (is_array($value)) {
        foreach ($value as $key => $item) {
            $value[$key] = normalise($item, $path === '' ? (string) $key : "{$path}.{$key}", $found);
        }

        return $value;
    }

    if (is_string($value) && strlen($value) > 40 && ($decoded = base64_decode($value, true)) !== false
        && is_array($json = json_decode($decoded, true)) && isset($json['iv'], $json['value'], $json['mac'])) {
        try {
            $plain = Crypt::decryptString($value);
            $payload = json_decode($plain, true) ?? (@unserialize($plain) !== false ? unserialize($plain) : $plain);
        } catch (Throwable) {
            $payload = null;
        }
        // Upload policies carry the uploader (session or user) and an absolute expiry.
        if (is_array($payload) && isset($payload['exp']) && is_int($payload['exp'])) {
            $payload['exp'] = abs($payload['exp'] - time() - 43200) <= 60 ? '<unix time + 43200>' : '<unix time + '.($payload['exp'] - time()).'>';
        }

        if (is_array($payload) && is_string($payload['owner'] ?? null)) {
            $payload['owner'] = preg_replace('/^session:.+$/', 'session:<session id>', $payload['owner']);
        }

        $found[$path] = $payload;

        return '<encrypted>';
    }

    return $value;
}

/**
 * Builds the case and returns [json of the first component, the schema].
 *
 * @param  array<string, mixed>  $case
 * @return array{0: mixed, 1: array<string, mixed>}
 */
function runCase(array $case): array
{
    return isolated(function () use ($case): array {
        if (isset($case['setup'])) {
            evaluatePhp($case['setup']);
        }

        $record = isset($case['record']) ? evaluatePhp('return '.$case['record'].';') : null;

        if (isset($case['after'])) {
            evaluatePhp($case['after'], ['record' => $record]);
        }

        $component = evaluatePhp('return '.$case['php'].';', ['record' => $record]);
        $extra = isset($case['extra']) ? evaluatePhp('return '.$case['extra'].';') : null;
        $operation = $case['operation'] ?? ($record !== null ? 'edit' : 'create');

        $schema = Schema::make()->components(array_values(array_filter([$component, $extra])))->operation($operation);

        if ($record instanceof Model) {
            $schema->record($record);
        }

        $schema->fill($case['state'] ?? null);
        $components = ($case['deferred'] ?? false)
            ? AlfaSix\Alfakit\Schemas\DeferredLoading::withPlaceholders(static fn (): array => $schema->toSchema())
            : $schema->toSchema();
        $expected = $extra === null ? 1 : 2;
        $json = count($components) === $expected ? $components[0] : null;
        $found = [];
        $json = normalise($json, '', $found);
        $payload = $schema->toPayload();

        try {
            $rules = array_map(static fn (array $list): array => array_map(describeRule(...), $list), $schema->getValidator()->getRules());
        } catch (Throwable $exception) {
            $rules = ['(error)' => [$exception->getMessage()]];
        }

        try {
            $dehydrated = $schema->getState(shouldCallHooksBefore: false);
        } catch (Throwable $exception) {
            $dehydrated = ['(error)' => $exception->getMessage()];
        }

        return [$json, $found, $payload['state'] ?? [], $rules, $dehydrated];
    });
}

/**
 * A validation rule as text: strings as they are, rule objects as `Class` or their
 * string form (`in:"a","b"`), closures as `Closure`.
 */
function describeRule(mixed $rule): string
{
    return match (true) {
        is_string($rule) => $rule,
        $rule instanceof Closure => 'Closure',
        $rule instanceof Stringable => (string) $rule,
        is_object($rule) => class_basename($rule),
        default => (string) json_encode($rule),
    };
}

// ------------------------------------------------------------------ method probe

/**
 * Short type names, e.g. `Closure|string|null`.
 */
function typeName(?ReflectionType $type): string
{
    if ($type === null) {
        return '';
    }

    return preg_replace('/(?:[A-Za-z_0-9]+\\\\)+/', '', (string) $type) ?? (string) $type;
}

function signature(ReflectionMethod $method): string
{
    $parameters = [];

    foreach ($method->getParameters() as $parameter) {
        $text = trim(typeName($parameter->getType()).' '.($parameter->isVariadic() ? '...' : '').'$'.$parameter->getName());

        if ($parameter->isDefaultValueAvailable()) {
            $default = $parameter->isDefaultValueConstant() ? (string) $parameter->getDefaultValueConstantName() : var_export($parameter->getDefaultValue(), true);
            $text .= ' = '.str_replace(['array (', ')', "\n"], ['[', ']', ''], $default === 'NULL' ? 'null' : $default);
        }

        $parameters[] = $text;
    }

    return $method->getName().'('.implode(', ', $parameters).')';
}

/**
 * Where a method comes from: `Component`, `Field` or the class (and trait) declaring it.
 */
function origin(ReflectionMethod $method): string
{
    if (method_exists(Component::class, $method->getName())) {
        return 'Component';
    }

    if (method_exists(Field::class, $method->getName()) && is_a($method->class, Field::class, true)) {
        return 'Field';
    }

    $class = $method->getDeclaringClass();
    $parent = $class->getParentClass();

    while ($parent && $parent->hasMethod($method->getName()) && ! in_array($parent->getName(), [Component::class, Field::class], true)) {
        $class = $parent;
        $parent = $parent->getParentClass();
    }

    $trait = null;
    foreach (traitsOf($class) as $candidate) {
        if ((new ReflectionClass($candidate))->hasMethod($method->getName())) {
            $trait = class_basename($candidate);
        }
    }

    return class_basename($class->getName()).($trait !== null ? " ({$trait})" : '');
}

/** @return list<class-string> */
function traitsOf(ReflectionClass $class): array
{
    $traits = [];

    foreach ($class->getTraits() as $trait) {
        $traits = [...$traits, $trait->getName(), ...traitsOf($trait)];
    }

    return $traits;
}

/**
 * Candidate values for the first parameter (the others get their first candidate).
 *
 * @return list<mixed>
 */
function candidates(ReflectionParameter $parameter): array
{
    $type = $parameter->getType();
    $names = $type instanceof ReflectionUnionType ? array_map('strval', $type->getTypes()) : [$type === null ? 'mixed' : ltrim((string) $type, '?')];
    $values = [];

    foreach ($names as $name) {
        $values = [...$values, ...match ($name) {
            'bool' => [true, false],
            'int' => [3],
            'float' => [1.5],
            'string' => ['probe'],
            'array' => [['a' => 'A', 'b' => 'B'], ['x', 'y']],
            'mixed' => ['probe'],
            'Closure' => [static fn () => 'probe'],
            'null' => [null],
            default => enum_exists($name) ? array_slice($name::cases(), 0, 2) : [],
        }];
    }

    if ($type?->allowsNull() && ! in_array(null, $values, true)) {
        $values[] = null;
    }

    return $values;
}

/**
 * Whether calling each fluent method changes the JSON, against the bare and a rich
 * baseline, with several argument candidates.
 *
 * @param  array{class: class-string, probe: list<string>, wrap?: string}  $definition
 * @return array<string, array{signature: string, origin: string, keys: list<string>}>
 */
function probe(array $definition): array
{
    $class = new ReflectionClass($definition['class']);
    $render = static function (Component $component) use ($definition): mixed {
        return isolated(static function () use ($component, $definition): mixed {
            $root = isset($definition['wrap']) ? evaluatePhp('return '.$definition['wrap'].';', ['child' => $component]) : $component;
            $schema = Schema::make()->components([$root])->operation('create');
            $schema->fill($definition['probeState'] ?? null);
            $found = [];

            return normalise($schema->toSchema(), '', $found);
        });
    };
    $baselines = array_map(static fn (string $php): array => [$php, $render(evaluatePhp('return '.$php.';'))], $definition['probe']);
    $methods = [];

    foreach ($class->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
        $returns = (string) $method->getReturnType();

        if ($method->isStatic() || $method->isConstructor() || ! in_array($returns, ['static', 'self'], true)
            || in_array($method->getName(), ['configure', 'container', 'flushChildSchema', 'generatedKey'], true)) {
            continue;
        }

        $parameters = $method->getParameters();
        $required = array_values(array_filter($parameters, static fn (ReflectionParameter $p): bool => ! $p->isOptional()));
        $first = $parameters[0] ?? null;
        $argumentSets = $first === null ? [[]] : array_map(static function (mixed $value) use ($required, $first): array {
            $arguments = [$value];

            foreach ($required as $parameter) {
                if ($parameter->getPosition() > 0) {
                    $arguments[] = candidates($parameter)[0] ?? null;
                }
            }

            return $arguments;
        }, candidates($first));

        if (in_array($method->getName(), RUNTIME_METHODS, true)) {
            $methods[$method->getName()] = ['signature' => signature($method), 'origin' => origin($method), 'keys' => [], 'runtime' => true];

            continue;
        }

        if (getenv('PROBE_DEBUG')) {
            fwrite(STDERR, $method->getName()."\n");
        }

        $keys = [];

        foreach ($baselines as [$php, $before]) {
            foreach ($argumentSets as $arguments) {
                try {
                    $component = evaluatePhp('return '.$php.';');
                    $component->{$method->getName()}(...$arguments);
                    $after = $render($component);
                } catch (Throwable) {
                    continue;
                }

                $keys = [...$keys, ...changedKeys($before, $after)];
            }
        }

        $keys = array_values(array_unique($keys));
        sort($keys);
        $methods[$method->getName()] = ['signature' => signature($method), 'origin' => origin($method), 'keys' => $keys];
    }

    ksort($methods);

    return $methods;
}

/**
 * Keys of the (first) component that differ, as dotted paths one level into nested
 * schemas so that wrapped children show as `schema.0.badge`.
 *
 * @return list<string>
 */
function changedKeys(mixed $before, mixed $after, string $prefix = '', int $depth = 0): array
{
    if ($prefix === '') {
        $before = $before[0] ?? [];
        $after = $after[0] ?? [];

        if ($before === [] || $after === []) {
            return $before === $after ? [] : ['(visibility)'];
        }
    }

    $keys = [];

    foreach (array_unique([...array_keys($before), ...array_keys($after)]) as $key) {
        $a = $before[$key] ?? null;
        $b = $after[$key] ?? null;

        if ($a === $b) {
            continue;
        }

        if ($depth < 2 && in_array($key, ['schema', 'items', 'blocks'], true, ) && is_array($a) && is_array($b) && array_is_list($a) && count($a) === count($b)) {
            foreach ($a as $index => $child) {
                if (is_array($child) && is_array($b[$index] ?? null)) {
                    $keys = [...$keys, ...array_map(static fn (string $k): string => "{$key}.{$index}.{$k}", changedKeys([$child], [$b[$index]], 'x', $depth + 1))];
                }
            }

            continue;
        }

        $keys[] = (string) $key;
    }

    return $keys;
}

/**
 * Every `->method(...)` call of a case's PHP with the class of the `X::make()` chain it
 * belongs to (null for calls on variables): [start, end, method, class].
 *
 * @return list<array{0: int, 1: int, 2: string, 3: ?string}>
 */
function chainCalls(string $php): array
{
    $calls = [];
    $heads = [0 => null];
    $depth = 0;
    $length = strlen($php);

    for ($i = 0; $i < $length; $i++) {
        $char = $php[$i];

        if ($char === "'" || $char === '"') {
            for ($i++; $i < $length && $php[$i] !== $char; $i++) {
                if ($php[$i] === '\\') {
                    $i++;
                }
            }

            continue;
        }

        if ($char === '(' || $char === '[') {
            $heads[++$depth] = null;
        } elseif ($char === ')' || $char === ']') {
            $depth--;
        } elseif ($char === ',') {
            $heads[$depth] = null;
        } elseif ($char === '$' && preg_match('/\G\$\w+/', $php, $m, 0, $i)) {
            $heads[$depth] = '$';
            $i += strlen($m[0]) - 1;
        } elseif (preg_match('/\G([A-Z]\w*)::make\(/', $php, $m, 0, $i)) {
            $heads[$depth] = $m[1];
            $i += strlen($m[0]) - 2;
        } elseif (preg_match('/\G->(\w+)\(/', $php, $m, 0, $i)) {
            $end = matchingParen($php, $i + strlen($m[0]) - 1);

            if ($end !== null && $heads[$depth] !== '$') {
                $calls[] = [$i, $end + 1, $m[1], $heads[$depth]];
            }

            $i += strlen($m[0]) - 2;
        }
    }

    return $calls;
}

function matchingParen(string $php, int $open): ?int
{
    $depth = 0;

    for ($i = $open, $length = strlen($php); $i < $length; $i++) {
        $char = $php[$i];

        if ($char === "'" || $char === '"') {
            for ($i++; $i < $length && $php[$i] !== $char; $i++) {
                if ($php[$i] === '\\') {
                    $i++;
                }
            }

            continue;
        }

        if ($char === '(' || $char === '[') {
            $depth++;
        } elseif (($char === ')' || $char === ']') && --$depth === 0) {
            return $i;
        }
    }

    return null;
}

// ------------------------------------------------------------------ static checks

/**
 * Literal keys emitted by the class's own `getSchemaProps()` / `toSchema()`.
 *
 * @return list<string>
 */
function emittedKeys(string $class): array
{
    $keys = [];

    foreach (['getSchemaProps', 'toSchema', 'serializeItem'] as $method) {
        if (! method_exists($class, $method)) {
            continue;
        }

        // The nearest definition, then its parents' while it calls `parent::`.
        for ($reflection = (new ReflectionMethod($class, $method))->getDeclaringClass(); $reflection !== false; $reflection = $reflection->getParentClass()) {
            if (! $reflection->hasMethod($method) || $reflection->getMethod($method)->getDeclaringClass()->getName() !== $reflection->getName()) {
                continue;
            }

            if (in_array($reflection->getName(), [Component::class, Field::class], true) && $reflection->getName() !== $class) {
                break;
            }

            $body = methodBody($reflection->getMethod($method));
            preg_match_all("/^\s+'([A-Za-z]+)' =>/m", $body, $matches);
            $keys = [...$keys, ...$matches[1]];

            if (! str_contains($body, "parent::{$method}(")) {
                break;
            }
        }
    }

    return array_values(array_unique($keys));
}

function methodBody(ReflectionMethod $method): string
{
    $lines = file((string) $method->getFileName()) ?: [];

    return implode('', array_slice($lines, $method->getStartLine() - 1, $method->getEndLine() - $method->getStartLine() + 1));
}

/** @return list<string> */
function jsonKeys(mixed $json): array
{
    if (! is_array($json)) {
        return [];
    }

    $keys = [];

    foreach ($json as $key => $value) {
        if (is_string($key)) {
            $keys[] = $key;
        }

        $keys = [...$keys, ...jsonKeys($value)];
    }

    return $keys;
}

// ------------------------------------------------------------------ definitions

$F = 'AlfaSix\\Alfakit\\Forms\\Components\\';
$S = 'AlfaSix\\Alfakit\\Schemas\\Components\\';
$options = "->options(['a' => 'A', 'b' => 'B'])";
$child = "[TextInput::make('a'), TextInput::make('b')]";

/** Probe baselines: the bare component and a richer one (options, children, items). */
$probes = [
    '_Component' => ['class' => $S.'Group', 'probe' => ["Group::make({$child})", "Text::make('x')"], 'only' => 'Component'],
    '_Field' => ['class' => $F.'TextInput', 'probe' => ["TextInput::make('title')"], 'only' => 'Field'],
    'Checkbox' => ['probe' => ["Checkbox::make('f')"]],
    'CheckboxList' => ['probe' => ["CheckboxList::make('f')", "CheckboxList::make('f'){$options}"]],
    'CodeEditor' => ['probe' => ["CodeEditor::make('f')"]],
    'ColorPicker' => ['probe' => ["ColorPicker::make('f')"]],
    'DatePicker' => ['probe' => ["DatePicker::make('f')"]],
    'DateTimePicker' => ['probe' => ["DateTimePicker::make('f')", "DateTimePicker::make('f')->seconds()"]],
    'TimePicker' => ['probe' => ["TimePicker::make('f')"]],
    'FileUpload' => ['probe' => ["FileUpload::make('f')", "FileUpload::make('f')->image()->multiple()->imageEditor()"]],
    'Hidden' => ['probe' => ["Hidden::make('f')"]],
    'IconPicker' => ['probe' => ["IconPicker::make('f')"]],
    'KeyValue' => ['probe' => ["KeyValue::make('f')"]],
    'MarkdownEditor' => ['probe' => ["MarkdownEditor::make('f')"]],
    'ModalTableSelect' => ['probe' => ["ModalTableSelect::make('f')"]],
    'MoneyInput' => ['probe' => ["MoneyInput::make('f')"]],
    'OneTimeCodeInput' => ['probe' => ["OneTimeCodeInput::make('f')"]],
    'Radio' => ['probe' => ["Radio::make('f')", "Radio::make('f'){$options}"]],
    'Repeater' => ['probe' => ["Repeater::make('f')->schema([TextInput::make('n')])", "Repeater::make('f')->schema([TextInput::make('n')])->defaultItems(2)"]],
    'Builder' => ['probe' => ["Builder::make('f')->blocks([Block::make('b')->schema([TextInput::make('n')])])"], 'probeState' => ['f' => [['type' => 'b', 'data' => ['n' => 'x']]]]],
    'Block' => ['probe' => ["Block::make('b')->schema([TextInput::make('n')])"], 'wrap' => "Builder::make('f')->blocks([\$child])", 'probeState' => ['f' => [['type' => 'b', 'data' => ['n' => 'x']]]]],
    'RichEditor' => ['probe' => ["RichEditor::make('f')"]],
    'Select' => ['probe' => ["Select::make('f')", "Select::make('f'){$options}"]],
    'Slider' => ['probe' => ["Slider::make('f')", "Slider::make('f')->pips()"]],
    'TagsInput' => ['probe' => ["TagsInput::make('f')"]],
    'TextInput' => ['probe' => ["TextInput::make('f')", "TextInput::make('f')->copyable()"]],
    'Textarea' => ['probe' => ["Textarea::make('f')"]],
    'Toggle' => ['probe' => ["Toggle::make('f')"]],
    'ToggleButtons' => ['probe' => ["ToggleButtons::make('f')", "ToggleButtons::make('f'){$options}"]],
    'MorphToSelect' => ['probe' => ["MorphToSelect::make('f')->types([Type::make(Post::class)->titleAttribute('title')])"]],
    'Actions' => ['probe' => ["Actions::make([Action::make('a')])"]],
    'Callout' => ['probe' => ["Callout::make('Heading')"]],
    'EmbeddedRelationManagers' => ['probe' => ['EmbeddedRelationManagers::make()']],
    'EmbeddedSchema' => ['probe' => ['EmbeddedSchema::make()']],
    'EmbeddedTable' => ['probe' => ['EmbeddedTable::make()']],
    'EmptyState' => ['probe' => ["EmptyState::make('Heading')"]],
    'Fieldset' => ['probe' => ["Fieldset::make('Label')->schema({$child})"]],
    'Flex' => ['probe' => ["Flex::make({$child})"]],
    'FusedGroup' => ['probe' => ["FusedGroup::make({$child})"]],
    'Grid' => ['probe' => ["Grid::make()->schema({$child})"]],
    'Group' => ['probe' => ["Group::make({$child})"]],
    'Html' => ['probe' => ["Html::make('<p onclick=\"x\">Hi</p>')"]],
    'Icon' => ['probe' => ["Icon::make('heroicon-o-star')"]],
    'Image' => ['probe' => ["Image::make('https://example.com/a.png', 'Alt')"]],
    'Placeholder' => ['probe' => ["Placeholder::make('note')"]],
    'Section' => ['probe' => ["Section::make('Heading')->schema({$child})", "Section::make('Heading')->schema({$child})->collapsible()"]],
    'Split' => ['probe' => ["Split::make({$child})"]],
    'Tabs' => ['probe' => ["Tabs::make()->tabs([Tab::make('A')->schema([TextInput::make('a')])])"]],
    'Tab' => ['probe' => ["Tab::make('A')->schema([TextInput::make('a')])"], 'wrap' => 'Tabs::make()->tabs([$child])'],
    'Text' => ['probe' => ["Text::make('Hello')", "Text::make('Hello')->copyable()"]],
    'UnorderedList' => ['probe' => ["UnorderedList::make([Text::make('a')])"]],
    'View' => ['probe' => ["View::make('my-component')"]],
    'Wizard' => ['probe' => ["Wizard::make([Step::make('A')->schema([TextInput::make('a')])])"]],
    'Step' => ['probe' => ["Step::make('A')->schema([TextInput::make('a')])"], 'wrap' => 'Wizard::make([$child])'],
];

$classes = [
    'Block' => $F.'Builder\\Block', 'Tab' => $S.'Tabs\\Tab', 'Step' => $S.'Wizard\\Step',
];

$cases = require __DIR__.'/cases.php';
$only = array_slice($argv, 1);
$report = [];

foreach ($cases as $name => $definition) {
    if ($only !== [] && ! in_array($name, $only, true)) {
        continue;
    }

    $probe = $probes[$name] ?? throw new RuntimeException("No probe for {$name}");
    $class = $probe['class'] ?? $definition['class'] ?? $classes[$name] ?? (class_exists($F.$name) ? $F.$name : $S.$name);
    $probe['class'] = $class;
    $fixtureClass = $definition['class'] ?? $class;

    $methods = probe($probe);
    $inherits = [];

    if (isset($probe['only'])) {
        $methods = array_filter($methods, static fn (array $m): bool => $m['origin'] === $probe['only']);
    } else {
        $inherits = is_subclass_of($class, Field::class) ? ['_Component', '_Field'] : ['_Component'];
        $methods = array_filter($methods, static fn (array $m): bool => ! in_array($m['origin'], ['Component', 'Field'], true));
    }

    $fixtureCases = [];
    $evidence = [];
    $normalised = [];
    $types = [];
    $seenKeys = [];

    foreach ($definition['cases'] as $case) {
        try {
            [$json, $decrypted, $state, $rules, $dehydrated] = runCase($case);
        } catch (Throwable $exception) {
            $report[] = "{$name}/{$case['name']}: ".get_class($exception).': '.$exception->getMessage();
            fwrite(STDERR, "FAILED {$name}/{$case['name']}: {$exception->getMessage()}\n");

            continue;
        }

        $context = array_filter([
            'operation' => $case['operation'] ?? (isset($case['record']) ? 'edit' : 'create'),
            'setup' => $case['setup'] ?? null,
            'record' => $case['record'] ?? null,
            'afterRecord' => $case['after'] ?? null,
            'state' => $case['state'] ?? null,
            'siblings' => isset($case['extra']) ? [$case['extra']] : null,
            'deferredLoadingPlaceholders' => ($case['deferred'] ?? false) ?: null,
        ], static fn (mixed $v): bool => $v !== null);

        $entry = ['name' => $case['name'], 'php' => $case['php'], 'context' => $context];

        if (isset($case['note'])) {
            $entry['note'] = $case['note'];
        }

        $entry['json'] = $json;

        if (is_array($state) && $state !== [] && (isset($case['record']) || isset($case['state']) || str_contains($case['php'], 'default'))) {
            // The hydrated state the page payload sends next to the components.
            $entry['payloadState'] = $state;
        }

        if ($rules !== []) {
            // Laravel rules the field contributes on submit (Schema::getValidator()).
            $entry['validationRules'] = $rules;
        }

        if ($dehydrated !== []) {
            // What a save receives (Schema::getState() without beforeStateDehydrated hooks).
            $entry['dehydratedState'] = $dehydrated;
        }

        if ($decrypted !== []) {
            $entry['decrypted'] = $decrypted;
            $normalised = [...$normalised, ...array_keys($decrypted)];
        }

        $fixtureCases[] = $entry;
        $seenKeys = [...$seenKeys, ...jsonKeys($json)];

        foreach (chainCalls($case['php']) as [$start, $end, $method, $owner]) {
            try {
                [$without] = runCase(['php' => substr($case['php'], 0, $start).substr($case['php'], $end)] + $case);
            } catch (Throwable) {
                continue;
            }

            if (($keys = changedKeys([$without], [$json])) !== []) {
                $evidence[] = [$owner, $method, $keys, $case['name']];
            }
        }

        if (is_array($json) && isset($json['type'])) {
            $types[] = $json['type'];
        }
    }

    // Ablation evidence: removing a call from a case changed the JSON.
    $prefixOrigin = isset($probe['only']) ? $probe['only'] : null;
    $receiver = class_basename($class);

    foreach ($evidence as [$owner, $method, $keys, $caseName]) {
        if (! isset($methods[$method]) || ($prefixOrigin === null && $owner !== $receiver && ! ($name === 'Split' && $owner === 'Split'))) {
            continue;
        }

        $methods[$method]['keys'] = array_values(array_unique([...$methods[$method]['keys'], ...$keys]));
        $methods[$method]['cases'] = array_values(array_unique([...($methods[$method]['cases'] ?? []), $caseName]));
    }

    // Effects neither the probe nor a case shows (they need options, children, actions, a
    // record or a valid value), from reading getSchemaProps(); marked unverified.
    foreach ([...CONDITIONAL['*'], ...(CONDITIONAL[$name] ?? [])] as $method => $effect) {
        if (! isset($methods[$method]) || ($methods[$method]['runtime'] ?? false)) {
            continue;
        }

        $methods[$method]['condition'] = $effect[1];

        if ($methods[$method]['keys'] === []) {
            $methods[$method]['keys'] = $effect[0];
            $methods[$method]['unverified'] = true;
        }
    }

    $affecting = array_filter($methods, static fn (array $m): bool => $m['keys'] !== []);
    $runtime = array_filter($methods, static fn (array $m): bool => $m['runtime'] ?? false);
    $other = array_filter($methods, static fn (array $m): bool => $m['keys'] === [] && ! ($m['runtime'] ?? false));

    $normalisedKeys = array_values(array_unique(array_map(static fn (string $path): string => preg_replace('/^(\d+\.)?/', '', preg_replace('/\.\d+\./', '.*.', $path) ?? $path) ?? $path, $normalised)));
    $uncovered = array_values(array_diff(emittedKeys($definition['class'] ?? $class), $seenKeys));

    $fixture = array_filter([
        'class' => $fixtureClass,
        'extends' => ($parent = get_parent_class($fixtureClass)) !== false ? $parent : null,
        'type' => array_values(array_unique($types)),
        'note' => $definition['note'] ?? null,
        'inheritsMethodsFrom' => $inherits ?: null,
        'methods' => array_values(array_map(static fn (array $m): string => $m['signature'], $affecting)),
        'methodDetails' => array_map(static fn (array $m): array => array_filter([
            'from' => $m['origin'],
            'affects' => $m['keys'],
            'when' => $m['condition'] ?? null,
            'seenInCases' => $m['cases'] ?? null,
            'unverified' => $m['unverified'] ?? null,
        ]), $affecting) ?: null,
        'methodsWithoutObservedJsonEffect' => array_values(array_map(static fn (array $m): string => $m['signature'], $other)),
        'runtimeStateMethods' => array_values(array_map(static fn (array $m): string => $m['signature'], $runtime)) ?: null,
        'normalised' => $normalisedKeys,
        'keysNotCoveredByCases' => $uncovered ?: null,
        'cases' => $fixtureCases,
    ], static fn (mixed $v): bool => $v !== null);

    file_put_contents("{$out}/{$name}.json", json_encode($fixture, JSON_FLAGS)."\n");
    echo str_pad($name, 26).' cases='.count($fixtureCases).' methods='.count($affecting).'/'.count($methods).($uncovered ? ' uncovered='.implode(',', $uncovered) : '')."\n";
}

if ($report !== []) {
    echo "\nFailures:\n".implode("\n", $report)."\n";
}
