<?php

/**
 * Golden fixtures for the panel-wide Inertia props: `Panel::toSchema()` as sent through
 * `getSharedInertiaSchema()` (the `alfakit` prop and its siblings `alfakitAppearance`,
 * `alfakitSidebarOpen`, `alfakitNavigationBadges`), once props, deferred props, plus the
 * navigation primitives (NavigationItem, NavigationGroup, MenuItem), Theme and the
 * translation bundle. See README.md.
 *
 *   ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/panel/generate.php
 */

declare(strict_types=1);

require __DIR__.'/../_php/server-lib.php';
require __DIR__.'/setup.inc.php';

$setup = (string) file_get_contents(__DIR__.'/setup.inc.php');

// ---------------------------------------------------------------------------- Panel cases

/** @var list<array{0: string, 1: string, 2: array<string, mixed>}> */
$panelCases = [];
$p = static function (string $name, string $configure, array $o = []) use (&$panelCases): void {
    $panelCases[] = [$name, $configure, $o];
};

$nav = '->resources([FxPanel\PostResource::class, FxPanel\CategoryResource::class])->pages([AlfaSix\Alfakit\Pages\Dashboard::class, FxPanel\ReportsPage::class, FxPanel\SalesReportPage::class, FxPanel\HiddenPage::class, FxPanel\GeneralSettingsPage::class])';

// Basics and branding.
$p('default', '');
$p('guest-login-page', '', ['url' => '/admin/login', 'auth' => false]);
$p('brand', '->brandName("Acme")->brandLogo("/logo.svg")->darkModeBrandLogo("/logo-dark.svg")->brandLogoHeight("2rem")->favicon("/favicon.ico")');
$p('brand-closure', '->brandName(fn () => "Hello ".auth()->user()->name)');
$p('home-url', '->homeUrl("/admin/reports")');
$p('domain', '->domain("admin.example.com")', ['url' => 'http://admin.example.com/admin']);
$p('credit-off', '->credit(false)');
$p('credit-url', '->creditUrl("https://example.com")');

// Colours.
$p('colors-hex', '->colors(["primary" => "#2563eb", "danger" => "#dc2626", "gray" => "#71717a", "brand" => "#ff6600"])');
$p('colors-palette', '->colors(["primary" => AlfaSix\Alfakit\Support\Colors\Color::Amber, "success" => AlfaSix\Alfakit\Support\Colors\Color::Emerald])');
$p('colors-css-functions', '->colors(["primary" => "rgb(37, 99, 235)", "info" => "oklch(0.6 0.2 250)", "warning" => "hsl(38 92% 50%)"])');
$p('colors-closure', '->colors(fn () => ["primary" => "#111827"])');

// Themes and design dimensions.
foreach (['neutral', 'alfakit', 'minimal', 'soft', 'corporate', 'filament'] as $theme) {
    $p("theme-{$theme}", "->theme(\"{$theme}\")");
}
$p('theme-custom', '->theme(AlfaSix\Alfakit\Theming\Theme::make("acme")->extends("alfakit")->font("Sora")->sidebar(AlfaSix\Alfakit\Theming\SidebarVariant::Flush)->density(AlfaSix\Alfakit\Theming\Density::Compact)->radius("0.25rem"))');
$p('density-compact', '->density("compact")');
$p('radius', '->radius("0.25rem")');
foreach (['floating', 'flush'] as $v) {
    $p("sidebar-variant-{$v}", "->sidebarVariant(\"{$v}\")");
}
foreach (['topbar', 'rail'] as $v) {
    $p("layout-{$v}", "->layout(\"{$v}\")".$nav);
}
$p('design-all', '->design(layout: "topbar", nav: "pill", header: "banner", surfaces: "elevated", inputs: "filled", buttons: "pill", tables: "striped", mobile: "bottom")');
$p('design-enums', '->design(nav: AlfaSix\Alfakit\Theming\NavStyle::Underline, header: AlfaSix\Alfakit\Theming\HeaderStyle::Band, surfaces: AlfaSix\Alfakit\Theming\SurfaceStyle::Flat, inputs: AlfaSix\Alfakit\Theming\InputStyle::Underline, buttons: AlfaSix\Alfakit\Theming\ButtonShape::Square, tables: AlfaSix\Alfakit\Theming\TableStyle::Minimal)');
$p('design-other-values', '->design(nav: "bar", header: "compact", surfaces: "ring")');
$p('mobile-bottom', '->mobile()');
$p('font-bunny', '->font("Inter")');
$p('font-google', '->font("Roboto", "google")');
$p('font-local', '->font("Brand Sans", "local", "/fonts/brand.css", ["/fonts/brand.woff2"])');
$p('font-none', '->font("system-ui", "none")');
$p('heading-font', '->font("Inter")->headingFont("Playfair Display", "google")');
$p('vite-theme', '->viteTheme("resources/css/admin.css")');
$p('default-avatar-provider', '->defaultAvatarProvider(AlfaSix\Alfakit\AvatarProviders\UiAvatarsProvider::class)');

// Dark mode, chrome.
$p('dark-mode-off', '->darkMode(false)');
$p('dark-mode-forced', '->darkMode(true, true)');
$p('default-theme-mode-dark', '->defaultThemeMode(AlfaSix\Alfakit\Theming\ThemeMode::Dark)');
$p('default-theme-mode-light', '->defaultThemeMode(AlfaSix\Alfakit\Theming\ThemeMode::Light)');
$p('theme-switcher-off', '->themeSwitcher(false)');
$p('appearance-cookie-dark', '', ['cookies' => ['alfakit_appearance' => 'dark', 'alfakit_sidebar_state' => 'false']]);
$p('appearance-cookie-with-forced-dark', '->darkMode(true, true)', ['cookies' => ['alfakit_appearance' => 'light', 'alfakit_sidebar_state' => 'true']]);
$p('topbar-off', '->topbar(false)');
$p('sidebar-not-collapsible', '->sidebarCollapsibleOnDesktop(false)');
$p('sidebar-fully-collapsible', '->sidebarFullyCollapsibleOnDesktop()');
$p('sidebar-widths', '->sidebarWidth("18rem")->collapsedSidebarWidth("4.5rem")');
$p('sidebar-width-invalid', '->sidebarWidth("wide")');
$p('top-navigation', '->topNavigation()'.$nav);
$p('max-content-width-enum', '->maxContentWidth(AlfaSix\Alfakit\Support\Enums\Width::Full)');
$p('max-content-width-string', '->maxContentWidth("7xl")');
$p('simple-page-max-content-width', '->simplePageMaxContentWidth(AlfaSix\Alfakit\Support\Enums\Width::Large)', ['url' => '/admin/login', 'auth' => false]);
$p('breadcrumbs-off', '->breadcrumbs(false)');
$p('navigation-hierarchy-breadcrumbs', '->navigationHierarchyBreadcrumbs()'.$nav, ['url' => '/admin/reports/sales']);
$p('unsaved-changes-alerts', '->unsavedChangesAlerts()');
$p('request-timeout', '->requestTimeout(30)');
$p('toast-position', '->toastPosition(AlfaSix\Alfakit\Support\Enums\ToastPosition::BottomCenter)');
$p('spa-off', '->spa(false)');
$p('spa-url-exceptions', '->spaUrlExceptions(["*/exports/*", "https://example.com/*"])');
$p('sub-navigation-position', '->subNavigationPosition(AlfaSix\Alfakit\Navigation\SubNavigationPosition::Top)');
$p('slots', '->slot("footer", "<p>Footer text</p>")->slot("topbar.end", "<span>v1</span>")->slot("page.header.after", fn () => "<em>closure</em>")');
$p('slot-scoped', '->slot("page.header.after", "<b>only reports</b>", FxPanel\ReportsPage::class)'.$nav, ['url' => '/admin/reports']);
$p('once-props-off', '->onceProps(false)');

// Navigation.
$p('navigation-resources-pages', $nav);
$p('navigation-active-resource', $nav, ['url' => '/admin/posts', 'seed' => 'posts']);
$p('navigation-groups-strings', '->navigationGroups(["Insights", "Content"])'.$nav);
$p('navigation-groups-objects', '->navigationGroups([AlfaSix\Alfakit\Navigation\NavigationGroup::make("Content")->icon("folder")->collapsed(), AlfaSix\Alfakit\Navigation\NavigationGroup::make("Insights")->collapsible(false)->extraSidebarAttributes(["class" => "insights"])->extraTopbarAttributes(["data-test" => "x"])])'.$nav);
$p('collapsible-navigation-groups-off', '->collapsibleNavigationGroups(false)'.$nav);
$p('navigation-items', '->navigationItems([AlfaSix\Alfakit\Navigation\NavigationItem::make("Docs")->url("https://alfakit.dev", true)->icon("book")->group("Help")->sort(3)->badge(5, "success")->badgeTooltip("Five"), AlfaSix\Alfakit\Navigation\NavigationItem::make("Status")->url("/admin/status")->group("Help")->sort(1)->isActiveWhen(fn () => true), AlfaSix\Alfakit\Navigation\NavigationItem::make("Hidden")->url("/x")->hidden()])');
$p('navigation-child-items', '->navigationItems([AlfaSix\Alfakit\Navigation\NavigationItem::make("Parent")->url("/admin/p")->childItems([AlfaSix\Alfakit\Navigation\NavigationItem::make("Child A")->url("/admin/p/a"), AlfaSix\Alfakit\Navigation\NavigationItem::make("Child B")->url("/admin/p/b")])])');
$p('navigation-off', '->navigation(false)'.$nav);
$p('navigation-builder', '->navigation(fn (AlfaSix\Alfakit\Navigation\NavigationBuilder $builder) => $builder->items([AlfaSix\Alfakit\Navigation\NavigationItem::make("Home")->url("/admin")->icon("house")])->groups([AlfaSix\Alfakit\Navigation\NavigationGroup::make("Content")->items([AlfaSix\Alfakit\Navigation\NavigationItem::make("Posts")->url("/admin/posts")])]))'.$nav);
$p('navigation-badges-deferred', '->deferNavigationBadges()'.$nav, ['seed' => 'posts']);
$p('navigation-badges-deferred-partial-reload', '->deferNavigationBadges()'.$nav, ['seed' => 'posts', 'partial' => 'alfakitNavigationBadges']);
$p('plugin', '->plugin(new FxPanel\DocsPlugin)');

// User menu and auth URLs.
$p('user-menu-items', '->userMenuItems([AlfaSix\Alfakit\Navigation\MenuItem::make()->label("Docs")->url("https://alfakit.dev", true)->icon("book")->sort(2), AlfaSix\Alfakit\Navigation\MenuItem::make()->label("Sign out everywhere")->postToUrl("/admin/sessions/clear")->color("danger")->sort(1), AlfaSix\Alfakit\Navigation\MenuItem::make()->label("Hidden")->url("/x")->hidden()])');
$p('user-menu-overrides', '->profile()->userMenuItems(["profile" => AlfaSix\Alfakit\Navigation\MenuItem::make()->label("My account")->icon("user-cog"), "logout" => AlfaSix\Alfakit\Navigation\MenuItem::make()->label("Leave")])');
$p('user-menu-action-item', '->userMenuItems([AlfaSix\Alfakit\Actions\Action::make("about")->label("About")->modalHeading("About")->action(fn () => null)])');
$p('user-menu-off', '->userMenu(false)');
$p('user-menu-topbar', '->userMenu(true, "topbar")');
$p('user-menu-position', '->userMenuPosition(AlfaSix\Alfakit\Support\Enums\UserMenuPosition::Topbar)');
$p('user-name-closure', '->userName(fn ($user) => strtoupper($user->name))');
$p('auth-urls', '->registration()->passwordReset()->profile()->emailVerification()', ['url' => '/admin/login', 'auth' => false]);
$p('auth-route-slugs', '->registration()->passwordReset()->loginRouteSlug("sign-in")->registrationRouteSlug("sign-up")->passwordResetRoutePrefix("forgot")->passwordResetRequestRouteSlug("ask")->passwordResetRouteSlug("set")', ['url' => '/admin/sign-in', 'auth' => false]);
$p('revealable-passwords-off', '->revealablePasswords(false)', ['url' => '/admin/login', 'auth' => false]);
$p('profile-page', '->profile()', ['url' => '/admin/profile']);

// Database notifications.
$p('database-notifications', '->databaseNotifications()', ['seed' => 'notifications']);
$p('database-notifications-options', '->databaseNotifications(true, "10s", "sidebar")', ['seed' => 'notifications']);
$p('database-notifications-no-polling', '->databaseNotifications(true, null)->databaseNotificationsPosition(AlfaSix\Alfakit\Support\Enums\DatabaseNotificationsPosition::Topbar)');

// Global search, command palette, keyboard shortcuts.
$p('global-search-default-with-resource', $nav);
$p('global-search-off', '->globalSearch(false)'.$nav);
$p('global-search-options', '->globalSearch(true, ["mod+shift+f"], "sidebar")->globalSearchDebounce(250)->globalSearchFieldSuffix("⌘K")'.$nav);
$p('global-search-key-binding-suffix', '->globalSearchKeyBindings(["mod+k", "/"])->globalSearchFieldKeyBindingSuffix()->globalSearchPosition(AlfaSix\Alfakit\Support\Enums\GlobalSearchPosition::Topbar)'.$nav);
$p('global-search-resource-opt-in', '->globalSearchResourceOptIn()'.$nav);
$p('command-palette-off', '->commandPalette(false)'.$nav);
$p('command-palette-commands', '->commands([AlfaSix\Alfakit\CommandPalette\Command::make("clearCache")->label("Clear cache")->icon("trash")->keywords(["cache"])->shortcut("mod+shift+c")->group("System")->description("Flush caches")->action(fn () => null)])->recentRecords(10)'.$nav);
$p('recent-records-off', '->recentRecords(false)'.$nav);
$p('keyboard-shortcuts-off', '->keyboardShortcuts(false)');
$p('keyboard-shortcuts-not-customizable', '->keyboardShortcuts(true, false)');

// Localization.
$p('locales-switcher', '->locales(["en", "ar", "fr"])->localeSwitcher()');
$p('default-locale-rtl', '->locales(["en", "ar"])->defaultLocale("ar")', ['headers' => ['Accept-Language' => 'de-DE,de;q=0.9']]);
$p('default-locale-rtl-browser-detection-off', '->locales(["en", "ar"])->defaultLocale("ar")->detectBrowserLocale(false)');
$p('resolve-locale-using', '->locales(["en", "ar", "fr"])->resolveLocaleUsing(fn ($request, array $locales) => "fr")');
$p('locale-cookie', '->locales(["en", "ar"])->localeSwitcher()', ['encryptedCookies' => ['alfakit_locale' => 'ar']]);
$p('locale-session-pick', '->locales(["en", "ar"])->localeSwitcher()', ['sessionData' => ['alfakit.locale' => 'ar']]);
$p('language-switcher-topbar', '->locales(["en", "ar"])->localeSwitcher()->languageSwitcher(AlfaSix\Alfakit\Support\Enums\LanguageSwitcherPosition::Topbar)');
$p('language-switcher-topbar-without-topbar', '->locales(["en", "ar"])->localeSwitcher()->languageSwitcher("topbar")->topbar(false)');
$p('detect-browser-locale', '->locales(["en", "fr"])->detectBrowserLocale()', ['headers' => ['Accept-Language' => 'fr-FR,fr;q=0.9']]);
$p('user-locale-preference', '->locales(["en", "fr"])->localeSwitcher()', ['user' => ['locale' => 'fr'], 'userModel' => 'FxPanel\\LocaleUser']);
$p('currency-timezone', '->currency("EUR")->timezone("Asia/Bahrain")');
$p('frontend-translations', '->frontendTranslations(["validation" => "validation"])', ['keepTranslations' => true]);

// PWA, realtime, errors.
$p('pwa', '->pwa()');
$p('pwa-push', '->pwa(true, push: true, name: "Acme Admin", shortName: "Acme", themeColor: "#2563eb", backgroundColor: "#ffffff")');
$p('realtime', '->realtime()');
$p('realtime-notifications', '->databaseNotifications()->realtimeNotifications()');
$p('realtime-options', '->realtime(true, "reverb")->broadcastModelChanges()->detectConflicts(false)');
$p('error-notifications-production', '', ['debug' => false]);
$p('error-notifications-custom', '->registerErrorNotification("Server down", "Try later", 503)->registerErrorNotification("Something failed")->hiddenErrorNotification(404)->disabledErrorNotification(419)', ['debug' => false]);
$p('error-notifications-off', '->errorNotifications(false)', ['debug' => false]);
$p('debug-panel', '->debugPanel()');
$p('debug-panel-app-debug', '->debugPanel()', ['debug' => true]);
$p('dev-tools', '->devTools()');
$p('dev-tools-app-debug', '->devTools()', ['debug' => true]);
$p('error-notifications-app-debug', '', ['debug' => true]);

// Tenancy.
$p('tenancy', '->tenant(Fx\Team::class, "slug")', ['url' => '/admin/acme', 'seed' => 'teams']);
$p('tenancy-route-prefix', '->tenant(Fx\Team::class, "slug")->tenantRoutePrefix("team")', ['url' => '/admin/team/acme', 'seed' => 'teams']);
$p('tenancy-menu-items', '->tenant(Fx\Team::class, "slug")->tenantMenuItems([AlfaSix\Alfakit\Navigation\MenuItem::make()->label("Billing")->url("/billing")->icon("credit-card")])', ['url' => '/admin/acme', 'seed' => 'teams']);
$p('tenancy-switcher-off', '->tenant(Fx\Team::class, "slug")->tenantSwitcher(false)', ['url' => '/admin/acme', 'seed' => 'teams']);
$p('tenancy-searchable-menu', '->tenant(Fx\Team::class, "slug")->searchableTenantMenu()', ['url' => '/admin/acme', 'seed' => 'teams']);
$p('tenancy-menu-off', '->tenant(Fx\Team::class, "slug")->tenantMenu(false)', ['url' => '/admin/acme', 'seed' => 'teams']);
$p('tenancy-registration-and-profile', '->tenant(Fx\Team::class, "slug")->tenantRegistration(FxPanel\RegisterTeam::class)->tenantProfile(FxPanel\EditTeamProfile::class)', ['url' => '/admin/acme', 'seed' => 'teams']);
$p('tenancy-no-tenant-yet', '->tenant(Fx\Team::class, "slug")->tenantRegistration(FxPanel\RegisterTeam::class)', ['url' => '/admin/new', 'seed' => 'teams-none']);
$p('tenancy-domain', '->tenant(Fx\Team::class, "slug")->tenantDomain("{tenant}.example.com")', ['url' => 'http://acme.example.com/admin', 'seed' => 'teams']);
$p('tenancy-tenantless-profile-page', '->tenant(Fx\Team::class, "slug")->profile()', ['url' => '/admin/profile', 'seed' => 'teams']);

// Guest access, behavioural options, impersonation, combined.
$p('guest-access', '->guestAccess()->pages([AlfaSix\Alfakit\Pages\Dashboard::class, FxPanel\GuestPage::class])', ['url' => '/admin/welcome', 'auth' => false]);
$p('starter-kit', '->starterKit()');
$p('embedded', '->embedded()');
$p('portal', '->portal()->registration()', ['url' => '/admin/login', 'auth' => false]);
$p('invitation-only-registration', '->registration()->invitationOnlyRegistration()', ['url' => '/admin/login', 'auth' => false]);
$p('email-verification-slugs', '->emailVerification()->emailVerificationRoutePrefix("verify")->emailVerificationPromptRouteSlug("prompt")->emailVerificationRouteSlug("confirm")->emailChangeVerification()->emailChangeVerificationRoutePrefix("email")->emailChangeVerificationRouteSlug("change")');
$p('multi-factor-authentication', '->profile()->multiFactorAuthentication([AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication::make()->recoverable()])->multiFactorAuthenticationRememberDevice(14)', ['url' => '/admin/profile']);
$p('widgets', '->widgets([FxPanel\StatsWidget::class])');
$p('domains', '->domains(["a.example.com", "b.example.com"])', ['url' => 'http://b.example.com/admin']);
$p('plugins', '->plugins([new FxPanel\DocsPlugin])');
$p('routes-and-assets', '->routes(fn () => Illuminate\Support\Facades\Route::get("/ping", fn () => "pong")->name("ping"))->authenticatedRoutes(fn () => Illuminate\Support\Facades\Route::get("/me", fn () => "me")->name("me"))->assets([], "acme")');
$p('behaviour-only-options', '->strictAuthorization()->databaseTransactions()->tableSavedViews()->customizableDashboards()->readOnlyRelationManagersOnResourceViewPagesByDefault()->resourceCreatePageRedirect("index")->resourceEditPageRedirect("view")->authGuard("web")->authPasswordBroker("users")->htmlSanitizer(null)');
$p('impersonating', '', ['impersonate' => true]);
$p('combined', '->brandName("Combined")->colors(["primary" => "#7c3aed"])->theme("corporate")->darkMode(true)->topNavigation()->maxContentWidth("full")->databaseNotifications()->locales(["en", "ar"])->localeSwitcher()->pwa()->realtime()->unsavedChangesAlerts()->requestTimeout(15)'.$nav, ['seed' => 'posts']);

$cases = [];
foreach ($panelCases as [$name, $configure, $o]) {
    $url = $o['url'] ?? '/admin';
    $auth = $o['auth'] ?? true;
    $code = "\$panel = fx_panel('admin', fn (AlfaSix\\Alfakit\\Panel \$panel) => \$panel->login()->pages([AlfaSix\\Alfakit\\Pages\\Dashboard::class]){$configure});\n";
    if (array_key_exists('debug', $o)) {
        $code .= 'config()->set("app.debug", '.var_export($o['debug'], true).");\n";
    }
    if (($o['seed'] ?? null) === 'posts') {
        $code .= "Fx\\Post::query()->create(['title' => 'Hello']);\nFx\\Post::query()->create(['title' => 'World']);\n";
    }
    $tenancy = str_starts_with((string) ($o['seed'] ?? ''), 'teams');
    if ($tenancy) {
        $code .= "config()->set('auth.providers.users.model', FxPanel\\TenantUser::class);\napp('auth')->forgetGuards();\nFx\\Team::query()->create(['name' => 'Acme', 'slug' => 'acme']);\nFx\\Team::query()->create(['name' => 'Globex', 'slug' => 'globex']);\n";
    }
    if (isset($o['userModel'])) {
        $code .= "config()->set('auth.providers.users.model', {$o['userModel']}::class);\napp('auth')->forgetGuards();\n";
    }
    if ($auth) {
        $code .= '$user = fx_user('.(isset($o['user']) ? var_export($o['user'], true) : '').");\n";
        if (isset($o['userModel'])) {
            $code .= "\$user = {$o['userModel']}::query()->findOrFail(\$user->getKey());\n";
        }
        if ($tenancy) {
            $code .= "\$user = FxPanel\\TenantUser::query()->findOrFail(\$user->getKey());\n";
        }
        if (($o['seed'] ?? null) === 'teams') {
            $code .= "\$user->teams()->attach(Fx\\Team::query()->pluck('id'));\n";
        }
        if (($o['seed'] ?? null) === 'notifications') {
            $code .= "AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Unread one')->sendToDatabase(\$user);\nAlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Unread two')->sendToDatabase(\$user);\n";
        }
        if (! empty($o['impersonate'])) {
            $code .= "\$admin = fx_user(['name' => 'Root', 'email' => 'root@example.com']);\n// What Impersonation::start() stores (src/Auth/Impersonation/Impersonation.php:78).\n\$app->withSession(['alfakit.impersonation.admin' => ['impersonator' => \$admin->getKey(), 'back' => 'http://localhost/admin/users']]);\n";
        }
        $code .= "\$app->actingAs(\$user);\n";
    }
    if (isset($o['encryptedCookies'])) {
        // EncryptCookies runs in `web`: this cookie is sent encrypted, as the browser would hold it.
        $code .= '$app->withCookies('.var_export($o['encryptedCookies'], true).");\n";
    }
    if (isset($o['sessionData'])) {
        $code .= '$app->withSession('.var_export($o['sessionData'], true).");\n";
    }
    if (isset($o['cookies'])) {
        $code .= '$app->withUnencryptedCookies('.var_export($o['cookies'], true).");\n";
    }
    $headers = ['X-Inertia' => 'true', 'X-Inertia-Version' => '', ...($o['headers'] ?? [])];
    if (isset($o['partial'])) {
        $headers['X-Inertia-Partial-Component'] = 'Alfakit/Page';
        $headers['X-Inertia-Partial-Data'] = $o['partial'];
    }
    $h = var_export($headers, true);
    $code .= "\$headers = {$h};\n";
    $code .= "return ['request' => ['method' => 'GET', 'url' => '{$url}', 'headers' => \$headers".(isset($o['cookies']) ? ', \'cookies\' => '.var_export($o['cookies'], true) : '')."], 'response' => fx_capture(\$app->fxRequest('GET', '{$url}', [], \$headers, inertia: false))];";
    $cases[] = fx_run($name, $code, null, ['strip_translations' => empty($o['keepTranslations'])]);
    fwrite(STDERR, '.');
}
fwrite(STDERR, "\n");

// Panel::toSchema() called directly (unsplit navigation, no localization/csrf/translations).
$cases[] = fx_run('direct-toSchema', "\$panel = fx_current(fx_panel('admin', fn (AlfaSix\\Alfakit\\Panel \$panel) => \$panel->login()->pages([AlfaSix\\Alfakit\\Pages\\Dashboard::class]){$nav}->databaseNotifications()));\nFx\\Post::query()->create(['title' => 'Hello']);\n\$app->actingAs(fx_user());\nreturn ['json' => \$panel->toSchema()];");

fx_clean('panel');
fx_write('panel', 'Panel', [
    'class' => AlfaSix\Alfakit\Panel::class,
    'setup' => $setup,
    'notes' => 'Requests are made by Laravel\'s test client, which sends `Accept-Language: en-us,en;q=0.5` (Symfony Request::create default) unless the case sets it; browser locale detection is on by default, so that header picks `en`. Each case registers the panel `admin` (path /admin, middleware web) via fx_panel(): Panel::make("admin")->id("admin")->path("admin")->middleware(["web"])->default(), then chains ->login()->pages([Dashboard::class]) and the configuration shown in "php". The JSON of interest is response.body.props.alfakit (Panel::toSchema() + localization, csrf, translations and the split navigation, src/Panel/Concerns/HasInertiaProps.php:77) and its siblings alfakitAppearance / alfakitSidebarOpen / alfakitNavigationBadges, plus onceProps / deferredProps on the page object.',
    'methods' => fx_methods(AlfaSix\Alfakit\Panel::class),
    'cases' => $cases,
    'uncovered' => fx_uncovered(AlfaSix\Alfakit\Panel::class, $cases),
]);

// ---------------------------------------------------------------------------- primitives

$schemaCases = static function (array $list): array {
    $out = [];
    foreach ($list as $name => $expr) {
        $code = "fx_current(fx_panel('admin', fn (AlfaSix\\Alfakit\\Panel \$panel) => \$panel->login()->pages([AlfaSix\\Alfakit\\Pages\\Dashboard::class])));\n\$app->actingAs(fx_user());\nreturn {$expr};";
        $out[] = fx_run($name, $code);
    }

    return $out;
};

$NI = 'AlfaSix\Alfakit\Navigation\NavigationItem';
$items = $schemaCases([
    'label-only' => "{$NI}::make('Docs')",
    'url-icon' => "{$NI}::make('Docs')->url('https://alfakit.dev')->icon('book')",
    'url-new-tab' => "{$NI}::make('Docs')->url('https://alfakit.dev', true)",
    'open-url-in-new-tab' => "{$NI}::make('Docs')->url('https://alfakit.dev')->openUrlInNewTab()",
    'badge' => "{$NI}::make('Inbox')->url('/inbox')->badge(3)",
    'badge-color-tooltip' => "{$NI}::make('Inbox')->url('/inbox')->badge('new', 'danger')->badgeTooltip('Unread')",
    'badge-color-setter' => "{$NI}::make('Inbox')->url('/inbox')->badge(9)->badgeColor('success')",
    'badge-closure' => "{$NI}::make('Inbox')->url('/inbox')->badge(fn () => 42)",
    'active-when' => "{$NI}::make('Home')->url('/admin')->isActiveWhen(fn () => true)",
    'group-sort' => "{$NI}::make('Docs')->url('/docs')->group('Help')->sort(5)",
    'parent-item' => "{$NI}::make('Child')->url('/c')->parentItem('Parent')",
    'child-items' => "{$NI}::make('Parent')->url('/p')->childItems([{$NI}::make('A')->url('/p/a'), {$NI}::make('B')->url('/p/b')->badge(1)])",
    'hidden' => "{$NI}::make('Hidden')->url('/h')->hidden()",
    'visible-false' => "{$NI}::make('Invisible')->url('/h')->visible(false)",
    'label-closure' => "{$NI}::make(fn () => 'Closure label')->url('/c')",
]);
fx_write('panel', 'NavigationItem', ['class' => $NI, 'methods' => fx_methods($NI), 'cases' => $items, 'uncovered' => fx_uncovered($NI, $items)]);

$NG = 'AlfaSix\Alfakit\Navigation\NavigationGroup';
$groups = $schemaCases([
    'items' => "{$NG}::make('Content')->items([{$NI}::make('Posts')->url('/admin/posts')])",
    'unlabelled' => "{$NG}::make()->items([{$NI}::make('Home')->url('/admin')])",
    'icon-collapsed' => "{$NG}::make('Content')->icon('folder')->collapsed()->items([{$NI}::make('Posts')->url('/admin/posts')])",
    'not-collapsible' => "{$NG}::make('Content')->collapsible(false)->items([{$NI}::make('Posts')->url('/admin/posts')])",
    'extra-attributes' => "{$NG}::make('Content')->extraSidebarAttributes(['class' => 'x'])->extraTopbarAttributes(['data-test' => 'y'])->items([{$NI}::make('Posts')->url('/admin/posts')])",
    'label-setter' => "{$NG}::make()->label('Renamed')->items([{$NI}::make('Posts')->url('/admin/posts')])",
]);
fx_write('panel', 'NavigationGroup', ['class' => $NG, 'methods' => fx_methods($NG), 'cases' => $groups, 'uncovered' => fx_uncovered($NG, $groups)]);

$MI = 'AlfaSix\Alfakit\Navigation\MenuItem';
$menu = $schemaCases([
    'label-url-icon' => "{$MI}::make()->label('Docs')->url('https://alfakit.dev')->icon('book')",
    'new-tab' => "{$MI}::make()->label('Docs')->url('https://alfakit.dev', true)",
    'post-to-url' => "{$MI}::make()->label('Sign out')->postToUrl('/admin/logout')->color('danger')",
    'sort' => "{$MI}::make()->label('Second')->url('/2')->sort(2)",
    'closure-label' => "{$MI}::make()->label(fn () => 'Closure')->url('/c')",
]);
fx_write('panel', 'MenuItem', ['class' => $MI, 'methods' => fx_methods($MI), 'cases' => $menu, 'uncovered' => fx_uncovered($MI, $menu)]);

// Theme: the `theme` once prop for a custom theme registered on top of a built-in one.
$TH = 'AlfaSix\Alfakit\Theming\Theme';
$themes = [];
foreach ([
    'extends-alfakit' => "{$TH}::make('acme1')->extends('alfakit')",
    'all-options' => "{$TH}::make('acme2')->extends('soft')->label('Acme')->description('Brand theme')->font('Sora')->headingFont('Playfair Display')->sidebar(AlfaSix\\Alfakit\\Theming\\SidebarVariant::Floating)->density(AlfaSix\\Alfakit\\Theming\\Density::Compact)->radius('1rem')->colors(['primary' => '#ff6600'])->layout('topbar')->nav('pill')->header('banner')->surfaces('elevated')->inputs('filled')->buttons('pill')->tables('striped')->mobile('bottom')",
] as $name => $expr) {
    $code = "\$theme = {$expr};\n\$panel = fx_current(fx_panel('admin', fn (AlfaSix\\Alfakit\\Panel \$panel) => \$panel->login()->pages([AlfaSix\\Alfakit\\Pages\\Dashboard::class])->theme(\$theme)));\nreturn ['json' => \$panel->getThemeSchema(), 'attribute' => \$panel->getThemeAttribute()];";
    $themes[] = fx_run($name, $code);
}
fx_write('panel', 'Theme', ['class' => $TH, 'methods' => fx_methods($TH), 'cases' => $themes, 'uncovered' => fx_uncovered($TH, $themes)]);

// The client translation bundle (`alfakit.translations` once prop) for en and ar.
$bundle = [];
foreach (['en', 'ar'] as $locale) {
    $code = "\$panel = fx_current(fx_panel('admin', fn (AlfaSix\\Alfakit\\Panel \$panel) => \$panel->login()->locales(['en', 'ar'])));\napp()->setLocale('{$locale}');\nreturn ['json' => \$panel->getFrontendTranslations()];";
    $bundle[] = fx_run("bundle-{$locale}", $code, null, ['strip_translations' => false]);
}
fx_write('panel', 'translations', ['class' => 'AlfaSix\Alfakit\Localization\Concerns\HasLocalization::getFrontendTranslations', 'methods' => [], 'cases' => $bundle]);

fx_done('panel');
