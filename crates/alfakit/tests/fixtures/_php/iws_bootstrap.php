<?php

/*
 * Shared harness of the infolists/, widgets/ and state/ golden fixture generators.
 *
 * Boots a real Laravel app (Orchestra Testbench) around the PHP AlfaKit package, with an
 * in-memory SQLite database, a fixed clock, a fixed APP_KEY and a panel whose timezone
 * differs from the app's (Asia/Dubai vs UTC), so date conversion is visible.
 *
 *   ALFAKIT_PATH=/path/to/alfakit php generate.php            # every fixture of the folder
 *   ALFAKIT_PATH=/path/to/alfakit php generate.php text-entry # one fixture
 *
 * Each fixture file is produced in its own PHP process (static state such as
 * `configureUsing()`, `Dashboard::customizable()` and the NumberFormat caches would leak).
 */

declare(strict_types=1);

namespace {
    $alfakitPath = getenv('ALFAKIT_PATH') ?: '/Users/faizan/Herd/alfakit';
    require $alfakitPath.'/vendor/autoload.php';
    define('FX_ALFAKIT_PATH', $alfakitPath);
    define('FX_NOW', '2026-12-08 12:00:00');
}

namespace Fx {
    use AlfaSix\Alfakit\Contracts\CanAccessPanel;
    use AlfaSix\Alfakit\Panel;
    use AlfaSix\Alfakit\PanelProvider;
    use AlfaSix\Alfakit\Support\Contracts\HasColor;
    use AlfaSix\Alfakit\Support\Contracts\HasIcon;
    use AlfaSix\Alfakit\Support\Contracts\HasLabel;
    use Closure;
    use Illuminate\Database\Eloquent\Model;
    use Illuminate\Database\Eloquent\Relations\BelongsTo;
    use Illuminate\Database\Eloquent\Relations\BelongsToMany;
    use Illuminate\Database\Eloquent\Relations\HasMany;
    use Illuminate\Database\Eloquent\Relations\HasOne;
    use Illuminate\Foundation\Auth\User as BaseUser;

    enum Status: string implements HasColor, HasIcon, HasLabel
    {
        case Draft = 'draft';
        case Review = 'review';
        case Published = 'published';

        public function getLabel(): string
        {
            return match ($this) {
                self::Draft => 'Draft copy',
                self::Review => 'In review',
                self::Published => 'Live',
            };
        }

        public function getColor(): string
        {
            return match ($this) {
                self::Draft => 'gray',
                self::Review => 'warning',
                self::Published => 'success',
            };
        }

        public function getIcon(): string
        {
            return match ($this) {
                self::Draft => 'pencil',
                self::Review => 'eye',
                self::Published => 'circle-check',
            };
        }
    }

    /** Int-backed, no contracts: label is the headlined case name. */
    enum Priority: int
    {
        case Low = 1;
        case VeryHigh = 3;
    }

    /** Pure (unit) enum. */
    enum Size
    {
        case Small;
        case ExtraLarge;
    }

    class User extends BaseUser implements CanAccessPanel
    {
        protected $table = 'users';

        protected $guarded = [];

        protected $hidden = ['password', 'remember_token'];

        public function canAccessPanel(Panel $panel): bool
        {
            return true;
        }

        public function profile(): HasOne
        {
            return $this->hasOne(Profile::class);
        }
    }

    class Profile extends Model
    {
        protected $table = 'profiles';

        protected $guarded = [];
    }

    class Category extends Model
    {
        protected $table = 'categories';

        protected $guarded = [];
    }

    class Tag extends Model
    {
        protected $table = 'tags';

        protected $guarded = [];

        public function getColorAttribute(): string
        {
            return $this->name === 'php' ? 'info' : 'gray';
        }
    }

    class Order extends Model
    {
        protected $table = 'orders';

        protected $guarded = [];

        protected $hidden = ['secret'];

        protected function casts(): array
        {
            return [
                'status' => Status::class,
                'priority' => Priority::class,
                'is_paid' => 'boolean',
                'total_cents' => 'integer',
                'amount' => 'decimal:2',
                'ordered_on' => 'date',
                'shipped_at' => 'datetime',
                'paid_at' => 'immutable_datetime',
                'meta' => 'array',
                'tags_list' => 'array',
                'images' => 'array',
                'options' => 'collection',
                'payload' => 'json',
            ];
        }

        public function customer(): BelongsTo
        {
            return $this->belongsTo(User::class, 'customer_id');
        }

        public function category(): BelongsTo
        {
            return $this->belongsTo(Category::class);
        }

        public function tags(): BelongsToMany
        {
            return $this->belongsToMany(Tag::class, 'order_tag');
        }

        public function items(): HasMany
        {
            return $this->hasMany(OrderItem::class)->orderBy('sort');
        }

        public function note(): HasOne
        {
            return $this->hasOne(OrderNote::class);
        }
    }

    class OrderItem extends Model
    {
        protected $table = 'order_items';

        protected $guarded = [];

        protected function casts(): array
        {
            return ['price_cents' => 'integer', 'qty' => 'integer'];
        }

        public function order(): BelongsTo
        {
            return $this->belongsTo(Order::class);
        }
    }

    class OrderNote extends Model
    {
        protected $table = 'order_notes';

        protected $guarded = [];
    }

    /** Panel the fixtures run in: configured per app by `fx_app()`. */
    class FxPanelProvider extends PanelProvider
    {
        public static ?Closure $configure = null;

        public function panel(Panel $panel): Panel
        {
            $panel = $panel->default()->id('admin')->path('admin')->login()
                ->timezone('Asia/Dubai')->currency('USD')->pages([\AlfaSix\Alfakit\Pages\Dashboard::class]);

            return static::$configure !== null ? (static::$configure)($panel) : $panel;
        }
    }
}

namespace {
    use AlfaSix\Alfakit\AlfakitServiceProvider;
    use Illuminate\Support\Carbon;
    use Illuminate\Support\Facades\DB;
    use Illuminate\Support\Facades\Schema as DBSchema;
    use Inertia\ServiceProvider as InertiaServiceProvider;
    use Orchestra\Testbench\Foundation\Application;

    /**
     * A fresh application (new container, new in-memory database, seeded).
     */
    function fx_app(?Closure $configurePanel = null, array $config = []): Illuminate\Foundation\Application
    {
        Fx\FxPanelProvider::$configure = $configurePanel;

        $resolver = new class(AlfaSix\Alfakit\Tests\Support\IsolatedSkeleton::path(), null) extends Application
        {
            public static array $fxConfig = [];

            protected function defineEnvironment($app)
            {
                $app['config']->set('app.key', 'base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10=');
                $app['config']->set('app.debug', false);
                $app['config']->set('app.timezone', 'UTC');
                $app['config']->set('app.locale', 'en');
                $app['config']->set('app.url', 'http://localhost');
                $app['config']->set('database.default', 'testing');
                $app['config']->set('database.connections.testing', ['driver' => 'sqlite', 'database' => ':memory:', 'prefix' => '', 'foreign_key_constraints' => true]);
                $app['config']->set('auth.providers.users.model', Fx\User::class);
                $app['config']->set('session.driver', 'array');
                $app['config']->set('inertia.testing.ensure_pages_exist', false);
                $app['config']->set('alfakit.cache_path', sys_get_temp_dir().'/alfakit-iws-fixtures-cache');
                $app['config']->set('filesystems.default', 'public');
                $app['config']->set('filesystems.disks.public', ['driver' => 'local', 'root' => sys_get_temp_dir().'/alfakit-iws-public', 'url' => 'http://localhost/storage', 'visibility' => 'public']);
                $app['config']->set('filesystems.disks.private', ['driver' => 'local', 'root' => sys_get_temp_dir().'/alfakit-iws-private', 'serve' => true, 'visibility' => 'private']);

                foreach (static::$fxConfig as $key => $value) {
                    $app['config']->set($key, $value);
                }
            }
        };
        $resolver::$fxConfig = $config;

        $app = $resolver->configure(['extra' => ['providers' => [InertiaServiceProvider::class, AlfakitServiceProvider::class, Fx\FxPanelProvider::class]]])->createApplication();
        $app['env'] = 'production';

        Carbon::setTestNow(Carbon::parse(FX_NOW, 'UTC'));
        fx_migrate();

        return $app;
    }

    function fx_migrate(): void
    {
        DBSchema::create('users', function ($t): void {
            $t->id();
            $t->string('name');
            $t->string('email');
            $t->string('password');
            $t->rememberToken();
            $t->timestamps();
        });
        DBSchema::create('profiles', function ($t): void {
            $t->id();
            $t->foreignId('user_id');
            $t->string('bio')->nullable();
            $t->string('twitter')->nullable();
            $t->timestamps();
        });
        DBSchema::create('categories', function ($t): void {
            $t->id();
            $t->string('name');
            $t->timestamps();
        });
        DBSchema::create('tags', function ($t): void {
            $t->id();
            $t->string('name');
            $t->timestamps();
        });
        DBSchema::create('orders', function ($t): void {
            $t->id();
            $t->foreignId('customer_id')->nullable();
            $t->foreignId('category_id')->nullable();
            $t->string('number');
            $t->string('title')->nullable();
            $t->text('notes')->nullable();
            $t->string('status')->nullable();
            $t->unsignedTinyInteger('priority')->nullable();
            $t->string('size')->nullable();
            $t->boolean('is_paid')->default(false);
            $t->integer('total_cents')->nullable();
            $t->decimal('amount', 10, 2)->nullable();
            $t->string('currency', 3)->nullable();
            $t->float('ratio')->nullable();
            $t->date('ordered_on')->nullable();
            $t->dateTime('shipped_at')->nullable();
            $t->dateTime('paid_at')->nullable();
            $t->time('cutoff')->nullable();
            $t->json('meta')->nullable();
            $t->json('tags_list')->nullable();
            $t->json('images')->nullable();
            $t->json('options')->nullable();
            $t->json('payload')->nullable();
            $t->string('color')->nullable();
            $t->string('website')->nullable();
            $t->string('secret')->nullable();
            $t->timestamps();
        });
        DBSchema::create('order_tag', function ($t): void {
            $t->foreignId('order_id');
            $t->foreignId('tag_id');
        });
        DBSchema::create('order_items', function ($t): void {
            $t->id();
            $t->foreignId('order_id');
            $t->string('name');
            $t->integer('price_cents');
            $t->integer('qty')->default(1);
            $t->unsignedInteger('sort')->default(0);
            $t->timestamps();
        });
        DBSchema::create('order_notes', function ($t): void {
            $t->id();
            $t->foreignId('order_id');
            $t->text('body')->nullable();
            $t->timestamps();
        });
        (require FX_ALFAKIT_PATH.'/packages/alfakit/database/migrations/0001_01_01_000200_create_alfakit_dashboard_layouts_table.php')->up();
    }

    /**
     * The seeded records every fixture reads (ids are stable: 1, 2, …).
     *
     * @return array<string, mixed>
     */
    function fx_seed(): array
    {
        $ada = Fx\User::query()->create(['name' => 'Ada Lovelace', 'email' => 'ada@example.com', 'password' => 'secret']);
        $bob = Fx\User::query()->create(['name' => 'Bob', 'email' => 'bob@example.com', 'password' => 'secret']);
        Fx\Profile::query()->create(['user_id' => $ada->id, 'bio' => 'Analyst', 'twitter' => '@ada']);
        $books = Fx\Category::query()->create(['name' => 'Books']);
        $php = Fx\Tag::query()->create(['name' => 'php']);
        $rust = Fx\Tag::query()->create(['name' => 'rust']);
        $go = Fx\Tag::query()->create(['name' => 'go']);

        $order = Fx\Order::query()->create([
            'customer_id' => $ada->id,
            'category_id' => $books->id,
            'number' => 'ORD-0001',
            'title' => 'The quick brown fox jumps over the lazy dog',
            'notes' => "**Bold** note with <script>alert(1)</script> and <a href=\"javascript:alert(1)\" onclick=\"x()\">link</a>\n\n- one\n- two",
            'status' => 'review',
            'priority' => 3,
            'size' => 'ExtraLarge',
            'is_paid' => true,
            'total_cents' => 123456,
            'amount' => '1234.5',
            'currency' => 'EUR',
            'ratio' => 0.4567,
            'ordered_on' => '2026-03-01',
            'shipped_at' => '2026-03-02 22:30:00',
            'paid_at' => '2026-12-08 11:15:00',
            'cutoff' => '17:45:00',
            'meta' => ['color' => 'red', 'size' => 'XL', 'nested' => ['a' => 1]],
            'tags_list' => ['alpha', 'beta', 'gamma', 'delta', 'epsilon'],
            'images' => ['orders/a.png', 'orders/b.jpg', 'https://cdn.example.com/c.webp'],
            'options' => ['gift' => true, 'wrap' => 'blue'],
            'payload' => ['id' => 7, 'path' => '/a/b', 'name' => 'Zoë', 'list' => [1, 2.5, null]],
            'color' => '#ff8800',
            'website' => 'https://example.com/a?b=1',
            'secret' => 'do-not-leak',
        ]);
        $order->tags()->attach([$php->id, $rust->id, $go->id]);
        $order->items()->create(['name' => 'Book', 'price_cents' => 1999, 'qty' => 2, 'sort' => 1]);
        $order->items()->create(['name' => 'Pen', 'price_cents' => 250, 'qty' => 10, 'sort' => 2]);
        $order->note()->create(['body' => 'Leave at the door']);

        $empty = Fx\Order::query()->create(['number' => 'ORD-0002']);

        return [
            'ada' => $ada->fresh(),
            'bob' => $bob->fresh(),
            'order' => Fx\Order::query()->find($order->id),
            'empty' => Fx\Order::query()->find($empty->id),
        ];
    }

    /** The seed, described for fixture `context`. */
    function fx_seed_description(): array
    {
        return [
            'tables' => 'users(1 Ada Lovelace, 2 Bob), profiles(user 1: bio Analyst, twitter @ada), categories(1 Books), tags(1 php, 2 rust, 3 go), orders(1 ORD-0001 full, 2 ORD-0002 empty), order_tag(1:1,2,3), order_items(1 Book 1999c x2 sort1, 2 Pen 250c x10 sort2), order_notes(order 1)',
            'order_1_attributes' => [
                'customer_id' => 1, 'category_id' => 1, 'number' => 'ORD-0001', 'title' => 'The quick brown fox jumps over the lazy dog',
                'notes' => "**Bold** note with <script>alert(1)</script> and <a href=\"javascript:alert(1)\" onclick=\"x()\">link</a>\n\n- one\n- two",
                'status' => 'review (cast Fx\\Status)', 'priority' => '3 (cast Fx\\Priority int enum)', 'size' => 'ExtraLarge (no cast)',
                'is_paid' => 'true (boolean)', 'total_cents' => '123456 (integer)', 'amount' => "'1234.5' (decimal:2)", 'currency' => 'EUR', 'ratio' => 0.4567,
                'ordered_on' => '2026-03-01 (date)', 'shipped_at' => '2026-03-02 22:30:00 (datetime, stored UTC)', 'paid_at' => '2026-12-08 11:15:00 (immutable_datetime)', 'cutoff' => '17:45:00 (no cast)',
                'meta' => '{color:red,size:XL,nested:{a:1}} (array)', 'tags_list' => '[alpha,beta,gamma,delta,epsilon] (array)',
                'images' => '[orders/a.png, orders/b.jpg, https://cdn.example.com/c.webp] (array)', 'options' => '{gift:true,wrap:blue} (collection)',
                'payload' => "{id:7,path:'/a/b',name:'Zoë',list:[1,2.5,null]} (json)", 'color' => '#ff8800', 'website' => 'https://example.com/a?b=1', 'secret' => 'do-not-leak ($hidden)',
            ],
            'casts' => (new Fx\Order)->getCasts(),
        ];
    }

    function fx_context(array $extra = []): array
    {
        return [
            'now' => FX_NOW.' UTC',
            'app.timezone' => config('app.timezone'),
            'panel.timezone' => alfakit()->getCurrentPanel()?->getTimezone() ?? 'Asia/Dubai',
            'panel.currency' => alfakit()->getCurrentPanel()?->getCurrency() ?? 'USD',
            'locale' => app()->getLocale(),
            ...$extra,
        ];
    }

    function fx_use_panel(): AlfaSix\Alfakit\Panel
    {
        $panel = alfakit()->getPanel('admin');
        alfakit()->setCurrentPanel($panel);

        return $panel;
    }

    /**
     * Evaluate a PHP snippet with the fixtures' imports, `$r` (array of seeded records) and
     * any `$vars` in scope. The snippet is an expression unless a line starts with `return`.
     */
    function fx_eval(string $php, array $vars = []): mixed
    {
        $uses = <<<'PHP'
namespace Fx;
use AlfaSix\Alfakit\Infolists\Components\{CodeEntry, ColorEntry, Entry, IconEntry, ImageEntry, KeyValueEntry, RepeatableEntry, TextEntry, ViewEntry};
use AlfaSix\Alfakit\Infolists\Components\RepeatableEntry\TableColumn;
use AlfaSix\Alfakit\Forms\Components\{Builder, Checkbox, CheckboxList, ColorPicker, DatePicker, DateTimePicker, Hidden, KeyValue, MarkdownEditor, MoneyInput, Radio, Repeater, RichEditor, Select, Slider, TagsInput, Textarea, TextInput, TimePicker, Toggle, ToggleButtons};
use AlfaSix\Alfakit\Schemas\Components\{Group, Section, Text};
use AlfaSix\Alfakit\Schemas\Schema;
use AlfaSix\Alfakit\Actions\Action;
use AlfaSix\Alfakit\Support\Enums\{Alignment, IconPosition, Color};
use AlfaSix\Alfakit\Widgets\{Widget, ChartWidget, StatsOverviewWidget, TableWidget};
use AlfaSix\Alfakit\Widgets\StatsOverviewWidget\Stat;
use AlfaSix\Alfakit\Support\{Currency, NumberFormat, Html, Url, RecordState};
use Illuminate\Support\HtmlString;
use Illuminate\Support\Carbon;
PHP;
        extract($vars);
        // Statements when a line starts with `return`, else one expression.
        $body = preg_match('/^\s*return\s/m', $php) === 1 ? $php : 'return '.$php.';';

        return eval($uses."\n".$body);
    }

    /**
     * Public API of a class as PHP signatures: methods declared on the class itself or its
     * traits, and on ancestors up to (excluding) `$stopAt`. Includes protected methods when
     * `$withProtected` (widget hooks), and properties when `$withProperties`.
     *
     * @return list<string>
     */
    function fx_methods(string $class, ?string $stopAt = null, bool $withProtected = false, bool $withProperties = false): array
    {
        $out = [];
        $classes = [];
        $ref = new ReflectionClass($class);

        while ($ref !== false && ($stopAt === null || $ref->getName() !== $stopAt)) {
            $classes[] = $ref->getName();
            $ref = $ref->getParentClass();
        }

        $ref = new ReflectionClass($class);
        $filter = ReflectionMethod::IS_PUBLIC | ($withProtected ? ReflectionMethod::IS_PROTECTED : 0);

        foreach ($ref->getMethods($filter) as $method) {
            if (! in_array($method->getDeclaringClass()->getName(), $classes, true) || str_starts_with($method->getName(), '__')) {
                continue;
            }

            $params = array_map(static function (ReflectionParameter $p): string {
                $s = ($p->hasType() ? fx_type($p->getType()).' ' : '').($p->isVariadic() ? '...' : '').'$'.$p->getName();

                if ($p->isDefaultValueAvailable()) {
                    $s .= ' = '.($p->isDefaultValueConstant() ? $p->getDefaultValueConstantName() : fx_export($p->getDefaultValue()));
                }

                return $s;
            }, $method->getParameters());

            $sig = ($method->isProtected() ? 'protected ' : 'public ').($method->isStatic() ? 'static ' : '').'function '.$method->getName().'('.implode(', ', $params).')';

            if ($method->hasReturnType()) {
                $sig .= ': '.fx_type($method->getReturnType());
            }

            $file = (string) $method->getFileName();
            $where = str_contains($file, '/src/') ? substr($file, strpos($file, '/src/') + 5) : basename($file);
            $sig .= '  // '.$where.':'.$method->getStartLine();

            $out[] = $sig;
        }

        if ($withProperties) {
            foreach ($ref->getProperties() as $property) {
                if (! in_array($property->getDeclaringClass()->getName(), $classes, true)) {
                    continue;
                }

                $s = ($property->isPublic() ? 'public ' : ($property->isProtected() ? 'protected ' : 'private ')).($property->isStatic() ? 'static ' : '').($property->hasType() ? fx_type($property->getType()).' ' : '').'$'.$property->getName();

                if ($property->hasDefaultValue()) {
                    $s .= ' = '.fx_export($property->getDefaultValue());
                }

                $out[] = $s.'  // property';
            }
        }

        sort($out);

        return $out;
    }

    function fx_trait_of(ReflectionMethod $method): ?string
    {
        $class = $method->getDeclaringClass();

        foreach (fx_all_traits($class) as $trait) {
            if ($trait->hasMethod($method->getName()) && $trait->getMethod($method->getName())->getFileName() === $method->getFileName()
                && $trait->getMethod($method->getName())->getStartLine() === $method->getStartLine()) {
                return $trait->getShortName();
            }
        }

        return null;
    }

    /** @return list<ReflectionClass> */
    function fx_all_traits(ReflectionClass $class): array
    {
        $out = [];

        foreach ($class->getTraits() as $trait) {
            $out[] = $trait;
            array_push($out, ...fx_all_traits($trait));
        }

        return $out;
    }

    function fx_type(ReflectionType $type): string
    {
        $s = (string) $type;

        return preg_replace_callback('/[A-Za-z_\\\\]+/', static fn (array $m): string => str_contains($m[0], '\\') ? class_basename($m[0]) : $m[0], $s) ?? $s;
    }

    function fx_export(mixed $value): string
    {
        return match (true) {
            $value === null => 'null',
            is_bool($value) => $value ? 'true' : 'false',
            is_string($value) => "'".$value."'",
            is_array($value) => $value === [] ? '[]' : json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
            is_object($value) => $value::class,
            default => (string) $value,
        };
    }

    /**
     * Replace values that differ on every run (encrypted tokens, CSRF, temp skeleton path).
     *
     * @return array{0: mixed, 1: list<string>}
     */
    function fx_normalise(mixed $value, string $path = '$'): array
    {
        $paths = [];

        if (is_array($value)) {
            foreach ($value as $key => $item) {
                [$value[$key], $sub] = fx_normalise($item, $path.'.'.$key);
                array_push($paths, ...$sub);
            }

            return [$value, $paths];
        }

        if (is_string($value)) {
            // Laravel encrypted payloads: base64 of {"iv":…,"value":…,"mac":…}.
            if (preg_match('/^eyJpdiI6[A-Za-z0-9+\/=]+$/', $value) === 1) {
                return ['<encrypted>', [$path]];
            }

            if (str_contains($value, sys_get_temp_dir()) || str_contains($value, FX_ALFAKIT_PATH)) {
                return [str_replace([sys_get_temp_dir(), FX_ALFAKIT_PATH], ['<tmp>', '<alfakit>'], $value), [$path]];
            }

            // Session-bound CSRF tokens and similar random strings.
            if (preg_match('/^[A-Za-z0-9]{40}$/', $value) === 1 && str_ends_with($path, 'csrf')) {
                return ['<csrf>', [$path]];
            }
        }

        return [$value, $paths];
    }

    /**
     * Decode JSON keeping `{}` (an empty object) distinct from `[]`: objects become arrays,
     * except empty ones, which stay `stdClass` and encode back as `{}`.
     */
    function fx_json_decode(string $json): mixed
    {
        $convert = static function (mixed $value) use (&$convert): mixed {
            if ($value instanceof stdClass) {
                $array = get_object_vars($value);

                return $array === [] ? $value : array_map($convert, $array);
            }

            return is_array($value) ? array_map($convert, $value) : $value;
        };

        return $convert(json_decode($json, false));
    }

    /**
     * A test HTTP client on the current app (Laravel's request helpers, no PHPUnit).
     */
    function fx_http(): object
    {
        return new class(app())
        {
            use Illuminate\Foundation\Testing\Concerns\InteractsWithAuthentication;
            use Illuminate\Foundation\Testing\Concerns\InteractsWithSession;
            use Illuminate\Foundation\Testing\Concerns\MakesHttpRequests;

            public function __construct(public $app) {}

            /** Inertia visit; returns the decoded page object. */
            public function inertia(string $url, array $headers = []): array
            {
                $response = $this->flushHeaders()->withHeaders(['X-Inertia' => 'true', 'X-Inertia-Version' => '', 'Accept' => 'text/html, application/xhtml+xml', 'X-Requested-With' => 'XMLHttpRequest', ...$headers])->get($url);

                return ['status' => $response->getStatusCode(), 'page' => fx_json_decode((string) $response->getContent()), 'location' => $response->headers->get('Location')];
            }

            /** Inertia partial reload of `$only` props. */
            public function partial(string $url, string $component, string $only, array $headers = []): array
            {
                return $this->inertia($url, ['X-Inertia-Partial-Component' => $component, 'X-Inertia-Partial-Data' => $only, ...$headers]);
            }

            public function postJson2(string $url, array $data, array $headers = []): array
            {
                $response = $this->flushHeaders()->withHeaders(['X-Inertia' => 'true', 'X-Inertia-Version' => '', 'Accept' => 'application/json', 'X-Requested-With' => 'XMLHttpRequest', ...$headers])->post($url, $data);

                return ['status' => $response->getStatusCode(), 'body' => fx_json_decode((string) $response->getContent()) ?? (string) $response->getContent(), 'location' => $response->headers->get('Location')];
            }
        };
    }

    /** Types of a dehydrated value, recursively (`int`, `float`, `string`, `bool`, `null`, `array`, class). */
    function fx_types(mixed $value): mixed
    {
        if (is_array($value)) {
            return array_map(fx_types(...), $value) ?: 'array(empty)';
        }

        return get_debug_type($value);
    }

    /**
     * @param  array<string, mixed>  $fixture
     */
    function fx_write(string $dir, string $name, array $fixture): void
    {
        $normalised = [];

        foreach ($fixture['cases'] as $index => $case) {
            [$fixture['cases'][$index]['json'], $paths] = fx_normalise($case['json']);

            foreach ($paths as $p) {
                $normalised[] = $case['name'].': '.$p;
            }
        }

        $fixture['normalised'] = [...($fixture['normalised'] ?? []), ...$normalised];

        // Non-ASCII escaped on purpose: ICU output holds U+00A0, U+202F and bidi marks.
        // No JSON_PRESERVE_ZERO_FRACTION: the wire (Inertia, JsonResponse) prints 2.0 as 2.
        $json = json_encode(array_filter($fixture, static fn ($v) => $v !== null), JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR);
        file_put_contents($dir.'/'.$name.'.json', $json."\n");
        fwrite(STDERR, sprintf("%-40s %3d cases\n", $name.'.json', count($fixture['cases'])));
    }

    /**
     * Run every fixture builder in its own process (or the one named on the command line).
     *
     * @param  array<string, Closure(): array<string, mixed>>  $builders
     */
    function fx_main(string $script, array $builders, array $argv): void
    {
        $dir = dirname($script);

        if (isset($argv[1])) {
            if (! isset($builders[$argv[1]])) {
                fwrite(STDERR, "Unknown fixture {$argv[1]}\n");
                exit(1);
            }

            fx_write($dir, $argv[1], $builders[$argv[1]]());
            exit(0);
        }

        $failed = 0;

        foreach (array_keys($builders) as $name) {
            passthru(escapeshellarg(PHP_BINARY).' -d memory_limit=1G '.escapeshellarg($script).' '.escapeshellarg($name), $code);
            $failed += $code === 0 ? 0 : 1;
        }

        exit($failed === 0 ? 0 : 1);
    }

    /** Versions the strings depend on (ICU for numbers/money, Carbon for dates). */
    function fx_versions(): array
    {
        return [
            'php' => PHP_VERSION,
            'icu' => INTL_ICU_VERSION,
            'carbon' => Composer\InstalledVersions::getPrettyVersion('nesbot/carbon'),
            'laravel' => Composer\InstalledVersions::getPrettyVersion('laravel/framework'),
            'alfakit_head' => trim((string) shell_exec('git -C '.escapeshellarg(FX_ALFAKIT_PATH).' rev-parse --short HEAD')),
            // Uncommitted changes to the package source when the fixtures were generated.
            'alfakit_dirty_src' => array_values(array_filter(explode("\n", trim((string) shell_exec('git -C '.escapeshellarg(FX_ALFAKIT_PATH).' status --porcelain -- packages/alfakit/src'))))) ?: null,
        ];
    }
}
