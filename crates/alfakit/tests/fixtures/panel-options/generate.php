<?php
declare(strict_types=1);
require __DIR__.'/../_php/server-lib.php';

$cases = [];
$case = static function (string $name, string $configure, string $url = '/admin', bool $auth = true) use (&$cases): void {
    $cases[] = [$name, $configure, $url, $auth];
};
$case('look', '$panel->theme("alfakit")->colors(["primary" => "#4f46e5", "brand" => "#0f766e"])->font("Inter")->radius("0.5rem")->density("compact")->sidebarVariant("floating")->darkMode(true, false)->defaultThemeMode(AlfaSix\Alfakit\Theming\ThemeMode::Dark)->themeSwitcher(false)');
$case('layout', '$panel->topNavigation()->topbar(false)->sidebarFullyCollapsibleOnDesktop()->maxContentWidth("7xl")->simplePageMaxContentWidth("md")->breadcrumbs(false)->unsavedChangesAlerts()->requestTimeout(30)->collapsibleNavigationGroups(false)->sidebarWidth("18rem")->collapsedSidebarWidth("4rem")->spa(false)->toastPosition(AlfaSix\Alfakit\Support\Enums\ToastPosition::BottomEnd)->credit(false)');
$case('locales', '$panel->locales(["en", "ar"])->currency("EUR")->timezone("Asia/Bahrain")');
$case('menu', '$panel->userMenuItems([AlfaSix\Alfakit\Navigation\MenuItem::make("Docs")->icon("book")->url("https://alfakit.dev", true)])->navigationItems([AlfaSix\Alfakit\Navigation\NavigationItem::make("Site")->icon("globe")->url("https://example.com")->group("Links")->sort(2)])->navigationGroups([AlfaSix\Alfakit\Navigation\NavigationGroup::make("Links")->icon("link")->collapsed()])->keyboardShortcuts(false)');
$case('guest', '$panel', '/admin/login', false);

$out = [];
foreach ($cases as [$name, $configure, $url, $auth]) {
    $code = <<<PHP
\$panel = fx_panel('admin', fn (AlfaSix\Alfakit\Panel \$panel) => {$configure}->login()->pages([AlfaSix\Alfakit\Pages\Dashboard::class]));
PHP;
    $code .= $auth ? "\n\$app->actingAs(fx_user());" : '';
    $code .= "\nreturn ['request' => ['method' => 'GET', 'url' => '{$url}', 'headers' => ['X-Inertia' => 'true']], 'response' => fx_capture(\$app->fxRequest('GET', '{$url}'))];";
    $out[] = fx_run($name, $code);
}
fx_clean('panel-options');
fx_write('panel-options', 'PanelOptions', ['class' => 'AlfaSix\\Alfakit\\Panel', 'cases' => $out]);
fx_done('panel-options');
