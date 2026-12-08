<?php

/*
 * Golden fixtures for the internal HTTP endpoints of an AlfaKit panel.
 *
 *   ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/endpoints/generate.php
 *
 * One JSON file per route (named after the route name without `alfakit.{panel}.`), plus
 * routes.json (the full route table of maximal panels), token.json (Crypt compatibility)
 * and context.json (every ResolvesContext check). Pages and resources the cases use are in
 * setup.inc.php (embedded in each file as "setup").
 */

declare(strict_types=1);

require __DIR__.'/../_php/server-lib.php';
require __DIR__.'/setup.inc.php';

use AlfaSix\Alfakit\Panel;

const FXE_FOLDER = 'endpoints';

/** @var array<string, list<array{0: string, 1: string}>> $E cases per route name */
$E = [];
$case = static function (string $route, string $name, string $code) use (&$E): void {
    $E[$route][] = [$name, $code];
};

require __DIR__.'/cases.inc.php';

/**
 * Values PHP takes from the real clock (time()) instead of the frozen now(), and the
 * remember-me cookie (it embeds the bcrypt password hash, random salt).
 */
function fxe_stabilise(mixed $value, string $key = ''): mixed
{
    if (is_array($value) || is_object($value)) {
        $isObject = is_object($value);
        $out = $isObject ? new stdClass : [];
        foreach ((array) $value as $k => $v) {
            $v = fxe_stabilise($v, (string) $k);
            $isObject ? $out->{$k} = $v : $out[$k] = $v;
        }
        if ($isObject && isset($out->path, $out->payload) && is_string($out->path) && str_contains($out->path, 'cookies.remember_')) {
            fx_note('remember_<guard> cookie payload ("id|remember_token|password hash") replaced by "<remember-me>"');
            $out->payload = '<remember-me>';
        }

        return $out;
    }
    if (is_int($value) && $value > time() - 86400 * 400 && $value > 1790000000 && in_array($key, ['exp', 'expires', 'password_confirmed_at'], true)) {
        fx_note('Timestamps PHP takes from time() rather than the frozen clock (upload policy "exp", recovery code "expires", "password_confirmed_at") replaced by "<time()>"; offsets: exp = time()+TTL, expires = now()+10 min');

        return '<time()>';
    }

    return $value;
}

// ------------------------------------------------------------------ route table

/**
 * Routes of a panel built by $configure, as [name => meta].
 *
 * @return array<string, array<string, mixed>>
 */
function fxe_routes(Closure $configure): array
{
    $app = fx_app();
    try {
        $configure();
        $out = [];
        foreach (app('router')->getRoutes() as $route) {
            $name = (string) $route->getName();
            if (! str_starts_with($name, 'alfakit.')) {
                continue;
            }
            $action = $route->getActionName();
            $out[$name] = [
                'method' => implode('|', array_values(array_diff($route->methods(), ['HEAD']))),
                'path' => '/'.ltrim($route->uri(), '/'),
                'name' => $name,
                'controller' => str_replace('AlfaSix\\Alfakit\\', '', $action),
                'domain' => $route->getDomain(),
                'where' => $route->wheres ?: null,
                'middleware' => array_map(static fn ($m) => is_string($m) ? str_replace('AlfaSix\\Alfakit\\', '', $m) : 'Closure', $route->gatherMiddleware()),
            ];
        }

        return $out;
    } finally {
        $app->down();
    }
}

$maximal = static function (): void {
    config()->set('alfakit.pwa.vapid', ['public_key' => 'BOr6gDB3jQ4gxkwmRQJ6c7lQ0uJk6zW0P8mH4v7Gm4sFZb4n3l2bX1J2xjZp8M5n1o6j7Q8k9l0m1n2o3p4q5r6', 'private_key' => 'x', 'subject' => 'mailto:a@example.com']);
    fxe_panel(static fn (Panel $p) => $p
        ->emailVerification()->emailChangeVerification()
        ->multiFactorAuthentication([AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication::make()])
        ->pwa(push: true)->realtime()
        ->routes(static fn ($router) => $router->get('/hello', static fn () => 'hi')->name('hello'))
        ->authenticatedRoutes(static fn ($router) => $router->get('/private', static fn () => 'secret')->name('private')));
};
$tenancy = static function (): void {
    fx_panel('app', static fn (Panel $p) => $p->login()
        ->tenant(Fx\Team::class, slugAttribute: 'slug')->tenantRegistration(FxEndpoints\RegisterTeam::class)->tenantProfile(FxEndpoints\EditTeam::class)
        ->resources([FxEndpoints\PostResource::class])->pages([FxEndpoints\ToolsPage::class]));
};

$starterKit = static function (): void {
    fxe_panel(static fn (Panel $p) => $p->starterKit());
};

$routeTables = [];
foreach (['maximal' => $maximal, 'tenancy' => $tenancy, 'starterKit' => $starterKit] as $label => $configure) {
    try {
        $routeTables[$label] = fxe_routes($configure);
    } catch (Throwable $e) {
        fwrite(STDERR, "routes {$label}: ".$e->getMessage()."\n");
        $routeTables[$label] = ['error' => $e->getMessage()];
    }
}
$routes = $routeTables['maximal'];

// ------------------------------------------------------------------ write

fx_clean(FXE_FOLDER);
$setup = file_get_contents(__DIR__.'/setup.inc.php');

fx_write(FXE_FOLDER, 'routes', [
    'endpoint' => 'routes',
    'description' => 'Every route Panel::registerRoutes() registers. "maximal": login, registration, password reset, profile, email verification, email change verification, MFA (app), PWA with push, realtime, custom routes, database notifications. "tenancy": tenant(Team) with tenant registration and tenant profile (internal routes twice: tenant-less `internal.*` and `internal.tenant.*` under /{tenant}; global search and command palette only under /{tenant}). "starterKit": starterKit() (host app owns auth: no login/registration/password reset/profile routes; adds internal.standalone.components). Every table also lists the `alfakit.standalone.*` routes of the StandalonePanel (config alfakit.standalone.enabled, default true) at /_alfakit/*.',
    'php' => (new ReflectionFunction($maximal))->getStartLine() ? "see generate.php \$maximal / \$tenancy" : '',
    'cases' => array_map(static fn (string $label, array $table) => ['name' => $label, 'routes' => array_values($table)], array_keys($routeTables), $routeTables),
]);

foreach ($E as $route => $cases) {
    $meta = $routes["alfakit.admin.{$route}"] ?? $routes[$route] ?? $routeTables['tenancy']["alfakit.app.{$route}"] ?? null;
    $controller = null;
    if ($meta !== null) {
        $class = 'AlfaSix\\Alfakit\\'.explode('@', $meta['controller'])[0];
        $controller = class_exists($class) ? $class : null;
    }
    $out = [];
    foreach ($cases as [$name, $code]) {
        fwrite(STDOUT, "  {$route}: {$name}\n");
        $GLOBALS['fxe_referer'] = null;
        $out[] = fxe_stabilise(fx_run($name, $code));
    }
    fx_write(FXE_FOLDER, $route, array_filter([
        'endpoint' => $meta ?? ['name' => $route],
        'methods' => $controller !== null ? fx_methods($controller) : null,
        'setup' => $setup,
        'cases' => $out,
    ], static fn ($v) => $v !== null));
}

require __DIR__.'/token.inc.php';

fx_done(FXE_FOLDER);
