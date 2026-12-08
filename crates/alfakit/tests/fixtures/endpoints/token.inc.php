<?php

/*
 * token.json: the SchemaContext token format and a raw token for Crypt compatibility.
 * context.json: every check ResolvesContext makes, with hand-minted tokens.
 */

use AlfaSix\Alfakit\Support\SchemaContext;

// ------------------------------------------------------------------ token.json

$app = fx_app();
try {
    $key = (string) config('app.key');
    $plaintext = json_encode([
        'panel' => 'admin',
        'page' => 'FxEndpoints\\ToolsPage',
        'parameters' => ['record' => '1'],
        'component' => 'table',
        'user' => '1',
        'issued_at' => 1767268800,
    ], JSON_THROW_ON_ERROR);
    $raw = Illuminate\Support\Facades\Crypt::encryptString($plaintext);
    $envelope = json_decode(base64_decode($raw), true);
    $fromContext = (new SchemaContext('admin', 'FxEndpoints\\ToolsPage', ['record' => '1'], 'table', '1', 1767268800))->toToken();
    fx_write(FXE_FOLDER, 'token', [
        'endpoint' => 'SchemaContext token',
        'description' => 'SchemaContext::toToken() = Crypt::encryptString(json_encode({panel, page, parameters, component, user, issued_at})) with Laravel\'s encrypter: AES-256-CBC, key = base64-decoded app.key (after "base64:"), random 16-byte IV, value = base64(openssl ciphertext of the plaintext, PKCS7), mac = hex(HMAC-SHA256(key, base64(iv) . value)), tag = ""; token = base64(json_encode({iv, value, mac, tag})) (json_encode escapes "/" as "\\/"). encryptString does not PHP-serialize. Decrypt: base64-decode, JSON, verify mac (hash_equals), decrypt; Laravel also tries app.previous_keys. fromToken(): any decrypt/JSON failure or missing string panel/page → 400 "Invalid Alfakit context token.". Expiry: issued_at + alfakit.token_lifetime (default 1440) minutes < now → 419 (0 disables). user: auth id on the panel guard as a string, null for guests. parameters: route parameters of the page (record, tenant, …); an empty map serialises as [].',
        'methods' => fx_methods(SchemaContext::class),
        'source' => fx_ref(SchemaContext::class),
        'cases' => [[
            'name' => 'raw token encrypted with the fixed app.key (decrypt in Rust and compare to plaintext)',
            'php' => 'Crypt::encryptString($plaintext)',
            'app_key' => $key,
            'plaintext' => $plaintext,
            'token' => $raw,
            'envelope' => $envelope,
        ], [
            'name' => 'SchemaContext::toToken() output (decrypts to plaintext)',
            'php' => "(new SchemaContext('admin', 'FxEndpoints\\\\ToolsPage', ['record' => '1'], 'table', '1', 1767268800))->toToken()",
            'app_key' => $key,
            'plaintext' => Illuminate\Support\Facades\Crypt::decryptString($fromContext),
            'token' => $fromContext,
        ], [
            'name' => 'plaintext shape',
            'php' => 'json_encode([...])',
            'json_schema' => [
                'panel' => 'string: panel id',
                'page' => 'string: page class (must be a Page subclass)',
                'parameters' => 'object|[]: route parameters of the page (record key, tenant key, …)',
                'component' => 'string|null: schema/table/component the token was issued for (wins over the request\'s `component` input)',
                'user' => 'string|null: auth identifier on the panel guard, as a string; null for guests',
                'issued_at' => 'int: unix seconds',
            ],
        ]],
    ]);
} finally {
    $app->down();
}

// ------------------------------------------------------------------ context.json

$ping = "FxEndpoints\\ToolsPage::\$actions = fn () => [AlfaSix\\Alfakit\\Actions\\Action::make('ping')->action(fn () => null)];\nfxe_panel();\n";
$send = "return fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['token' => \$token, 'action' => 'ping']);";
$tenantSetup = "config()->set('auth.providers.users.model', FxEndpoints\\TenantUser::class);\nFxEndpoints\\ToolsPage::\$actions = fn () => [AlfaSix\\Alfakit\\Actions\\Action::make('ping')->action(fn () => null)];\nfx_panel('admin', fn (\$p) => \$p->login()->tenant(Fx\\Team::class, slugAttribute: 'slug')->pages([FxEndpoints\\ToolsPage::class]));\n\$user = FxEndpoints\\TenantUser::query()->create(['name' => 'T', 'email' => 't@example.com', 'password' => 'p']);\n\$a = Fx\\Team::query()->create(['name' => 'Alpha', 'slug' => 'alpha']);\n\$b = Fx\\Team::query()->create(['name' => 'Beta', 'slug' => 'beta']);\n";
$contextCases = [];
foreach ([
    'valid token (baseline): 200 {result}' => $ping."\$app->actingAs(fx_user());\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class);\n".$send,
    'missing token: 400' => $ping."\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['action' => 'ping']);",
    'token in the query string (GET endpoints)' => $ping."\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/actions/modal', ['token' => fxe_mint(FxEndpoints\\ToolsPage::class), 'action' => 'ping']);",
    'garbage token: 400' => $ping."\$app->actingAs(fx_user());\n\$token = 'not-a-token';\n".$send,
    'garbage token, Inertia request: 400' => $ping."\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['token' => 'x', 'action' => 'ping'], FXE_INERTIA);",
    'another encrypted value of the app (no panel/page): 400' => $ping."\$app->actingAs(fx_user());\n\$token = Illuminate\\Support\\Facades\\Crypt::encryptString(json_encode(['max' => 10]));\n".$send,
    'page class is not a Page: 400' => $ping."\$app->actingAs(fx_user());\n\$token = fxe_mint(Fx\\Post::class);\n".$send,
    'token of another panel: 403' => $ping."fx_panel('other', fn (\$p) => \$p->login()->pages([FxEndpoints\\ToolsPage::class]), default: false);\n\$app->actingAs(fx_user());\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['panel' => 'other']);\n".$send,
    'token issued to another user: 403' => $ping."\$app->actingAs(fx_user());\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['user' => '2']);\n".$send,
    'user token sent by a guest: 403' => $ping."fx_user();\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['user' => '1']);\n".$send,
    'expired (issued_at + token_lifetime minutes < now): 419' => $ping."\$app->actingAs(fx_user());\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['issued_at' => now()->subMinutes(1441)->getTimestamp()]);\n".$send,
    'token_lifetime 0 disables expiry' => $ping."config()->set('alfakit.token_lifetime', 0);\n\$app->actingAs(fx_user());\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['issued_at' => 1]);\n".$send,
    'guest token for an authenticated page: 401' => $ping."\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['user' => null]);\n".$send,
    'canAccess() false: 403' => $ping."FxEndpoints\\ToolsPage::\$allowed = false;\n\$app->actingAs(fx_user());\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class);\ntry {\n    return fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['token' => \$token, 'action' => 'ping']);\n} finally {\n    FxEndpoints\\ToolsPage::\$allowed = true;\n}",
    'panel auth middleware re-run (unverified user, emailVerification())' => "config()->set('auth.providers.users.model', FxEndpoints\\VerifiableUser::class);\nFxEndpoints\\ToolsPage::\$actions = fn () => [AlfaSix\\Alfakit\\Actions\\Action::make('ping')->action(fn () => null)];\nfx_panel('admin', fn (\$p) => \$p->login()->emailVerification()->pages([FxEndpoints\\ToolsPage::class]));\n\$app->actingAs(FxEndpoints\\VerifiableUser::query()->create(['name' => 'V', 'email' => 'v@example.com', 'password' => 'p']));\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class);\n".$send,
    'guest page token (login) sent by a guest: ok' => "fxe_panel();\n\$token = fxe_token(\$app, '/admin/login');\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/schema/refresh', ['token' => \$token, 'component' => 'form', 'state' => ['email' => 'a@example.com']]);",
    'tenant in the token the user does not belong to: 404' => $tenantSetup."\$app->actingAs(\$user);\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['parameters' => ['tenant' => 'alpha']]);\n".$send,
    'tenant in the URL differs from the token: 404' => $tenantSetup."\$user->teams()->attach([\$a->getKey(), \$b->getKey()]);\n\$app->actingAs(\$user);\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['parameters' => ['tenant' => 'alpha']]);\nreturn fxe_send(\$app, 'POST', '/admin/beta/_alfakit/actions', ['token' => \$token, 'action' => 'ping']);",
    'tenant in the URL matches the token: ok' => $tenantSetup."\$user->teams()->attach([\$a->getKey(), \$b->getKey()]);\n\$app->actingAs(\$user);\n\$token = fxe_mint(FxEndpoints\\ToolsPage::class, ['parameters' => ['tenant' => 'alpha']]);\nreturn fxe_send(\$app, 'POST', '/admin/alpha/_alfakit/actions', ['token' => \$token, 'action' => 'ping']);",
] as $name => $code) {
    fwrite(STDOUT, "  context: {$name}\n");
    $GLOBALS['fxe_referer'] = null;
    $contextCases[] = fxe_stabilise(fx_run($name, $code));
}
fx_write(FXE_FOLDER, 'context', [
    'endpoint' => 'ResolvesContext (every token-authorised endpoint)',
    'description' => 'Checks of Http/Controllers/Concerns/ResolvesContext.php before any token endpoint (actions, actions/modal, schema/*, table/*, pages/call, dashboard/layout, conflicts, standalone/components; undo checks the context stored in its claims). Order: token present in body or query (400) → decrypts to {panel,page} (400) → panel == current panel (403) → page is a Page subclass (400) → user == token user (403) → not expired (419) → authorizePageContext: page needs auth and no user (401, unless guestAccess), canAccessPanel (403), panel auth middleware re-run without Authenticate (its 401/403/404, else 403), tenant from the token must exist and belong to the user (404), URL tenant == token tenant (404), guestAccess closure (401), canAccess() (403).',
    'methods' => fx_methods(AlfaSix\Alfakit\Http\Controllers\ActionController::class),
    'setup' => $setup,
    'cases' => $contextCases,
]);
