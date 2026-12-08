<?php

/**
 * Shared harness for the golden-fixture generators in ../{actions,pages,panel,endpoints}/generate.php.
 *
 * Boots the PHP AlfaKit package in-process (Orchestra Testbench, like packages/alfakit/tests),
 * with its own SQLite schema and models (namespace Fx, defined below), runs each case in a
 * fresh application, normalises what is not deterministic and writes one JSON file per class
 * or endpoint.
 *
 *   ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/<folder>/generate.php
 *
 * Determinism: time is frozen at 2026-01-01 12:00:00 UTC, UUIDs/ULIDs come from a counter,
 * `Str::random()` from a seeded generator, app.key is the fixed key below.
 */

declare(strict_types=1);

namespace {
    $alfakitPath = getenv('ALFAKIT_PATH') ?: '/Users/faizan/Herd/alfakit';
    define('FX_ALFAKIT', rtrim($alfakitPath, '/'));
    define('FX_SRC', FX_ALFAKIT.'/packages/alfakit/src');
    require FX_ALFAKIT.'/vendor/autoload.php';
    error_reporting(E_ALL & ~E_DEPRECATED);
    ini_set('zend.assertions', '0');
    // Testbench's tearDown reads PHPUnit's configuration registry: give it the defaults.
    $fxEmitter = \PHPUnit\Event\Facade::emitter();
    \PHPUnit\TextUI\Configuration\Registry::init(
        (new \PHPUnit\TextUI\CliArguments\Builder($fxEmitter))->fromParameters([]),
        \PHPUnit\TextUI\XmlConfiguration\DefaultConfiguration::create(),
        $fxEmitter,
    );
}

namespace Fx {
    use Illuminate\Database\Eloquent\Model;
    use Illuminate\Database\Eloquent\Relations\BelongsTo;
    use Illuminate\Database\Eloquent\Relations\BelongsToMany;
    use Illuminate\Database\Eloquent\Relations\HasMany;
    use Illuminate\Database\Eloquent\SoftDeletes;
    use Illuminate\Foundation\Auth\User as Authenticatable;
    use Illuminate\Notifications\Notifiable;

    class User extends Authenticatable
    {
        use Notifiable;

        protected $table = 'users';

        protected $guarded = [];

        protected $hidden = ['password', 'remember_token'];

        protected function casts(): array
        {
            return ['password' => 'hashed', 'email_verified_at' => 'datetime'];
        }

        public function teams(): BelongsToMany
        {
            return $this->belongsToMany(Team::class, 'team_user');
        }
    }

    class Category extends Model
    {
        protected $table = 'fx_categories';

        protected $guarded = [];

        public function posts(): HasMany
        {
            return $this->hasMany(Post::class, 'category_id');
        }
    }

    class Tag extends Model
    {
        protected $table = 'fx_tags';

        protected $guarded = [];
    }

    class Post extends Model
    {
        use SoftDeletes;

        protected $table = 'fx_posts';

        protected $guarded = [];

        protected function casts(): array
        {
            return ['is_published' => 'boolean', 'published_at' => 'datetime', 'rating' => 'integer'];
        }

        public function category(): BelongsTo
        {
            return $this->belongsTo(Category::class, 'category_id');
        }

        public function author(): BelongsTo
        {
            return $this->belongsTo(User::class, 'author_id');
        }

        public function tags(): BelongsToMany
        {
            return $this->belongsToMany(Tag::class, 'fx_post_tag', 'post_id', 'tag_id')->withPivot('note');
        }

        public function comments(): HasMany
        {
            return $this->hasMany(Comment::class, 'post_id');
        }
    }

    class Comment extends Model
    {
        protected $table = 'fx_comments';

        protected $guarded = [];

        public function post(): BelongsTo
        {
            return $this->belongsTo(Post::class, 'post_id');
        }
    }

    class Team extends Model
    {
        protected $table = 'teams';

        protected $guarded = [];

        public function users(): BelongsToMany
        {
            return $this->belongsToMany(User::class, 'team_user');
        }
    }
}

namespace {
    use AlfaSix\Alfakit\Panel;
    use Illuminate\Database\Schema\Blueprint;
    use Illuminate\Routing\Router;
    use Illuminate\Support\Carbon;
    use Illuminate\Support\Facades\Crypt;
    use Illuminate\Support\Facades\Schema;
    use Illuminate\Support\Str;
    use Illuminate\Testing\TestResponse;

    /** The schema every case starts from (SQLite in memory). */
    const FX_SCHEMA_SOURCE = <<<'PHP'
\Illuminate\Support\Facades\Schema::create('users', function (\Illuminate\Database\Schema\Blueprint $t) { $t->id(); $t->string('name'); $t->string('email')->unique(); $t->timestamp('email_verified_at')->nullable(); $t->string('password'); $t->string('locale')->nullable(); $t->text('app_authentication_secret')->nullable(); $t->text('app_authentication_recovery_codes')->nullable(); $t->boolean('has_email_authentication')->default(false); $t->rememberToken(); $t->timestamps(); });
\Illuminate\Support\Facades\Schema::create('password_reset_tokens', function (\Illuminate\Database\Schema\Blueprint $t) { $t->string('email')->primary(); $t->string('token'); $t->timestamp('created_at')->nullable(); });
\Illuminate\Support\Facades\Schema::create('notifications', function (\Illuminate\Database\Schema\Blueprint $t) { $t->uuid('id')->primary(); $t->string('type'); $t->morphs('notifiable'); $t->text('data'); $t->timestamp('read_at')->nullable(); $t->timestamps(); });
\Illuminate\Support\Facades\Schema::create('fx_categories', function (\Illuminate\Database\Schema\Blueprint $t) { $t->id(); $t->string('name'); $t->timestamps(); });
\Illuminate\Support\Facades\Schema::create('fx_tags', function (\Illuminate\Database\Schema\Blueprint $t) { $t->id(); $t->string('name'); $t->timestamps(); });
\Illuminate\Support\Facades\Schema::create('fx_posts', function (\Illuminate\Database\Schema\Blueprint $t) { $t->id(); $t->string('title'); $t->string('slug')->nullable(); $t->text('body')->nullable(); $t->string('status')->default('draft'); $t->boolean('is_published')->default(false); $t->integer('rating')->nullable(); $t->foreignId('category_id')->nullable(); $t->foreignId('author_id')->nullable(); $t->timestamp('published_at')->nullable(); $t->timestamps(); $t->softDeletes(); });
\Illuminate\Support\Facades\Schema::create('fx_post_tag', function (\Illuminate\Database\Schema\Blueprint $t) { $t->foreignId('post_id'); $t->foreignId('tag_id'); $t->string('note')->nullable(); });
\Illuminate\Support\Facades\Schema::create('fx_comments', function (\Illuminate\Database\Schema\Blueprint $t) { $t->id(); $t->foreignId('post_id')->nullable(); $t->text('body'); $t->timestamps(); });
\Illuminate\Support\Facades\Schema::create('teams', function (\Illuminate\Database\Schema\Blueprint $t) { $t->id(); $t->string('name'); $t->string('slug')->unique(); $t->timestamps(); });
\Illuminate\Support\Facades\Schema::create('team_user', function (\Illuminate\Database\Schema\Blueprint $t) { $t->foreignId('team_id'); $t->foreignId('user_id'); });
PHP;

    /** Records every alfakit:: key resolved through the translator. */
    final class FxRecordingTranslator extends \Illuminate\Translation\Translator
    {
        /** @var array<string, true> */
        public array $fxRecorded = [];

        public function get($key, array $replace = [], $locale = null, $fallback = true)
        {
            if (is_string($key) && str_starts_with($key, 'alfakit::')) {
                $this->fxRecorded[$key] = true;
            }

            return parent::get($key, $replace, $locale, $fallback);
        }

        public function choice($key, $number, array $replace = [], $locale = null)
        {
            if (is_string($key) && str_starts_with($key, 'alfakit::')) {
                $this->fxRecorded[$key] = true;
            }

            return parent::choice($key, $number, $replace, $locale);
        }
    }

    final class FixtureApp extends \AlfaSix\Alfakit\Tests\TestCase
    {
        public static int $sequence = 0;

        public function boot(): void
        {
            $this->setUp();
            Carbon::setTestNow(Carbon::parse('2026-01-01 12:00:00', 'UTC'));
            \Illuminate\Support\Facades\Date::setTestNow(Carbon::parse('2026-01-01 12:00:00', 'UTC'));
            $uuid = 0;
            Str::createUuidsUsing(static function () use (&$uuid) {
                $uuid++;

                return \Ramsey\Uuid\Uuid::fromString(sprintf('00000000-0000-4000-8000-%012d', $uuid));
            });
            Str::createUlidsUsing(static function () use (&$uuid) {
                $uuid++;

                return new \Symfony\Component\Uid\Ulid(sprintf('01JG%022d', $uuid));
            });
            $random = 0;
            Str::createRandomStringsUsing(static function (int $length) use (&$random): string {
                $random++;
                $out = '';
                $i = 0;
                while (strlen($out) < $length) {
                    $out .= hash('sha256', "fx-random-{$random}-".$i++);
                }

                return substr($out, 0, $length);
            });
            eval(FX_SCHEMA_SOURCE);
            $old = $this->app['translator'];
            $spy = new FxRecordingTranslator($old->getLoader(), $old->getLocale());
            $spy->setFallback($old->getFallback());
            $this->app->instance('translator', $spy);
            \Illuminate\Support\Facades\Facade::clearResolvedInstance('translator');
        }

        public function down(): void
        {
            Str::createUuidsNormally();
            Str::createUlidsNormally();
            Str::createRandomStringsNormally();
            $this->tearDown();
        }

        public function testNothing(): void {}

        protected function getPackageProviders($app): array
        {
            return [\Inertia\ServiceProvider::class, \AlfaSix\Alfakit\AlfakitServiceProvider::class];
        }

        protected function defineEnvironment($app): void
        {
            parent::defineEnvironment($app);
            $app['config']->set('auth.providers.users.model', \Fx\User::class);
            $app['config']->set('app.url', 'http://localhost');
            $app['config']->set('app.timezone', 'UTC');
            $app['config']->set('session.driver', 'array');
        }

        protected function defineDatabaseMigrations(): void
        {
            $this->loadMigrationsFrom(FX_ALFAKIT.'/packages/alfakit/database/migrations');
        }

        /** @param array<string, mixed> $headers */
        public function fxRequest(string $method, string $url, array $data = [], array $headers = [], bool $inertia = true, bool $json = false): TestResponse
        {
            $base = [];
            if ($inertia) {
                $base = ['X-Inertia' => 'true', 'X-Inertia-Version' => ''];
            }
            if ($json) {
                $base['Accept'] = 'application/json';
            }
            $headers = [...$base, ...$headers];
            $method = strtoupper($method);

            return match ($method) {
                'GET' => $this->get($url, $headers),
                default => $this->call($method, $url, $data, [], [], $this->transformHeadersToServerVars($headers), $json ? json_encode($data) : null),
            };
        }
    }

    // ------------------------------------------------------------------ app lifecycle

    function fx_app(): FixtureApp
    {
        $app = new FixtureApp('testNothing');
        $app->boot();

        return $app;
    }

    /**
     * Register a panel (and its routes) the way the package test helper Panels::register does.
     */
    function fx_panel(string $id, ?Closure $configure = null, bool $default = true): Panel
    {
        $panel = Panel::make($id)->id($id)->path($id)->middleware(['web']);
        if ($default) {
            $panel->default();
        }
        $panel = ($configure ?? static fn (Panel $p): Panel => $p)($panel);
        alfakit()->registerPanel($panel);
        $router = app(Router::class);
        $panel->registerRoutes($router);
        $router->getRoutes()->refreshNameLookups();
        $router->getRoutes()->refreshActionLookups();

        return $panel;
    }

    /** Make the panel current outside a request (for direct toSchema() calls). */
    function fx_current(Panel $panel): Panel
    {
        alfakit()->setCurrentPanel($panel);
        $panel->boot();

        return $panel;
    }

    function fx_user(array $attributes = []): \Fx\User
    {
        return \Fx\User::query()->create([
            'name' => 'Ada Admin',
            'email' => 'ada@example.com',
            'password' => 'password',
            'email_verified_at' => now(),
            ...$attributes,
        ]);
    }

    // ------------------------------------------------------------------ capture

    /** Encode a PHP value exactly as a Laravel JSON/Inertia response would, then decode it keeping {} vs []. */
    function fx_wire(mixed $value): mixed
    {
        return json_decode(json_encode($value, JSON_THROW_ON_ERROR), false, 512, JSON_THROW_ON_ERROR);
    }

    /**
     * What a response sent: status, the headers that matter, the decoded body, the flash
     * data and Inertia session keys it left.
     *
     * @return array<string, mixed>
     */
    function fx_capture(TestResponse $response): array
    {
        $base = $response->baseResponse;
        $headers = [];
        foreach (['Location', 'X-Inertia', 'X-Inertia-Location', 'X-Inertia-Redirect', 'Content-Type', 'Content-Disposition', 'Content-Language', 'Vary', 'Retry-After', 'X-RateLimit-Limit', 'X-RateLimit-Remaining', 'Server-Timing'] as $name) {
            if ($base->headers->has($name)) {
                $headers[$name] = $base->headers->get($name);
            }
        }
        if (isset($headers['Server-Timing'])) {
            fx_note('Server-Timing header (debug panel / dev tools) duration replaced by "<ms>"');
            $headers['Server-Timing'] = preg_replace('/dur=[0-9.]+/', 'dur=<ms>', (string) $headers['Server-Timing']);
        }
        $content = $base instanceof \Symfony\Component\HttpFoundation\StreamedResponse || $base instanceof \Symfony\Component\HttpFoundation\BinaryFileResponse ? null : $base->getContent();
        if ($content === null && $base instanceof \Symfony\Component\HttpFoundation\StreamedResponse) {
            ob_start();
            $base->sendContent();
            $content = ob_get_clean();
        }
        $body = null;
        $type = (string) $base->headers->get('Content-Type');
        if (is_string($content) && $content !== '') {
            $decoded = json_decode($content, false);
            $body = json_last_error() === JSON_ERROR_NONE && (str_contains($type, 'json') || $base->headers->has('X-Inertia')) ? $decoded : (strlen($content) > 2000 ? substr($content, 0, 2000).'…' : $content);
        }
        $session = app('session.store');
        $flash = [];
        foreach ((array) $session->get('_flash.new', []) as $key) {
            $flash[$key] = $session->get($key);
        }
        foreach (['errors'] as $key) {
            if ($session->has($key)) {
                $bag = $session->get($key);
                $flash[$key] = $bag instanceof \Illuminate\Support\ViewErrorBag ? array_map(static fn ($b) => $b->getMessages(), $bag->getBags()) : $bag;
            }
        }

        return array_filter([
            'status' => $base->getStatusCode(),
            'headers' => $headers ?: null,
            'body' => $body,
            'flash' => $flash ? fx_wire($flash) : null,
        ], static fn ($v) => $v !== null);
    }

    // ------------------------------------------------------------------ normalisation

    /** Values replaced by placeholders, per fixture file (filled while normalising). */
    $GLOBALS['fx_normalised'] = [];

    function fx_note(string $what): void
    {
        $GLOBALS['fx_normalised'][$what] = true;
    }

    /** Try to read a Laravel `Crypt::encryptString()` payload; return the plaintext or null. */
    function fx_decrypt(string $value): ?string
    {
        if (strlen($value) < 80 || ! preg_match('/^[A-Za-z0-9+\/=]+$/', $value)) {
            return null;
        }
        $json = json_decode((string) base64_decode($value, true), true);
        if (! is_array($json) || ! isset($json['iv'], $json['value'], $json['mac'])) {
            return null;
        }
        try {
            return Crypt::decryptString($value);
        } catch (\Throwable) {
            try {
                return (string) json_encode(Crypt::decrypt($value));
            } catch (\Throwable) {
                return '<undecryptable>';
            }
        }
    }

    /**
     * Replace non-deterministic values with placeholders. Encrypted tokens become "<token#n>"
     * and their decrypted payload is collected in $tokens.
     *
     * @param  array<string, mixed>  $tokens
     */
    function fx_normalise(mixed $value, array &$tokens, string $path = '', array $options = []): mixed
    {
        if (is_object($value)) {
            $out = new \stdClass;
            foreach (get_object_vars($value) as $k => $v) {
                $k = (string) $k;
                if (($options['strip_translations'] ?? true) && $k === 'translations' && str_ends_with($path, 'alfakit') && is_object($v) && count(get_object_vars($v)) > 20) {
                    fx_note('props.alfakit.translations: the full ui.php bundle (see panel/translations.json) replaced by "<translations>"');
                    $out->{$k} = '<translations>';

                    continue;
                }
                if ($k === 'csrf' && is_string($v)) {
                    fx_note('alfakit.csrf: session CSRF token replaced by "<csrf>"');
                    $out->{$k} = '<csrf>';

                    continue;
                }
                $out->{$k} = fx_normalise($v, $tokens, $path === '' ? $k : "$path.$k", $options);
            }

            return $out;
        }
        if (is_array($value)) {
            $out = [];
            foreach ($value as $i => $v) {
                $out[] = fx_normalise($v, $tokens, "$path.$i", $options);
            }

            return $out;
        }
        if (is_string($value)) {
            if (($plain = fx_decrypt($value)) !== null) {
                $n = count($tokens) + 1;
                $decoded = json_decode($plain, false);
                $tokens["<token#{$n}>"] = ['path' => $path, 'payload' => json_last_error() === JSON_ERROR_NONE ? $decoded : $plain];
                fx_note('Encrypted tokens (Crypt::encryptString, random IV) replaced by "<token#n>"; the decrypted payload is in the case\'s "tokens" map');

                return "<token#{$n}>";
            }
            // Tokens inside URLs (?token=… on signed download links etc.).
            $value = preg_replace_callback('/([?&](?:token|context)=)([A-Za-z0-9%+\/=]{80,})/', static function ($m) use (&$tokens, $path) {
                $raw = urldecode($m[2]);
                $plain = fx_decrypt($raw);
                if ($plain === null) {
                    return $m[0];
                }
                $n = count($tokens) + 1;
                $tokens["<token#{$n}>"] = ['path' => $path, 'payload' => json_decode($plain, false) ?? $plain];
                fx_note('Encrypted tokens inside URLs replaced by "<token#n>"');

                return $m[1]."<token#{$n}>";
            }, $value) ?? $value;
        }

        return $value;
    }

    // ------------------------------------------------------------------ cases and files

    /**
     * Run one case in a fresh application. $code is PHP (statements, ending in `return …;`)
     * evaluated with `$app` (FixtureApp) in scope. A returned object with toSchema() is
     * serialised by $serialise; a returned array is used as the case's output.
     *
     * @return array<string, mixed>
     */
    function fx_run(string $name, string $code, ?Closure $serialise = null, array $options = []): array
    {
        $app = fx_app();
        $translator = $GLOBALS['fx_translator_spy'] ?? null;
        try {
            $result = (static function (FixtureApp $app) use ($code) {
                return eval($code);
            })($app);
            if (is_object($result) && $serialise !== null) {
                $result = $serialise($result, $app);
            } elseif (is_object($result) && method_exists($result, 'toSchema')) {
                $result = ['json' => $result->toSchema()];
            }
            $tokens = [];
            $out = ['name' => $name, 'php' => trim($code)];
            foreach ((array) $result as $key => $value) {
                $out[$key] = fx_normalise(fx_wire($value), $tokens, '', $options);
            }
            if ($tokens) {
                $out['tokens'] = fx_wire($tokens);
            }
        } catch (\Throwable $e) {
            $out = ['name' => $name, 'php' => trim($code), 'error' => get_class($e).': '.$e->getMessage().' @ '.str_replace(FX_SRC.'/', '', $e->getFile()).':'.$e->getLine()];
            fwrite(STDERR, "  ! {$name}: {$out['error']}\n");
        } finally {
            fx_record_translations($app);
            $app->down();
        }

        return $out;
    }

    /** Translation keys of the alfakit:: namespace that were resolved while a case ran. */
    $GLOBALS['fx_translation_keys'] = [];

    function fx_spy_translations(): void
    {
        $GLOBALS['fx_spy'] = true;
    }

    function fx_record_translations(FixtureApp $app): void
    {
        $translator = app('translator');
        foreach ($translator->fxRecorded ?? [] as $key => $_) {
            $GLOBALS['fx_translation_keys'][$key] = true;
        }
    }

    /**
     * Public method signatures of a class (own, trait and inherited), sorted by name.
     *
     * @return list<string>
     */
    function fx_methods(string $class): array
    {
        $r = new ReflectionClass($class);
        $out = [];
        foreach ($r->getMethods(ReflectionMethod::IS_PUBLIC) as $m) {
            if (str_starts_with($m->getName(), '__') && $m->getName() !== '__construct') {
                continue;
            }
            $params = [];
            foreach ($m->getParameters() as $p) {
                $s = '';
                if ($p->hasType()) {
                    $s .= fx_type((string) $p->getType()).' ';
                }
                if ($p->isVariadic()) {
                    $s .= '...';
                }
                if ($p->isPassedByReference()) {
                    $s .= '&';
                }
                $s .= '$'.$p->getName();
                if ($p->isDefaultValueAvailable()) {
                    try {
                        $s .= ' = '.($p->isDefaultValueConstant() ? $p->getDefaultValueConstantName() : fx_export($p->getDefaultValue()));
                    } catch (\Throwable) {
                    }
                }
                $params[] = $s;
            }
            $decl = $m->getDeclaringClass()->getName();
            $file = $m->getFileName();
            $where = $file && str_starts_with($file, FX_SRC) ? str_replace(FX_SRC.'/', '', $file).':'.$m->getStartLine() : $decl;
            $out[$m->getName()] = ($m->isStatic() ? 'static ' : '').'function '.$m->getName().'('.implode(', ', $params).')'.($m->hasReturnType() ? ': '.fx_type((string) $m->getReturnType()) : '').'  // '.$where;
        }
        ksort($out, SORT_STRING | SORT_FLAG_CASE);

        return array_values($out);
    }

    function fx_type(string $type): string
    {
        return preg_replace('/(?:[A-Za-z_]+\\\\)+([A-Za-z_]+)/', '$1', $type) ?? $type;
    }

    function fx_export(mixed $v): string
    {
        return match (true) {
            $v === null => 'null',
            is_bool($v) => $v ? 'true' : 'false',
            is_array($v) => $v === [] ? '[]' : json_encode($v),
            is_string($v) => "'".$v."'",
            is_object($v) => get_class($v),
            default => (string) $v,
        };
    }

    /**
     * Public setter-like methods of $class not mentioned (`->name(` / `::name(`) in any case.
     *
     * @param  list<array<string, mixed>>  $cases
     * @return list<string>
     */
    function fx_uncovered(string $class, array $cases): array
    {
        $php = implode("\n", array_column($cases, 'php'));
        $r = new ReflectionClass($class);
        $missing = [];
        foreach ($r->getMethods(ReflectionMethod::IS_PUBLIC) as $m) {
            $name = $m->getName();
            // Fluent setters: public, non-static methods returning static/self (or the class).
            $type = $m->hasReturnType() ? (string) $m->getReturnType() : '';
            $fluent = in_array(ltrim($type, '?'), ['static', 'self', '$this'], true) || $type === $class;
            if (str_starts_with($name, '__') || $m->isStatic() || ! $fluent || preg_match('/^(macro|mixin|when|unless|configureUsing|clearConfigurations)$/', $name)) {
                continue;
            }
            if (! preg_match('/(->|::)'.preg_quote($name, '/').'\(/', $php)) {
                $missing[] = $name;
            }
        }
        sort($missing);

        return $missing;
    }

    /**
     * Write one fixture file.
     *
     * @param  array<string, mixed>  $fixture  class|endpoint, methods, cases, …
     */
    function fx_write(string $folder, string $file, array $fixture): void
    {
        $fixture['normalised'] = array_keys($GLOBALS['fx_normalised']);
        $GLOBALS['fx_normalised'] = [];
        $path = __DIR__.'/../'.$folder.'/'.$file.'.json';
        file_put_contents($path, json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION)."\n");
        $GLOBALS['fx_written'][] = $folder.'/'.$file.'.json';
        $GLOBALS['fx_case_count'] = ($GLOBALS['fx_case_count'] ?? 0) + count($fixture['cases'] ?? []);
    }

    /** Clear a folder's previous JSON output. */
    function fx_clean(string $folder): void
    {
        foreach (glob(__DIR__.'/../'.$folder.'/*.json') ?: [] as $f) {
            unlink($f);
        }
    }

    function fx_done(string $folder): void
    {
        $n = count($GLOBALS['fx_written'] ?? []);
        $c = $GLOBALS['fx_case_count'] ?? 0;
        fwrite(STDOUT, "{$folder}: {$n} files, {$c} cases\n");
        // alfakit:: translation keys resolved on the server while the cases ran.
        $keys = array_keys($GLOBALS['fx_translation_keys']);
        sort($keys);
        $dir = getenv('FX_KEYS_DIR') ?: sys_get_temp_dir();
        file_put_contents($dir.'/alfakit-fixture-keys-'.$folder.'.txt', implode("\n", $keys)."\n");
    }

    /** Relative source reference for a class (file:line of its declaration). */
    function fx_ref(string $class, ?string $method = null): string
    {
        $r = $method ? new ReflectionMethod($class, $method) : new ReflectionClass($class);

        return str_replace(FX_SRC.'/', 'src/', (string) $r->getFileName()).':'.$r->getStartLine();
    }
}
