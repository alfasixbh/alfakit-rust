<?php
declare(strict_types=1);
require __DIR__.'/../_php/server-lib.php';

$cases = [];
$case = static function (string $name, string $configure, string $url = '/admin', bool $auth = true) use (&$cases): void {
    $cases[] = [$name, $configure, $url, $auth];
};
$case('default', '$panel');
$case('brand', '$panel->brandName("Acme")->brandLogo("/logo.svg")->darkModeBrandLogo("/logo-dark.svg")->brandLogoHeight("2rem")->favicon("/favicon.ico")');

$out = [];
foreach ($cases as [$name, $configure, $url, $auth]) {
    $code = <<<PHP
\$panel = fx_panel('admin', fn (AlfaSix\Alfakit\Panel \$panel) => {$configure}->login()->pages([AlfaSix\Alfakit\Pages\Dashboard::class]));
PHP;
    $code .= $auth ? "\n\$app->actingAs(fx_user());" : '';
    $code .= "\nreturn ['request' => ['method' => 'GET', 'url' => '{$url}', 'headers' => ['X-Inertia' => 'true']], 'response' => fx_capture(\$app->fxRequest('GET', '{$url}'))];";
    $out[] = fx_run($name, $code);
}
fx_clean('panel');
fx_write('panel', 'Panel', ['class' => 'AlfaSix\\Alfakit\\Panel', 'methods' => fx_methods(AlfaSix\Alfakit\Panel::class), 'cases' => $out]);
fx_done('panel');
