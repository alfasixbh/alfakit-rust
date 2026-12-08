<?php

/*
 * Golden fixtures for widgets and dashboards: `php generate.php [fixture]`.
 *
 * Widget classes are declared below as PHP source (namespace `Fx\Widgets`, so ids read
 * `fx-widgets-…`); every case's `php` holds the source of the classes it uses plus the
 * expression that produced `json`. Unit cases call `toSchema()` / `toLazySchema()` with the
 * panel current; HTTP cases send Inertia requests through the kernel and keep the parts of
 * the response that belong to widgets (`props.page.content`, header actions, deferred props).
 */

declare(strict_types=1);

require __DIR__.'/../_php/iws_bootstrap.php';

use AlfaSix\Alfakit\Pages\Dashboard;
use AlfaSix\Alfakit\Panel;
use AlfaSix\Alfakit\Widgets;

const WIDGET_SOURCES = [
    'PlainWidget' => <<<'PHP'
class PlainWidget extends Widget {}
PHP,
    'SalesMap' => <<<'PHP'
class SalesMap extends Widget
{
    protected static ?string $component = 'SalesMap';

    protected static ?int $sort = 3;

    protected int|string|array $columnSpan = 2;

    protected function getViewData(): array
    {
        return ['regions' => ['north' => 3, 'south' => 1], 'record' => $this->record?->getKey()];
    }
}
PHP,
    'EagerMap' => <<<'PHP'
class EagerMap extends Widget
{
    protected static ?string $component = 'EagerMap';

    protected static bool $isLazy = false;

    protected static ?int $sort = 1;
}
PHP,
    'OrdersOverview' => <<<'PHP'
class OrdersOverview extends StatsOverviewWidget
{
    public ?string $status = null;

    public mixed $extra = null;

    protected ?string $heading = 'Orders';

    protected function getStats(): array
    {
        return [Stat::make('Status', $this->status ?? 'all'), Stat::make('Orders', Order::query()->count())];
    }
}
PHP,
    'KpiStats' => <<<'PHP'
class KpiStats extends StatsOverviewWidget
{
    protected static ?int $sort = 2;

    protected ?string $heading = 'Key figures';

    protected ?string $description = 'Last 30 days';

    protected ?string $pollingInterval = '10s';

    protected int|array|null $columns = 3;

    protected function getStats(): array
    {
        return [
            Stat::make('Revenue', '$12,340')->description('+12%')->descriptionIcon('trending-up')->color('success')->chart([3, 5, 2, 8]),
            Stat::make('Orders', 120)->description('3% down')->descriptionIcon('trending-down', 'after')->descriptionColor('danger')->icon('shopping-cart'),
            Stat::make('Refunds', null)->placeholder('—'),
        ];
    }
}
PHP,
    'ResponsiveStats' => <<<'PHP'
class ResponsiveStats extends StatsOverviewWidget
{
    protected int|array|null $columns = ['md' => 2, 'xl' => 4];

    protected int|string|array $columnSpan = ['default' => 'full', 'lg' => 1];

    protected function getStats(): array
    {
        return [Stat::make('A', 1), Stat::make('B', 2.5)];
    }
}
PHP,
    'EmptyStats' => <<<'PHP'
class EmptyStats extends StatsOverviewWidget {}
PHP,
    'HiddenStats' => <<<'PHP'
class HiddenStats extends StatsOverviewWidget
{
    public static function canView(): bool
    {
        return false;
    }

    protected function getStats(): array
    {
        return [Stat::make('Secret', 1)];
    }
}
PHP,
    'OrdersChart' => <<<'PHP'
class OrdersChart extends ChartWidget
{
    protected static ?int $sort = 1;

    protected ?string $heading = 'Orders per month';

    protected function getChartType(): string
    {
        return 'line';
    }

    protected function getData(): array
    {
        return [
            'datasets' => [['label' => 'Orders', 'data' => [12, 19, 3]]],
            'labels' => ['Jan', 'Feb', 'Mar'],
        ];
    }
}
PHP,
    'OptionsChart' => <<<'PHP'
class OptionsChart extends ChartWidget
{
    protected ?string $heading = 'Revenue';

    protected ?string $description = 'Gross, in USD';

    protected ?string $pollingInterval = '5s';

    protected ?string $maxHeight = '300px';

    protected ?string $color = 'success';

    protected bool $isCollapsible = true;

    protected ?array $options = ['plugins' => ['legend' => ['display' => false]], 'scales' => ['y' => ['beginAtZero' => true]]];

    protected int|string|array $columnSpan = 'full';

    protected function getChartType(): string
    {
        return 'bar';
    }

    protected function getData(): array
    {
        return [
            'datasets' => [
                ['label' => 'Gross', 'data' => [1.5, 2, 0], 'backgroundColor' => '#36A2EB'],
                ['label' => 'Net', 'data' => ['Jan' => 1, 'Feb' => 1.2], 'stack' => 'a'],
            ],
            'labels' => ['Jan', 'Feb', 'Mar'],
        ];
    }
}
PHP,
    'FilteredChart' => <<<'PHP'
class FilteredChart extends ChartWidget
{
    protected function getChartType(): string
    {
        return 'bar';
    }

    protected function getFilters(): ?array
    {
        return ['week' => 'Last week', 'month' => 'Last month', 'year' => 'This year'];
    }

    protected function getData(): array
    {
        return ['datasets' => [['label' => 'Filter: '.$this->filter, 'data' => [1]]], 'labels' => ['x']];
    }
}
PHP,
    'EmptyChart' => <<<'PHP'
class EmptyChart extends ChartWidget
{
    protected ?string $heading = 'Nothing yet';

    protected ?string $emptyStateHeading = 'No orders';

    protected ?string $emptyStateDescription = 'Orders will show here.';

    protected ?string $emptyStateIcon = 'chart-line';

    protected function getChartType(): string
    {
        return 'line';
    }

    protected function getData(): array
    {
        return [];
    }

    protected function getChartAssistiveContent(): string
    {
        return 'never sent when empty';
    }

    protected function getEmptyStateActions(): array
    {
        return [Action::make('import')->label('Import orders')->url('/admin/import'), Action::make('hiddenOne')->hidden()];
    }
}
PHP,
    'BareEmptyChart' => <<<'PHP'
class BareEmptyChart extends ChartWidget
{
    protected function getChartType(): string
    {
        return 'pie';
    }

    protected function getData(): array
    {
        return [];
    }
}
PHP,
    'EmptyViewChart' => <<<'PHP'
class EmptyViewChart extends ChartWidget
{
    protected ?string $emptyStateView = 'NoChartData';

    protected function getChartType(): string
    {
        return 'doughnut';
    }

    protected function getData(): array
    {
        return [];
    }

    protected function getEmptyStateViewData(): array
    {
        return ['hint' => 'Try another range'];
    }
}
PHP,
    'CustomEmptyChart' => <<<'PHP'
class CustomEmptyChart extends ChartWidget
{
    protected function getChartType(): string
    {
        return 'line';
    }

    protected function getData(): array
    {
        return ['datasets' => [['label' => 'A', 'data' => []]], 'labels' => []];
    }

    public function isEmpty(): bool
    {
        return $this->getCachedData()['datasets'][0]['data'] === [];
    }
}
PHP,
    'AssistiveChart' => <<<'PHP'
class AssistiveChart extends ChartWidget
{
    protected function getChartType(): string
    {
        return 'pie';
    }

    protected function getData(): array
    {
        return ['datasets' => [['data' => [60, 40], 'backgroundColor' => ['#f00', '#0f0']]], 'labels' => ['Red', 'Green']];
    }

    protected function getChartAssistiveContent(): string|\Illuminate\Contracts\Support\Htmlable|null
    {
        return 'Red 60% & <Green> 40%';
    }
}
PHP,
    'AssistiveHtmlChart' => <<<'PHP'
class AssistiveHtmlChart extends AssistiveChart
{
    protected function getChartAssistiveContent(): \Illuminate\Contracts\Support\Htmlable
    {
        return new HtmlString('<table><tr><td>Red</td><td>60</td></tr></table>');
    }
}
PHP,
    'FormFiltersChart' => <<<'PHP'
class FormFiltersChart extends ChartWidget
{
    use \AlfaSix\Alfakit\Widgets\ChartWidget\Concerns\HasFiltersSchema;

    protected ?string $heading = 'Filtered';

    public function filtersSchema(Schema $schema): Schema
    {
        return $schema->components([
            DatePicker::make('startDate')->default('2026-11-01'),
            Select::make('range')->options(['d' => 'Daily', 'w' => 'Weekly'])->default('d')->required(),
        ])->columns(2);
    }

    protected function getChartType(): string
    {
        return 'line';
    }

    protected function getData(): array
    {
        return ['datasets' => [['label' => json_encode($this->filters), 'data' => [1]]], 'labels' => ['x']];
    }
}
PHP,
    'DeferredFiltersChart' => <<<'PHP'
class DeferredFiltersChart extends FormFiltersChart
{
    protected bool $hasDeferredFilters = true;

    public function filtersApplyAction(Action $action): Action
    {
        return $action->label('Update chart')->icon('refresh-cw')->tooltip('Apply the filters');
    }

    public function filtersResetAction(Action $action): Action
    {
        return $action->hidden();
    }
}
PHP,
    'LatestOrders' => <<<'PHP'
class LatestOrders extends TableWidget
{
    protected ?string $heading = 'Latest orders';

    public function table(\AlfaSix\Alfakit\Tables\Table $table): \AlfaSix\Alfakit\Tables\Table
    {
        return $table
            ->query(Order::query())
            ->columns([
                \AlfaSix\Alfakit\Tables\Columns\TextColumn::make('number'),
                \AlfaSix\Alfakit\Tables\Columns\TextColumn::make('total_cents')->money('USD', inMinorUnits: true),
            ])
            ->paginated(false);
    }
}
PHP,
    'FilterAwareStats' => <<<'PHP'
class FilterAwareStats extends StatsOverviewWidget
{
    use \AlfaSix\Alfakit\Widgets\Concerns\InteractsWithPageFilters;

    protected static bool $isLazy = false;

    public ?string $fromPage = null;

    protected function getStats(): array
    {
        return [
            Stat::make('Status filter', $this->pageFilters['status'] ?? 'all'),
            Stat::make('Widget data', $this->fromPage ?? 'none'),
            Stat::make('Paid orders', Order::query()->when(($this->pageFilters['status'] ?? null) === 'paid', fn ($q) => $q->where('is_paid', true))->count()),
        ];
    }
}
PHP,
    'LibraryStats' => <<<'PHP'
class LibraryStats extends StatsOverviewWidget
{
    protected static bool $isLazy = false;

    protected static ?string $libraryLabel = 'Library stats';

    protected static ?string $libraryDescription = 'Offered in the widget library';

    protected static ?array $columnSpanOptions = [1, 'full'];

    protected function getStats(): array
    {
        return [Stat::make('Library', 3)];
    }
}
PHP,
    'HeadingOnlyStats' => <<<'PHP'
class HeadingOnlyStats extends StatsOverviewWidget
{
    protected static bool $isLazy = false;

    protected static ?int $sort = 2;

    protected ?string $heading = '<b>Bold</b> &amp; heading';

    protected ?string $description = 'Described';

    protected int|string|array $columnSpan = 1;

    protected function getStats(): array
    {
        return [Stat::make('H', 1)];
    }
}
PHP,
    'OrderTableStats' => <<<'PHP'
class OrderTableStats extends StatsOverviewWidget
{
    use \AlfaSix\Alfakit\Widgets\Concerns\InteractsWithPageTable;

    protected static bool $isLazy = false;

    protected function getStats(): array
    {
        return [
            Stat::make('Matching', $this->getPageTableQuery()->count()),
            Stat::make('Total cents', (int) $this->getPageTableQuery()->sum('total_cents')),
            Stat::make('Records on page', $this->getPageTableRecords()->count()),
            Stat::make('Records count', $this->getPageTableRecordsCount()),
        ];
    }
}
PHP,
    'LiveOrdersStats' => <<<'PHP'
class LiveOrdersStats extends StatsOverviewWidget
{
    protected static bool $isLazy = false;

    protected bool|\Closure $hasLiveUpdates = true;

    protected array|\Closure|null $liveModels = [Order::class];

    protected function getStats(): array
    {
        return [Stat::make('Orders', Order::query()->count())];
    }
}
PHP,
];

const CHART_TYPES = ['line', 'bar', 'pie', 'doughnut', 'radar', 'polarArea', 'bubble', 'scatter'];

function widget_declare(): void
{
    $prelude = <<<'PHP'
namespace Fx\Widgets;
use AlfaSix\Alfakit\Widgets\{Widget, ChartWidget, StatsOverviewWidget, TableWidget};
use AlfaSix\Alfakit\Widgets\StatsOverviewWidget\Stat;
use AlfaSix\Alfakit\Actions\Action;
use AlfaSix\Alfakit\Schemas\Schema;
use AlfaSix\Alfakit\Forms\Components\{DatePicker, Select, TextInput};
use Fx\Order;
use Illuminate\Support\HtmlString;
PHP;
    eval($prelude."\n".implode("\n", WIDGET_SOURCES));

    foreach (CHART_TYPES as $type) {
        eval($prelude."\n".chart_type_source($type));
    }
}

function chart_type_source(string $type): string
{
    $class = ucfirst($type).'TypeChart';
    $data = in_array($type, ['bubble', 'scatter'], true)
        ? "['datasets' => [['label' => 'Points', 'data' => [['x' => 1, 'y' => 2, 'r' => 5], ['x' => 2.5, 'y' => -1, 'r' => 10]]]]]"
        : "['datasets' => [['label' => 'Sales', 'data' => [10, 20, 30]]], 'labels' => ['A', 'B', 'C']]";

    return <<<PHP
class {$class} extends ChartWidget
{
    protected function getChartType(): string
    {
        return '{$type}';
    }

    protected function getData(): array
    {
        return {$data};
    }
}
PHP;
}

/**
 * @param  list<string>  $classes
 */
function widget_source(array $classes): string
{
    $out = [];

    foreach ($classes as $class) {
        $out[] = WIDGET_SOURCES[$class] ?? (str_ends_with($class, 'TypeChart') ? chart_type_source(lcfirst(substr($class, 0, -strlen('TypeChart')))) : $class);
    }

    return "namespace Fx\\Widgets;\n\n".implode("\n\n", $out);
}

/**
 * A unit case: `$expr` evaluated with the panel current (and the request at `$url`).
 *
 * @param  list<string>  $classes
 * @return array<string, mixed>
 */
function widget_unit_case(string $name, array $classes, string $expr, array $ctx = []): array
{
    fx_use_panel();
    $url = $ctx['url'] ?? 'http://localhost/admin';
    $request = Illuminate\Http\Request::create($url, $ctx['method'] ?? 'GET', $ctx['input'] ?? []);
    app()->instance('request', $request);
    $previous = app()->getLocale();

    if (isset($ctx['locale'])) {
        app()->setLocale($ctx['locale']);
    }

    try {
        $json = fx_eval("use Fx\\Widgets\\{".implode(', ', array_map(static fn (string $c): string => $c, $classes ?: ['PlainWidget']))."};\n".(str_contains($expr, 'return ') ? $expr : 'return '.$expr.';'));
    } catch (Throwable $e) {
        if (! ($ctx['throws'] ?? false)) {
            throw $e;
        }

        $json = ['exception' => $e::class, 'message' => $e->getMessage()];
    }

    app()->setLocale($previous);

    return [
        'name' => $name,
        'php' => ($classes === [] ? '' : widget_source($classes)."\n\n// case\n").$expr,
        'context' => array_filter(fx_context(['request' => ($ctx['method'] ?? 'GET').' '.$url, 'input' => $ctx['input'] ?? null, 'throws' => $ctx['throws'] ?? null]), static fn ($v) => $v !== null),
        'json' => $json,
    ];
}

/**
 * @param  list<array<string, mixed>>  $cases
 */
function widget_fixture(string $class, ?string $stopAt, array $cases, array $extra = []): array
{
    return [
        'class' => $class,
        'versions' => fx_versions(),
        'methods' => fx_methods($class, $stopAt, withProtected: true, withProperties: true),
        ...$extra,
        'cases' => $cases,
        'normalised' => [],
    ];
}

/** Fresh app + seed, with the widget classes declared once per process. */
function widget_boot(?Closure $panel = null): void
{
    static $declared = false;

    if (! $declared) {
        widget_declare();
        $declared = true;
    }

    fx_app($panel);
    fx_seed();
}

/** The widget-related parts of an Inertia page response. */
function page_parts(array $response): array
{
    $page = $response['page'] ?? [];
    $props = $page['props'] ?? [];

    return array_filter([
        'status' => $response['status'],
        'location' => $response['location'] ?? null,
        'component' => $page['component'] ?? null,
        'deferredProps' => $page['deferredProps'] ?? null,
        'page.title' => $props['page']['title'] ?? null,
        'page.headerActions' => $props['page']['headerActions'] ?? null,
        'page.content' => $props['page']['content'] ?? null,
        'alfakitLazy' => $props['alfakitLazy'] ?? null,
        'alfakitPoll' => $props['alfakitPoll'] ?? null,
        'page.keys' => isset($props['page']) ? array_keys($props['page']) : null,
    ], static fn ($v) => $v !== null);
}

/**
 * An HTTP case on a fresh app whose panel is configured by `$panel` (PHP source of the
 * closure body, kept in `php`), driven by `$run(object $http): array`.
 *
 * @param  list<string>  $classes
 */
function widget_http_case(string $name, array $classes, string $panelPhp, Closure $run, string $requests, array $dashboardSources = []): array
{
    preg_match_all('/^class (\\w+)/m', implode("\n", $dashboardSources), $m);
    $imports = array_values(array_unique([...($classes ?: ['PlainWidget']), ...$m[1]]));
    $panel = fn (Panel $panel): Panel => fx_eval("use Fx\\Widgets\\{".implode(', ', $imports)."};\nreturn \$panel".$panelPhp.';', ['panel' => $panel]);
    widget_boot($panel);
    $http = fx_http();
    $http->actingAs(Fx\User::query()->find(1));

    return [
        'name' => $name,
        'php' => widget_source($classes).($dashboardSources === [] ? '' : "\n\n".implode("\n\n", $dashboardSources))."\n\n// panel\n\$panel".$panelPhp.";\n\n// requests (as user 1)\n".$requests,
        'context' => fx_context(['panel' => "id admin, path /admin, timezone Asia/Dubai, currency USD, user Fx\\User#1 signed in"]),
        'json' => $run($http),
    ];
}

/** Dashboard subclasses used by HTTP cases (declared once, by source). */
const DASHBOARD_SOURCES = [
    'GridDashboard' => <<<'PHP'
class GridDashboard extends \AlfaSix\Alfakit\Pages\Dashboard
{
    protected static ?string $routePath = '/';

    public function getWidgets(): array
    {
        return [OrdersChart::class, OrdersOverview::make(['status' => 'paid']), HiddenStats::class];
    }

    public function getColumns(): int|array
    {
        return ['md' => 2, 'xl' => 3];
    }

    protected function getHeaderWidgets(): array
    {
        return [EagerMap::class];
    }

    protected function getFooterWidgets(): array
    {
        return [ResponsiveStats::class];
    }

    public function getFooterWidgetsColumns(): int|array
    {
        return 4;
    }
}
PHP,
    'SalesDashboard' => <<<'PHP'
class SalesDashboard extends \AlfaSix\Alfakit\Pages\Dashboard
{
    protected static ?string $title = 'Sales';

    public function getWidgets(): array
    {
        return [KpiStats::class];
    }
}
PHP,
    'FormFilterDashboard' => <<<'PHP'
class FormFilterDashboard extends \AlfaSix\Alfakit\Pages\Dashboard
{
    use \AlfaSix\Alfakit\Pages\Dashboard\Concerns\HasFiltersForm;

    protected static ?string $routePath = '/';

    public function filtersForm(Schema $schema): Schema
    {
        return $schema->components([
            Select::make('status')->options(['paid' => 'Paid', 'open' => 'Open']),
            DatePicker::make('from'),
        ])->columns(2);
    }

    public function getWidgets(): array
    {
        return [FilterAwareStats::class];
    }

    public function getWidgetData(): array
    {
        return ['fromPage' => 'page data', 'notDeclared' => 'ignored'];
    }
}
PHP,
    'LiveFormFilterDashboard' => <<<'PHP'
class LiveFormFilterDashboard extends FormFilterDashboard
{
    public function filtersForm(Schema $schema): Schema
    {
        return $schema->components([Select::make('status')->options(['paid' => 'Paid', 'open' => 'Open'])->live()]);
    }
}
PHP,
    'UrlFormFilterDashboard' => <<<'PHP'
class UrlFormFilterDashboard extends FormFilterDashboard
{
    protected static bool $persistsFiltersInSession = false;
}
PHP,
    'ActionFilterDashboard' => <<<'PHP'
class ActionFilterDashboard extends \AlfaSix\Alfakit\Pages\Dashboard
{
    use \AlfaSix\Alfakit\Pages\Dashboard\Concerns\HasFiltersAction;

    protected static ?string $routePath = '/';

    protected function getHeaderActions(): array
    {
        return [\AlfaSix\Alfakit\Pages\Dashboard\Actions\FilterAction::make()->schema([
            Select::make('status')->options(['paid' => 'Paid', 'open' => 'Open']),
            DatePicker::make('from'),
        ])];
    }

    public function getWidgets(): array
    {
        return [FilterAwareStats::class];
    }
}
PHP,
    'CustomDashboard' => <<<'PHP'
class CustomDashboard extends \AlfaSix\Alfakit\Pages\Dashboard
{
    protected static ?string $routePath = '/';

    public function getWidgets(): array
    {
        return [HeadingOnlyStats::class, EagerMap::class];
    }
}
PHP,
    'TableDashboard' => <<<'PHP'
class TableDashboard extends \AlfaSix\Alfakit\Pages\Dashboard
{
    protected static ?string $routePath = '/';

    public function getWidgets(): array
    {
        return [LatestOrders::class, FilteredChart::class, FormFiltersChart::class];
    }
}
PHP,
    'OrderResource' => <<<'PHP'
class OrderResource extends \AlfaSix\Alfakit\Resources\Resource
{
    protected static ?string $model = \Fx\Order::class;

    public static function form(Schema $schema): Schema
    {
        return $schema->components([\AlfaSix\Alfakit\Forms\Components\TextInput::make('number')]);
    }

    public static function table(\AlfaSix\Alfakit\Tables\Table $table): \AlfaSix\Alfakit\Tables\Table
    {
        return $table
            ->columns([\AlfaSix\Alfakit\Tables\Columns\TextColumn::make('number')->searchable()])
            ->filters([\AlfaSix\Alfakit\Tables\Filters\SelectFilter::make('currency')->options(['EUR' => 'Euro', 'USD' => 'Dollar'])]);
    }

    public static function getPages(): array
    {
        return ['index' => ListOrders::route('/')];
    }
}

class ListOrders extends \AlfaSix\Alfakit\Resources\Pages\ListRecords
{
    protected static string $resource = OrderResource::class;

    protected function getHeaderWidgets(): array
    {
        return [OrderTableStats::class];
    }
}
PHP,
];

function dashboard_declare(): void
{
    static $done = false;

    if ($done) {
        return;
    }

    $prelude = <<<'PHP'
namespace Fx\Widgets;
use AlfaSix\Alfakit\Schemas\Schema;
use AlfaSix\Alfakit\Forms\Components\{DatePicker, Select};
PHP;
    eval($prelude."\n".implode("\n", DASHBOARD_SOURCES));
    $done = true;
}

$id = static fn (string $class): string => Widgets\Widget::idFromClass('Fx\\Widgets\\'.$class);

$builders = [
    'widget' => function () use ($id): array {
        widget_boot();

        return widget_fixture(Widgets\Widget::class, null, [
            widget_unit_case('id_from_class', [], "[Widget::idFromClass('Fx\\\\Widgets\\\\OrdersOverview'), Widget::idFromClass('App\\\\Filament\\\\Widgets\\\\StatsOverview'), Widget::idFromClass('ABCWidget')]"),
            widget_unit_case('plain_subclass_type_is_class_basename', ['PlainWidget'], 'PlainWidget::make()->toSchema()'),
            widget_unit_case('custom_component_view', ['SalesMap'], 'SalesMap::make()->toSchema()'),
            widget_unit_case('custom_component_with_record', ['SalesMap'], 'SalesMap::make()->record(Order::query()->find(1))->toSchema()'),
            widget_unit_case('lazy_placeholder', ['SalesMap'], 'SalesMap::make()->toLazySchema()'),
            widget_unit_case('lazy_placeholder_plain', ['PlainWidget'], 'PlainWidget::make()->toLazySchema()'),
            widget_unit_case('is_lazy_and_sort_defaults', ['PlainWidget', 'SalesMap', 'EagerMap'], '[PlainWidget::isLazy(), PlainWidget::make()->getSort(), SalesMap::make()->getSort(), EagerMap::isLazy(), PlainWidget::isDiscovered(), PlainWidget::canView()]'),
            widget_unit_case('column_span_int', ['PlainWidget'], 'PlainWidget::make()->columnSpan(2)->toSchema()'),
            widget_unit_case('column_span_full', ['PlainWidget'], "PlainWidget::make()->columnSpan('full')->toSchema()"),
            widget_unit_case('column_span_array', ['PlainWidget'], "PlainWidget::make()->columnSpan(['default' => 'full', 'md' => 1, 'xl' => null])->toSchema()"),
            widget_unit_case('make_properties_id_suffix', ['OrdersOverview'], "[OrdersOverview::make()->getId(), OrdersOverview::make(['status' => 'paid'])->getId(), OrdersOverview::make(['status' => 'open'])->getId(), OrdersOverview::make(['status' => 'paid'])->getMakeProperties()]"),
            widget_unit_case('make_properties_fingerprints', ['OrdersOverview'], "[
                'slash_unicode' => OrdersOverview::make(['status' => 'a/b Zoë €'])->getId(),
                'int' => OrdersOverview::make(['extra' => 5])->getId(),
                'float' => OrdersOverview::make(['extra' => 1.5])->getId(),
                'bool_null' => OrdersOverview::make(['extra' => [true, null]])->getId(),
                'nested' => OrdersOverview::make(['extra' => ['a' => ['b' => [1, 2]], 'c' => 'x']])->getId(),
                'model' => OrdersOverview::make(['extra' => Order::query()->find(1)])->getId(),
                'enum' => OrdersOverview::make(['extra' => Status::Draft])->getId(),
                'pure_enum' => OrdersOverview::make(['extra' => Size::Small])->getId(),
                'closure' => OrdersOverview::make(['extra' => fn () => 1])->getId(),
                'object' => OrdersOverview::make(['extra' => new \\stdClass])->getId(),
                'two_props_order' => OrdersOverview::make(['status' => 'a', 'extra' => 'b'])->getId(),
                'two_props_reversed' => OrdersOverview::make(['extra' => 'b', 'status' => 'a'])->getId(),
            ]"),
            widget_unit_case('make_properties_json_preimage', [], "['status' => 'a/b Zoë €'] + ['json' => json_encode(['status' => 'a/b Zoë €']), 'md5' => md5(json_encode(['status' => 'a/b Zoë €']))]"),
            widget_unit_case('make_properties_schema', ['OrdersOverview'], "OrdersOverview::make(['status' => 'paid'])->toSchema()"),
            widget_unit_case('make_unknown_property_throws', ['OrdersOverview'], "OrdersOverview::make(['nope' => 1])", ['throws' => true]),
            widget_unit_case('make_protected_property_throws', ['OrdersOverview'], "OrdersOverview::make(['heading' => 'x'])", ['throws' => true]),
            widget_unit_case('live_without_realtime', ['OrdersOverview'], 'OrdersOverview::make()->live()->toSchema()'),
            widget_unit_case('live_options', ['OrdersOverview'], "OrdersOverview::make()->live(Order::class, debounce: 250, fallbackPollingInterval: '15s')->toSchema()"),
            widget_unit_case('live_negative_debounce_and_no_fallback', ['OrdersOverview'], "OrdersOverview::make()->live(debounce: -5, fallbackPollingInterval: '')->toSchema()"),
            widget_unit_case('live_condition_false', ['OrdersOverview'], 'OrdersOverview::make()->live(condition: false)->toSchema()'),
            widget_unit_case('live_property_declared', ['LiveOrdersStats'], 'LiveOrdersStats::make()->toSchema()'),
            widget_unit_case('live_models_resolved', ['LiveOrdersStats', 'OrdersOverview'], "[LiveOrdersStats::make()->getLiveModels(), OrdersOverview::make()->live(['Fx\\\\Order', 'NotAClass', '\\\\Fx\\\\User'])->getLiveModels(), OrdersOverview::make()->record(Order::query()->find(1))->getLiveModels(), OrdersOverview::make()->getLiveModels()]"),
            widget_unit_case('allowed_column_spans', ['LibraryStats', 'PlainWidget'], "[LibraryStats::make()->getAllowedColumnSpans(), PlainWidget::make()->getAllowedColumnSpans(), PlainWidget::make()->allowedColumnSpans([1, 2, 'full'])->getAllowedColumnSpans()]"),
            widget_unit_case('library_label_and_description', ['LibraryStats', 'HeadingOnlyStats', 'PlainWidget', 'KpiStats'], '[LibraryStats::make()->getLibraryLabel(), LibraryStats::make()->getLibraryDescription(), HeadingOnlyStats::make()->getLibraryLabel(), HeadingOnlyStats::make()->getLibraryDescription(), PlainWidget::make()->getLibraryLabel(), PlainWidget::make()->getLibraryDescription(), KpiStats::make()->getLibraryLabel()]'),
            widget_unit_case('configure_using', ['PlainWidget'], "PlainWidget::configureUsing(fn (PlainWidget \$w) => \$w->columnSpan(3), during: fn () => PlainWidget::make()->toSchema())"),
        ]);
    },

    'stat' => function (): array {
        widget_boot();

        return widget_fixture(Widgets\StatsOverviewWidget\Stat::class, null, [
            widget_unit_case('minimal_int', [], "Stat::make('Orders', 120)->toSchema()"),
            widget_unit_case('float_value', [], "Stat::make('Ratio', 0.25)->toSchema()"),
            widget_unit_case('bool_value', [], "Stat::make('Paid', true)->toSchema()"),
            widget_unit_case('null_value_kept', [], "Stat::make('Refunds', null)->toSchema()"),
            widget_unit_case('null_value_placeholder', [], "Stat::make('Refunds', null)->placeholder('—')->toSchema()"),
            widget_unit_case('empty_string_placeholder', [], "Stat::make('Refunds', '')->placeholder('n/a')->toSchema()"),
            widget_unit_case('placeholder_ignored_when_value', [], "Stat::make('Refunds', 0)->placeholder('n/a')->toSchema()"),
            widget_unit_case('htmlable_value_stringified', [], "Stat::make('Revenue', new HtmlString('<b>\$1</b>'))->toSchema()"),
            widget_unit_case('stringable_value', [], "Stat::make('Revenue', str('x')->upper())->toSchema()"),
            widget_unit_case('htmlable_label', [], "Stat::make(new HtmlString('<i>Rev</i>'), 1)->toSchema()"),
            widget_unit_case('closure_label_value', [], "Stat::make(fn () => 'Label', fn () => 42)->toSchema()"),
            widget_unit_case('description_icon_color', [], "Stat::make('Revenue', '\$12,340')->description('+12%')->descriptionIcon('trending-up')->descriptionColor('success')->toSchema()"),
            widget_unit_case('description_icon_after_string', [], "Stat::make('A', 1)->description('x')->descriptionIcon('arrow-down', 'after')->toSchema()"),
            widget_unit_case('description_icon_after_enum', [], "Stat::make('A', 1)->descriptionIcon('arrow-down', IconPosition::After)->toSchema()"),
            widget_unit_case('description_icon_before_not_sent', [], "Stat::make('A', 1)->descriptionIcon('arrow-up', IconPosition::Before)->toSchema()"),
            widget_unit_case('description_icon_bad_position', [], "Stat::make('A', 1)->descriptionIcon('arrow-up', 'sideways')->toSchema()"),
            widget_unit_case('icon_alias_resolved', [], "return (function () { \\AlfaSix\\Alfakit\\Support\\Icons::register(['app::money' => 'banknote']); return Stat::make('A', 1)->icon('app::money')->descriptionIcon('app::money')->toSchema(); })();"),
            widget_unit_case('color_also_chart_color', [], "Stat::make('A', 1)->color('success')->chart([1, 2, 3])->toSchema()"),
            widget_unit_case('chart_color_override', [], "Stat::make('A', 1)->color('success')->chart([1, 2])->chartColor('danger')->toSchema()"),
            widget_unit_case('chart_keyed_becomes_list', [], "Stat::make('A', 1)->chart(['Jan' => 3, 'Feb' => 5, 'Mar' => 1.5])->toSchema()"),
            widget_unit_case('chart_gaps_reindexed', [], "Stat::make('A', 1)->chart([0 => 1, 2 => 3, 5 => 4])->toSchema()"),
            widget_unit_case('chart_closure', [], "Stat::make('A', 1)->chart(fn () => [4, 2])->toSchema()"),
            widget_unit_case('chart_empty_array', [], "Stat::make('A', 1)->chart([])->toSchema()"),
            widget_unit_case('url_new_tab', [], "Stat::make('A', 1)->url('https://example.com', true)->toSchema()"),
            widget_unit_case('url_unsafe_dropped', [], "Stat::make('A', 1)->url('javascript:alert(1)', true)->toSchema()"),
            widget_unit_case('extra_attributes', [], "Stat::make('A', 1)->extraAttributes(['class' => 'ring-1', 'data-x' => 'y'])->toSchema()"),
            widget_unit_case('everything', [], "Stat::make('Revenue', 1234)->placeholder('—')->description('Up')->descriptionIcon('trending-up', 'after')->descriptionColor('success')->color('primary')->icon('dollar-sign')->chart([1, 2])->chartColor('info')->url('/r')->extraAttributes(['id' => 'rev'])->toSchema()"),
            widget_unit_case('configure_using_placeholder', [], "Stat::configureUsing(fn (Stat \$s) => \$s->placeholder('—'), during: fn () => Stat::make('A', null)->toSchema())"),
        ]);
    },

    'stats-overview-widget' => function (): array {
        widget_boot();

        return widget_fixture(Widgets\StatsOverviewWidget::class, Widgets\Widget::class, [
            widget_unit_case('full', ['KpiStats'], 'KpiStats::make()->toSchema()'),
            widget_unit_case('responsive_columns_and_span', ['ResponsiveStats'], 'ResponsiveStats::make()->toSchema()'),
            widget_unit_case('no_stats', ['EmptyStats'], 'EmptyStats::make()->toSchema()'),
            widget_unit_case('lazy_placeholder', ['KpiStats'], 'KpiStats::make()->toLazySchema()'),
            widget_unit_case('reads_database', ['OrdersOverview'], 'OrdersOverview::make()->toSchema()'),
            widget_unit_case('make_properties', ['OrdersOverview'], "OrdersOverview::make(['status' => 'paid'])->columnSpan(1)->toSchema()"),
            widget_unit_case('live', ['LiveOrdersStats'], 'LiveOrdersStats::make()->toSchema()'),
        ]);
    },

    'chart-widget' => function () use ($id): array {
        widget_boot();
        $types = array_map(static fn (string $t): array => widget_unit_case('type_'.$t, [ucfirst($t).'TypeChart'], ucfirst($t).'TypeChart::make()->toSchema()'), CHART_TYPES);

        return widget_fixture(Widgets\ChartWidget::class, Widgets\Widget::class, [
            widget_unit_case('minimal_line', ['OrdersChart'], 'OrdersChart::make()->toSchema()'),
            ...$types,
            widget_unit_case('options_and_display', ['OptionsChart'], 'OptionsChart::make()->toSchema()'),
            widget_unit_case('lazy_placeholder', ['OptionsChart'], 'OptionsChart::make()->toLazySchema()'),
            widget_unit_case('select_filters_default_first', ['FilteredChart'], 'FilteredChart::make()->toSchema()'),
            widget_unit_case('select_filter_from_query', ['FilteredChart'], 'FilteredChart::make()->toSchema()', ['url' => 'http://localhost/admin?widgetFilters['.$id('FilteredChart').']=year']),
            widget_unit_case('select_filter_unknown_value_falls_back', ['FilteredChart'], 'FilteredChart::make()->toSchema()', ['url' => 'http://localhost/admin?widgetFilters['.$id('FilteredChart').']=decade']),
            widget_unit_case('select_filter_from_table_query_input', ['FilteredChart'], 'FilteredChart::make()->toSchema()', ['url' => 'http://localhost/admin/_alfakit/standalone/components', 'method' => 'POST', 'input' => ['tableQuery' => '?widgetFilters['.$id('FilteredChart').']=month']]),
            widget_unit_case('get_filter_without_filters', ['OrdersChart'], 'OrdersChart::make()->getFilter()'),
            widget_unit_case('empty_state_full', ['EmptyChart'], 'EmptyChart::make()->toSchema()'),
            widget_unit_case('empty_state_bare', ['BareEmptyChart'], 'BareEmptyChart::make()->toSchema()'),
            widget_unit_case('empty_state_view', ['EmptyViewChart'], 'EmptyViewChart::make()->toSchema()'),
            widget_unit_case('custom_is_empty', ['CustomEmptyChart'], 'CustomEmptyChart::make()->toSchema()'),
            widget_unit_case('empty_state_action_lookup', ['EmptyChart'], "[EmptyChart::make()->getAction('import')?->getName(), EmptyChart::make()->getAction('hiddenOne')?->getName(), EmptyChart::make()->getAction('missing')]"),
            widget_unit_case('assistive_content_text_escaped', ['AssistiveChart'], 'AssistiveChart::make()->toSchema()'),
            widget_unit_case('assistive_content_htmlable', ['AssistiveChart', 'AssistiveHtmlChart'], 'AssistiveHtmlChart::make()->toSchema()'),
            widget_unit_case('filters_schema_defaults', ['FormFiltersChart'], 'FormFiltersChart::make()->toSchema()'),
            widget_unit_case('filters_schema_from_query', ['FormFiltersChart'], 'FormFiltersChart::make()->toSchema()', ['url' => 'http://localhost/admin?chartFilters['.$id('FormFiltersChart').'][range]=w&chartFilters['.$id('FormFiltersChart').'][startDate]=2026-10-05&chartFilters['.$id('FormFiltersChart').'][unknown]=x']),
            widget_unit_case('filters_schema_invalid_query_falls_back', ['FormFiltersChart'], 'FormFiltersChart::make()->toSchema()', ['url' => 'http://localhost/admin?chartFilters['.$id('FormFiltersChart').'][range]=zzz']),
            widget_unit_case('filters_schema_other_widget_ignored', ['FormFiltersChart'], 'FormFiltersChart::make()->toSchema()', ['url' => 'http://localhost/admin?chartFilters[someone-else][range]=w']),
            widget_unit_case('filters_schema_deferred_trigger_actions', ['FormFiltersChart', 'DeferredFiltersChart'], 'DeferredFiltersChart::make()->toSchema()'),
            widget_unit_case('filters_property_after_schema', ['FormFiltersChart'], "return (function () { \$w = FormFiltersChart::make(); \$w->getFiltersSchema(); return \$w->filters; })();", ['url' => 'http://localhost/admin?chartFilters['.$id('FormFiltersChart').'][range]=w']),
            widget_unit_case('locale_de_trigger_labels', ['FormFiltersChart', 'DeferredFiltersChart'], 'DeferredFiltersChart::make()->toSchema()', ['locale' => 'de']),
        ]);
    },

    'table-widget' => function (): array {
        widget_boot();

        return widget_fixture(Widgets\TableWidget::class, Widgets\Widget::class, [
            widget_unit_case('table_widget', ['LatestOrders'], 'LatestOrders::make()->toSchema()'),
            widget_unit_case('lazy_placeholder', ['LatestOrders'], 'LatestOrders::make()->toLazySchema()'),
            widget_unit_case('live_moves_to_table', ['LatestOrders'], "LatestOrders::make()->live(debounce: 100)->toSchema()"),
        ], ['notes' => ['The `table` key is a full Table schema (see the tables fixtures); only the widget envelope is specific to TableWidget.']]);
    },

    'dashboard' => function () use ($id): array {
        $cases = [];
        $all = ['OrdersChart', 'OrdersOverview', 'HiddenStats', 'EagerMap', 'ResponsiveStats', 'KpiStats', 'SalesMap'];
        widget_boot();
        dashboard_declare();

        $cases[] = widget_http_case('panel_widgets_lazy_placeholders', ['KpiStats', 'OrdersChart', 'SalesMap', 'EagerMap', 'HiddenStats'],
            '->widgets([KpiStats::class, OrdersChart::class, SalesMap::class, EagerMap::class, HiddenStats::class])',
            fn ($http) => page_parts($http->inertia('/admin')), "GET /admin (Inertia)");

        $cases[] = widget_http_case('panel_widgets_deferred_lazy_load', ['KpiStats', 'OrdersChart', 'SalesMap', 'EagerMap'],
            '->widgets([KpiStats::class, OrdersChart::class, SalesMap::class, EagerMap::class])',
            function ($http) {
                $first = $http->inertia('/admin');

                return page_parts($http->partial('/admin', $first['page']['component'], 'alfakitLazy'));
            }, "GET /admin, then partial reload X-Inertia-Partial-Data: alfakitLazy");

        $cases[] = widget_http_case('partial_reload_renders_lazy_in_place', ['KpiStats', 'SalesMap'],
            '->widgets([KpiStats::class, SalesMap::class])',
            function ($http) {
                $first = $http->inertia('/admin');

                return page_parts($http->partial('/admin', $first['page']['component'], 'page'));
            }, "GET /admin, then partial reload X-Inertia-Partial-Data: page");

        $cases[] = widget_http_case('poll_widget', ['KpiStats', 'SalesMap'],
            '->widgets([KpiStats::class, SalesMap::class])',
            function ($http) use ($id) {
                $first = $http->inertia('/admin');

                return page_parts($http->partial('/admin', $first['page']['component'], 'alfakitPoll', ['X-Alfakit-Poll' => 'widget:'.$id('KpiStats').', widget:unknown']));
            }, "GET /admin, then partial reload alfakitPoll with X-Alfakit-Poll: widget:<KpiStats id>, widget:unknown");

        $cases[] = widget_http_case('dashboard_subclass_columns_header_footer_make_props', $all,
            '->pages([GridDashboard::class])',
            fn ($http) => page_parts($http->inertia('/admin')), 'GET /admin (Inertia)', [DASHBOARD_SOURCES['GridDashboard']]);

        $cases[] = widget_http_case('second_dashboard_route', ['KpiStats', 'OrdersChart'],
            '->widgets([OrdersChart::class])->pages([\\AlfaSix\\Alfakit\\Pages\\Dashboard::class, SalesDashboard::class])',
            fn ($http) => ['main' => page_parts($http->inertia('/admin')), 'sales' => page_parts($http->inertia('/admin/sales-dashboard'))],
            'GET /admin and GET /admin/sales-dashboard', [DASHBOARD_SOURCES['SalesDashboard']]);

        $cases[] = widget_http_case('no_widgets', [], '', fn ($http) => page_parts($http->inertia('/admin')), 'GET /admin');

        // Customizable dashboards.
        $cases[] = widget_http_case('customizable_default_layout', ['HeadingOnlyStats', 'EagerMap', 'LibraryStats', 'HiddenStats'],
            '->pages([CustomDashboard::class])->customizableDashboards()->availableDashboardWidgets([LibraryStats::class, HiddenStats::class])',
            fn ($http) => page_parts($http->inertia('/admin')), 'GET /admin', [DASHBOARD_SOURCES['CustomDashboard']]);

        $cases[] = widget_http_case('customizable_save_layout', ['HeadingOnlyStats', 'EagerMap', 'LibraryStats'],
            '->pages([CustomDashboard::class])->customizableDashboards()->availableDashboardWidgets([LibraryStats::class])',
            function ($http) use ($id) {
                $token = collect($http->inertia('/admin')['page']['props']['page']['content'])->firstWhere('type', 'Widgets')['customize']['token'];
                $layout = [
                    ['id' => $id('LibraryStats'), 'span' => 'full'],
                    ['id' => $id('EagerMap'), 'span' => 1, 'hidden' => true],
                    ['id' => $id('HeadingOnlyStats'), 'span' => 2],
                ];
                $saved = $http->postJson2('/admin/_alfakit/dashboard/layout', ['token' => $token, 'layout' => $layout]);
                $row = Fx\User::query()->find(1) ? \AlfaSix\Alfakit\Pages\Dashboard\Layouts\DashboardLayout::query()->first()?->only(['panel', 'dashboard', 'user_type', 'user_id', 'tenant_key', 'layout']) : null;

                return ['post' => $saved, 'stored_row' => $row, 'after' => page_parts($http->inertia('/admin'))];
            }, "GET /admin; POST /admin/_alfakit/dashboard/layout {token, layout:[{id:LibraryStats,span:'full'},{id:EagerMap,span:1,hidden:true},{id:HeadingOnlyStats,span:2}]}; GET /admin", [DASHBOARD_SOURCES['CustomDashboard']]);

        $cases[] = widget_http_case('customizable_layout_validation', ['HeadingOnlyStats', 'EagerMap'],
            '->pages([CustomDashboard::class])->customizableDashboards()',
            function ($http) use ($id) {
                $token = collect($http->inertia('/admin')['page']['props']['page']['content'])->firstWhere('type', 'Widgets')['customize']['token'];

                return [
                    'unknown_id' => $http->postJson2('/admin/_alfakit/dashboard/layout', ['token' => $token, 'layout' => [['id' => 'nope']]]),
                    'bad_span' => $http->postJson2('/admin/_alfakit/dashboard/layout', ['token' => $token, 'layout' => [['id' => $id('EagerMap'), 'span' => 'half']]]),
                    'not_a_list' => $http->postJson2('/admin/_alfakit/dashboard/layout', ['token' => $token, 'layout' => ['a' => 1]]),
                    'span_out_of_range_dropped' => $http->postJson2('/admin/_alfakit/dashboard/layout', ['token' => $token, 'layout' => [['id' => $id('EagerMap'), 'span' => 9], ['id' => $id('EagerMap'), 'span' => 1]]]),
                    'reset' => $http->postJson2('/admin/_alfakit/dashboard/layout', ['token' => $token, 'reset' => true]),
                ];
            }, 'POST /admin/_alfakit/dashboard/layout with invalid layouts, then {reset: true}', [DASHBOARD_SOURCES['CustomDashboard']]);

        $cases[] = widget_http_case('customizable_turned_off_per_dashboard', ['HeadingOnlyStats', 'EagerMap'],
            '->pages([CustomDashboard::class])->customizableDashboards()',
            function ($http) {
                Fx\Widgets\CustomDashboard::customizable(false);
                $out = page_parts($http->inertia('/admin'));
                Fx\Widgets\CustomDashboard::customizable(null);

                return $out;
            }, 'CustomDashboard::customizable(false); GET /admin', [DASHBOARD_SOURCES['CustomDashboard']]);

        // Dashboard filters.
        $form = [DASHBOARD_SOURCES['FormFilterDashboard']];
        $cases[] = widget_http_case('filters_form_session_empty', ['FilterAwareStats'],
            '->pages([FormFilterDashboard::class])',
            fn ($http) => page_parts($http->inertia('/admin')), 'GET /admin', $form);

        $cases[] = widget_http_case('filters_form_session_applied', ['FilterAwareStats'],
            '->pages([FormFilterDashboard::class])',
            function ($http) {
                $key = 'alfakit-dashboard-filters.admin.'.md5('Fx\\Widgets\\FormFilterDashboard');
                $http->withSession([$key => ['status' => 'paid', 'from' => '2026-01-01']]);

                return ['sessionKey' => $key, ...page_parts($http->inertia('/admin'))];
            }, "session['alfakit-dashboard-filters.admin.'.md5(FormFilterDashboard::class)] = {status: paid, from: 2026-01-01}; GET /admin", $form);

        $cases[] = widget_http_case('filters_form_apply_and_reset_actions', ['FilterAwareStats'],
            '->pages([FormFilterDashboard::class])',
            function ($http) {
                $token = $http->inertia('/admin')['page']['props']['page']['token'];
                $apply = $http->postJson2('/admin/_alfakit/actions', ['token' => $token, 'action' => 'applyFilters', 'data' => ['status' => 'paid', 'from' => '2026-02-03']], ['Referer' => 'http://localhost/admin']);
                $stored = session()->get('alfakit-dashboard-filters.admin.'.md5('Fx\\Widgets\\FormFilterDashboard'));
                $after = page_parts($http->inertia('/admin'));
                $reset = $http->postJson2('/admin/_alfakit/actions', ['token' => $token, 'action' => 'resetFilters'], ['Referer' => 'http://localhost/admin']);
                $invalid = $http->postJson2('/admin/_alfakit/actions', ['token' => $token, 'action' => 'applyFilters', 'data' => ['status' => 'deleted']]);

                return ['apply' => $apply, 'session_after_apply' => $stored, 'after_apply' => $after, 'reset' => $reset, 'invalid' => $invalid, 'session_after_reset' => session()->get('alfakit-dashboard-filters.admin.'.md5('Fx\\Widgets\\FormFilterDashboard'), '(missing)')];
            }, 'POST /admin/_alfakit/actions applyFilters {status: paid, from: 2026-02-03}; GET /admin; POST resetFilters; POST applyFilters {status: deleted}', $form);

        $cases[] = widget_http_case('filters_form_live_field', ['FilterAwareStats'],
            '->pages([LiveFormFilterDashboard::class])',
            fn ($http) => page_parts($http->inertia('/admin')), 'GET /admin', [...$form, DASHBOARD_SOURCES['LiveFormFilterDashboard']]);

        $cases[] = widget_http_case('filters_form_in_url', ['FilterAwareStats'],
            '->pages([UrlFormFilterDashboard::class])',
            function ($http) {
                $plain = page_parts($http->inertia('/admin?tab=x&filters[status]=paid&filters[0]=dropped&filters[from]=2026-01-01'));
                $token = $plain['page.content'] ? $http->inertia('/admin?tab=x')['page']['props']['page']['token'] : null;
                $apply = $http->postJson2('/admin/_alfakit/actions', ['token' => $token, 'action' => 'applyFilters', 'data' => ['status' => 'open', 'from' => '']], ['Referer' => 'http://localhost/admin?tab=x&filters[status]=paid']);
                $reset = $http->postJson2('/admin/_alfakit/actions', ['token' => $token, 'action' => 'resetFilters'], ['Referer' => 'http://localhost/admin?tab=x&filters[status]=paid']);
                $malformed = page_parts($http->inertia('/admin?filters=oops'));

                return ['with_query' => $plain, 'apply_redirect' => $apply, 'reset_redirect' => $reset, 'malformed' => $malformed];
            }, "GET /admin?tab=x&filters[status]=paid&filters[0]=dropped&filters[from]=2026-01-01; POST applyFilters {status: open, from: ''} (Referer ...?tab=x&filters[status]=paid); POST resetFilters; GET /admin?filters=oops", [...$form, DASHBOARD_SOURCES['UrlFormFilterDashboard']]);

        $cases[] = widget_http_case('filters_action_slide_over', ['FilterAwareStats'],
            '->pages([ActionFilterDashboard::class])',
            function ($http) {
                $empty = page_parts($http->inertia('/admin'));
                $key = 'alfakit-dashboard-filters.admin.'.md5('Fx\\Widgets\\ActionFilterDashboard');
                $http->withSession([$key => ['status' => 'paid', 'from' => null]]);

                return ['without_filters' => $empty, 'with_session_filters' => page_parts($http->inertia('/admin'))];
            }, 'GET /admin; session filters {status: paid, from: null}; GET /admin', [DASHBOARD_SOURCES['ActionFilterDashboard']]);

        // Charts and tables on a dashboard.
        $cases[] = widget_http_case('chart_and_table_widgets_with_query', ['LatestOrders', 'FilteredChart', 'FormFiltersChart'],
            '->pages([TableDashboard::class])',
            function ($http) use ($id) {
                $url = '/admin?widgetFilters['.$id('FilteredChart').']=month&chartFilters['.$id('FormFiltersChart').'][range]=w';
                $first = $http->inertia($url);

                return ['first' => page_parts($first), 'lazy' => page_parts($http->partial($url, $first['page']['component'], 'alfakitLazy'))];
            }, 'GET /admin?widgetFilters[<FilteredChart id>]=month&chartFilters[<FormFiltersChart id>][range]=w; partial alfakitLazy', [DASHBOARD_SOURCES['TableDashboard']]);

        $cases[] = widget_http_case('page_table_widget_on_list_page', ['OrderTableStats'],
            '->resources([OrderResource::class])',
            function ($http) {
                $parts = static fn (array $r): array => ['status' => $r['status'], 'headerWidgets' => collect($r['page']['props']['page']['content'] ?? [])->firstWhere('key', 'headerWidgets')];

                return [
                    'all' => $parts($http->inertia('/admin/orders')),
                    'search' => $parts($http->inertia('/admin/orders?search=0002')),
                    'filter' => $parts($http->inertia('/admin/orders?filters[currency][value]=EUR')),
                ];
            }, 'GET /admin/orders; GET /admin/orders?search=0002; GET /admin/orders?filters[currency][value]=EUR (header widgets block only)', [DASHBOARD_SOURCES['OrderResource']]);

        $cases[] = widget_http_case('live_widget_on_realtime_panel', ['LiveOrdersStats'],
            '->widgets([LiveOrdersStats::class])->realtime()',
            fn ($http) => page_parts($http->inertia('/admin')), 'GET /admin on a realtime() panel', []);

        return [
            'class' => Dashboard::class,
            'versions' => fx_versions(),
            'methods' => array_merge(...array_map(
                static fn (array $t): array => array_map(static fn (string $m): string => class_basename($t[0]).'::'.$m, fx_methods(...$t)),
                [
                    [Dashboard::class, \AlfaSix\Alfakit\Pages\Page::class, true, true],
                    [\AlfaSix\Alfakit\Pages\Concerns\HasWidgets::class, null, true],
                    [\AlfaSix\Alfakit\Pages\Dashboard\Concerns\HasFiltersForm::class, null, true, true],
                    [\AlfaSix\Alfakit\Pages\Dashboard\Concerns\HasFiltersAction::class, null, true, true],
                    [\AlfaSix\Alfakit\Pages\Dashboard\DashboardFilters::class, null, true],
                    [\AlfaSix\Alfakit\Pages\Dashboard\Actions\FilterAction::class, \AlfaSix\Alfakit\Actions\Action::class, true],
                    [\AlfaSix\Alfakit\Pages\Dashboard\Layouts\DashboardLayout::class, \Illuminate\Database\Eloquent\Model::class],
                    [\AlfaSix\Alfakit\Widgets\Concerns\InteractsWithPageFilters::class, null, true, true],
                    [\AlfaSix\Alfakit\Widgets\Concerns\InteractsWithPageTable::class, null, true, true],
                    [\AlfaSix\Alfakit\Widgets\ChartWidget\Concerns\HasFiltersSchema::class, null, true],
                ],
            )),
            'cases' => $cases,
            'normalised' => [],
        ];
    },
];

fx_main(__FILE__, $builders, $argv);
