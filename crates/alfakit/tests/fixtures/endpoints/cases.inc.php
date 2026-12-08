<?php

/*
 * Endpoint cases: $case(routeName, caseName, php). Each php block runs in a fresh app with
 * `$app` (FixtureApp) and returns ['request' => …, 'response' => …] (fxe_send()) or
 * ['steps' => [label => fxe_send(…), …]] for multi-request flows.
 */

$A = 'AlfaSix\Alfakit\Actions\Action';
$TI = 'AlfaSix\Alfakit\Forms\Components\TextInput';
$N = 'AlfaSix\Alfakit\Notifications\Notification';

// ================================================================== actions.execute

$exec = static function (string $name, string $actions, array $body, string $headers = 'FXE_INERTIA', string $before = '') use ($case): void {
    $bodyPhp = var_export($body, true);
    $case('internal.actions.execute', $name, <<<PHP
FxEndpoints\\ToolsPage::\$actions = fn () => [{$actions}];
fxe_panel();
\$app->actingAs(fx_user());
{$before}
\$token = fxe_token(\$app, '/admin/tools');
return fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['token' => \$token, ...{$bodyPhp}], {$headers});
PHP);
};

$exec('header action, Inertia visit: 302 back, flash alfakitAction success', "{$A}::make('ping')->action(fn () => null)", ['action' => 'ping', 'data' => [], 'arguments' => []]);
$exec('header action, JSON request: {result}', "{$A}::make('ping')->action(fn () => ['pong' => true])", ['action' => 'ping'], 'FXE_JSON');
$exec('notification sent by the handler is flashed (alfakitNotifications)', "{$A}::make('notify')->action(fn () => {$N}::make()->title('Saved')->body('All good')->success()->send())", ['action' => 'notify']);
$exec('arguments reach the handler', "{$A}::make('args')->action(fn (array \$arguments) => {$N}::make()->title('n='.(\$arguments['n'] ?? '-'))->send())", ['action' => 'args', 'arguments' => ['n' => 3]]);
$exec('form invalid, Inertia: 302 back with errors in the session', "{$A}::make('rename')->form([{$TI}::make('title')->required()])->action(fn (array \$data) => null)", ['action' => 'rename', 'data' => ['title' => '']]);
$exec('form invalid, JSON: 422 {message, errors}', "{$A}::make('rename')->form([{$TI}::make('title')->required()])->action(fn (array \$data) => null)", ['action' => 'rename', 'data' => ['title' => '']], 'FXE_JSON');
$exec('form valid: handler receives validated data', "{$A}::make('rename')->form([{$TI}::make('title')->required()])->action(fn (array \$data) => {$N}::make()->title('Renamed to '.\$data['title'])->send())", ['action' => 'rename', 'data' => ['title' => 'New']]);
$exec('halt(): flash status halted, 302 back', "{$A}::make('stop')->action(fn (\\AlfaSix\\Alfakit\\Actions\\Action \$action) => \$action->halt())", ['action' => 'stop']);
$exec('cancel(): flash status cancelled, 302 back', "{$A}::make('stop')->action(fn (\\AlfaSix\\Alfakit\\Actions\\Action \$action) => \$action->cancel())", ['action' => 'stop']);
$exec('successRedirectUrl(): 302 to the URL', "{$A}::make('go')->action(fn () => null)->successRedirectUrl('/admin/posts')", ['action' => 'go']);
$exec('handler returns a redirect (Inertia): returned as is, flash success', "{$A}::make('go')->action(fn () => redirect('/admin/posts'))", ['action' => 'go']);
$exec('handler returns a download (Inertia): stored, flash download (signed URL)', "{$A}::make('export')->action(fn () => response()->streamDownload(fn () => print('a,b'), 'posts.csv', ['Content-Type' => 'text/csv']))", ['action' => 'export']);
$exec('handler returns a download (JSON): the file itself', "{$A}::make('export')->action(fn () => response()->streamDownload(fn () => print('a,b'), 'posts.csv', ['Content-Type' => 'text/csv']))", ['action' => 'export'], 'FXE_JSON');
$exec('link action cannot be executed: 400', "{$A}::make('docs')->url('https://example.com')", ['action' => 'docs'], 'FXE_JSON');
$exec('unknown action: 404', "{$A}::make('ping')->action(fn () => null)", ['action' => 'nope'], 'FXE_JSON');
$exec('missing action name: 400', "{$A}::make('ping')->action(fn () => null)", ['action' => ''], 'FXE_JSON');
$exec('hidden action', "{$A}::make('secret')->hidden()->action(fn () => null)", ['action' => 'secret'], 'FXE_JSON');
$exec('unauthorised action (authorize(false))', "{$A}::make('admin')->authorize(false)->action(fn () => null)", ['action' => 'admin'], 'FXE_JSON');
$exec('unauthorised but shown (authorizationNotification()): danger notification', "{$A}::make('admin')->authorize(false)->authorizationNotification()->authorizationMessage('Ask an admin')->action(fn () => null)", ['action' => 'admin']);
$exec('rate limited: second call', "{$A}::make('limited')->rateLimit(1)->action(fn () => null)", ['action' => 'limited'], 'FXE_INERTIA', "\$t = fxe_token(\$app, '/admin/tools'); fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['token' => \$t, 'action' => 'limited'], FXE_INERTIA); app('session.store')->forget('inertia');");
$exec('password confirmation required, none sent', "{$A}::make('danger')->requiresPasswordConfirmation()->action(fn () => null)", ['action' => 'danger'], 'FXE_JSON');
$exec('password confirmation: wrong password', "{$A}::make('danger')->requiresPasswordConfirmation()->action(fn () => null)", ['action' => 'danger', AlfaSix\Alfakit\Actions\Action::PASSWORD_CONFIRMATION_INPUT => 'wrong'], 'FXE_JSON');
$exec('password confirmation: right password', "{$A}::make('danger')->requiresPasswordConfirmation()->action(fn () => null)", ['action' => 'danger', AlfaSix\Alfakit\Actions\Action::PASSWORD_CONFIRMATION_INPUT => 'password']);
$exec('nested modal action (parent>child) with mountedData', "{$A}::make('parent')->form([{$TI}::make('a')])->registerModalActions([{$A}::make('child')->action(fn () => {$N}::make()->title('child ran')->send())])->action(fn () => null)", ['action' => 'parent>child', 'mountedData' => [['a' => 'x']]]);
$exec('undoable custom action: flashed notification carries an undo token', "{$A}::make('soft')->undoable(fn () => null)->action(fn () => null)", ['action' => 'soft']);

$case('internal.actions.execute', 'record action on the resource table (delete), Inertia', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1); fxe_post(2);
$token = fxe_token($app, '/admin/posts');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'record' => '1'], FXE_INERTIA);
$out['response']['trashed'] = Fx\Post::onlyTrashed()->pluck('id')->all();
return $out;
PHP);
$case('internal.actions.execute', 'record action: unknown record 404', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1);
$token = fxe_token($app, '/admin/posts');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'record' => '999'], FXE_JSON);
PHP);
$case('internal.actions.execute', 'record action that is a link (edit): 400', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1);
$token = fxe_token($app, '/admin/posts');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'table', 'action' => 'edit', 'record' => '1'], FXE_JSON);
PHP);
$case('internal.actions.execute', 'bulk action with records[] (DeleteBulkAction)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1); fxe_post(2); fxe_post(3);
$token = fxe_token($app, '/admin/posts');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'bulk' => true, 'records' => ['1', '2']], FXE_INERTIA);
$out['response']['remaining'] = Fx\Post::query()->pluck('id')->all();
return $out;
PHP);
$case('internal.actions.execute', 'bulk action with allRecords and search (select all matching)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1); fxe_post(2, ['title' => 'Other']);
$token = fxe_token($app, '/admin/posts');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'bulk' => true, 'allRecords' => true, 'search' => 'Other'], FXE_INERTIA);
$out['response']['remaining'] = Fx\Post::query()->pluck('id')->all();
return $out;
PHP);
$case('internal.actions.execute', 'user menu action (component Panel::USER_MENU_COMPONENT)', <<<'PHP'
fxe_panel(fn ($p) => $p->userMenuItems([AlfaSix\Alfakit\Actions\Action::make('hello')->action(fn () => AlfaSix\Alfakit\Notifications\Notification::make()->title('Hello')->send())]));
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => AlfaSix\Alfakit\Panel::USER_MENU_COMPONENT, 'action' => 'hello'], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'create page form submit (create action of CreateRecord)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/posts/create');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'create', 'data' => ['title' => 'Hello', 'body' => 'World']], FXE_INERTIA);
$out['response']['created'] = Fx\Post::query()->get(['id', 'title', 'body'])->toArray();
return $out;
PHP);
$case('internal.actions.execute', 'create page form submit: validation error (Inertia)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/posts/create');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'create', 'data' => ['title' => '']], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'edit page form submit (save action of EditRecord)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1);
$token = fxe_token($app, '/admin/posts/1/edit');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'save', 'data' => ['title' => 'Changed', 'body' => null]], FXE_INERTIA);
$out['response']['record'] = Fx\Post::query()->find(1)?->only(['id', 'title']);
return $out;
PHP);
$case('internal.actions.execute', 'login form (guest token): wrong credentials', <<<'PHP'
fxe_panel();
fx_user();
$token = fxe_token($app, '/admin/login');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'authenticate', 'data' => ['email' => 'ada@example.com', 'password' => 'wrong', 'remember' => false]], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'login form (guest token): success', <<<'PHP'
fxe_panel();
fx_user();
$token = fxe_token($app, '/admin/login');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'authenticate', 'data' => ['email' => 'ada@example.com', 'password' => 'password', 'remember' => true]], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'login form: sixth failure is rate limited', <<<'PHP'
fxe_panel();
fx_user();
$token = fxe_token($app, '/admin/login');
for ($i = 0; $i < 5; $i++) {
    fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'authenticate', 'data' => ['email' => 'ada@example.com', 'password' => 'wrong']], FXE_INERTIA);
}
app('session.store')->forget('errors');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'authenticate', 'data' => ['email' => 'ada@example.com', 'password' => 'wrong']], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'register form (guest token): success', <<<'PHP'
fxe_panel();
$token = fxe_token($app, '/admin/register');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'register', 'data' => ['name' => 'Bob', 'email' => 'bob@example.com', 'password' => 'secret-password-1', 'password_confirmation' => 'secret-password-1']], FXE_INERTIA);
$out['response']['users'] = Fx\User::query()->pluck('email')->all();
return $out;
PHP);
$case('internal.actions.execute', 'register form (guest token): validation errors (JSON)', <<<'PHP'
fxe_panel();
fx_user();
$token = fxe_token($app, '/admin/register');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'register', 'data' => ['name' => '', 'email' => 'ada@example.com', 'password' => 'a', 'password_confirmation' => 'b']], FXE_JSON);
PHP);
$case('internal.actions.execute', 'request password reset (guest token)', <<<'PHP'
Illuminate\Support\Facades\Notification::fake();
fxe_panel();
fx_user();
$token = fxe_token($app, '/admin/password-reset/request');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'request', 'data' => ['email' => 'ada@example.com']], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'reset password (guest token; broker token and email in the page URL)', <<<'PHP'
fxe_panel();
$user = fx_user();
$reset = Illuminate\Support\Facades\Password::broker()->createToken($user);
$token = fxe_token($app, '/admin/password-reset/reset?token='.$reset.'&email=ada@example.com');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'reset', 'data' => ['email' => 'ada@example.com', 'password' => 'new-password-123', 'password_confirmation' => 'new-password-123']], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'profile save', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/profile');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'save', 'data' => ['name' => 'Ada Lovelace', 'email' => 'ada@example.com', 'password' => null, 'password_confirmation' => null]], FXE_INERTIA);
$out['response']['user'] = Fx\User::query()->find(1)?->only(['name', 'email']);
return $out;
PHP);

$case('internal.actions.execute', 'field action (component field:form::slug): JSON with the form diff and notifications', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'field:form::slug', 'action' => 'generate', 'state' => ['title' => 'Hello World', 'slug' => null, 'category_id' => null]]);
PHP);
$case('internal.actions.execute', 'field action: unknown field 404, unknown action 404, malformed reference 400', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
return ['steps' => [
    'unknown field' => fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'field:form::nope', 'action' => 'generate', 'state' => []]),
    'unknown action' => fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'field:form::slug', 'action' => 'nope', 'state' => []]),
    'malformed' => fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'field:slug', 'action' => 'generate', 'state' => []]),
]];
PHP);

// ================================================================== actions.modal

$modal = static function (string $name, string $actions, array $body, string $method = 'GET') use ($case): void {
    $bodyPhp = var_export($body, true);
    $case('internal.actions.modal', $name, <<<PHP
FxEndpoints\\ToolsPage::\$actions = fn () => [{$actions}];
fxe_panel();
\$app->actingAs(fx_user());
\$token = fxe_token(\$app, '/admin/tools');
return fxe_send(\$app, '{$method}', '/admin/_alfakit/actions/modal', ['token' => \$token, ...{$bodyPhp}]);
PHP);
};
$modal('GET: modal schema of an action with a form', "{$A}::make('rename')->modalHeading('Rename')->modalDescription('Pick a title')->form([{$TI}::make('title')->required()])->fillForm(['title' => 'Old'])->action(fn () => null)", ['action' => 'rename']);
$modal('POST: same answer (field actions send their state)', "{$A}::make('rename')->form([{$TI}::make('title')])->action(fn () => null)", ['action' => 'rename'], 'POST');
$modal('confirmation modal (requiresConfirmation)', "{$A}::make('purge')->requiresConfirmation()->color('danger')->icon('trash')->action(fn () => null)", ['action' => 'purge']);
$modal('mountUsing halts: {cancelled: true, notifications}', "{$A}::make('rename')->form([{$TI}::make('title')])->mountUsing(function (\\AlfaSix\\Alfakit\\Actions\\Action \$action) { {$N}::make()->title('Locked')->warning()->send(); \$action->halt(); })->action(fn () => null)", ['action' => 'rename']);
$modal('hidden action', "{$A}::make('secret')->hidden()->form([])->action(fn () => null)", ['action' => 'secret']);
$modal('unauthorised (shown with tooltip): 403', "{$A}::make('admin')->authorize(false)->authorizationTooltip()->requiresConfirmation()->action(fn () => null)", ['action' => 'admin']);
$modal('nested action modal (parent>child)', "{$A}::make('parent')->form([{$TI}::make('a')])->registerModalActions([{$A}::make('child')->requiresConfirmation()->action(fn () => null)])->action(fn () => null)", ['action' => 'parent>child']);
$modal('password confirmation modal', "{$A}::make('danger')->requiresPasswordConfirmation()->action(fn () => null)", ['action' => 'danger']);
$case('internal.actions.modal', 'bulk action modal on the resource table', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1); fxe_post(2);
$token = fxe_token($app, '/admin/posts');
return fxe_send($app, 'GET', '/admin/_alfakit/actions/modal', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'bulk' => 1, 'records' => ['1', '2']]);
PHP);
$case('internal.actions.modal', 'record action modal (delete) on the resource table', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1);
$token = fxe_token($app, '/admin/posts');
return fxe_send($app, 'GET', '/admin/_alfakit/actions/modal', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'record' => '1']);
PHP);

$case('internal.actions.modal', 'field action modal (POST with the form state)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
return fxe_send($app, 'POST', '/admin/_alfakit/actions/modal', ['token' => $token, 'component' => 'field:form::slug', 'action' => 'generate', 'state' => ['title' => 'x']]);
PHP);

// ================================================================== schema.*

$tools = static function (string $route, string $name, string $method, string $url, array $body, string $before = '') use ($case): void {
    $bodyPhp = var_export($body, true);
    $case($route, $name, <<<PHP
fxe_panel();
\$app->actingAs(fx_user());
{$before}
\$token = fxe_token(\$app, '/admin/tools');
return fxe_send(\$app, '{$method}', '{$url}', ['token' => \$token, ...{$bodyPhp}]);
PHP);
};
$tools('internal.schema.refresh', 'afterStateUpdated sets another field: full payload', 'POST', '/admin/_alfakit/schema/refresh', ['component' => 'form', 'state' => ['title' => 'Hello World', 'slug' => null, 'category_id' => null], 'path' => 'title', 'old' => null]);
$case('internal.schema.refresh', 'with fingerprints: only what changed', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
$first = fxe_send($app, 'POST', '/admin/_alfakit/schema/refresh', ['token' => $token, 'component' => 'form', 'state' => ['title' => 'A', 'slug' => null]]);
$fingerprints = json_decode(json_encode($first['response']['body']), true)['fingerprints'] ?? [];
return ['steps' => ['first (no fingerprints)' => $first, 'second (fingerprints sent)' => fxe_send($app, 'POST', '/admin/_alfakit/schema/refresh', ['token' => $token, 'component' => 'form', 'state' => ['title' => 'Hello World', 'slug' => 'a'], 'path' => 'title', 'old' => 'A', 'fingerprints' => $fingerprints])]];
PHP);
$tools('internal.schema.refresh', 'unknown schema: 404', 'POST', '/admin/_alfakit/schema/refresh', ['component' => 'nope', 'state' => []]);
$tools('internal.schema.refresh', 'action form (component action:NAME)', 'POST', '/admin/_alfakit/schema/refresh', ['component' => 'action:rename', 'state' => ['title' => 'x'], 'path' => 'title'], "FxEndpoints\\ToolsPage::\$actions = fn () => [{$A}::make('rename')->form([{$TI}::make('title')->live()->afterStateUpdated(fn (\$set, \$state) => \$set('upper', strtoupper((string) \$state))), {$TI}::make('upper')])->action(fn () => null)];");
$tools('internal.schema.refresh', 'hidden action form: 403', 'POST', '/admin/_alfakit/schema/refresh', ['component' => 'action:rename', 'state' => []], "FxEndpoints\\ToolsPage::\$actions = fn () => [{$A}::make('rename')->hidden()->form([{$TI}::make('title')])];");

$cats = "Fx\\Category::query()->create(['name' => 'News']); Fx\\Category::query()->create(['name' => 'Newsletter']); Fx\\Category::query()->create(['name' => 'Other']);";
$tools('internal.schema.options', 'searchable select: options for search', 'GET', '/admin/_alfakit/schema/options', ['component' => 'form', 'path' => 'category_id', 'search' => 'News'], $cats);
$tools('internal.schema.options', 'labels for values[]', 'GET', '/admin/_alfakit/schema/options', ['component' => 'form', 'path' => 'category_id', 'values' => ['2']], $cats);
$tools('internal.schema.options', 'not a select: 404', 'GET', '/admin/_alfakit/schema/options', ['component' => 'form', 'path' => 'title', 'search' => 'x']);

$tools('internal.schema.validate', 'wizard step valid: 204', 'POST', '/admin/_alfakit/schema/validate', ['component' => 'form:wizard', 'state' => ['email' => 'a@example.com'], 'step' => 'account']);
$tools('internal.schema.validate', 'wizard step invalid: 422 with that step\'s errors only', 'POST', '/admin/_alfakit/schema/validate', ['component' => 'form:wizard', 'state' => ['email' => 'not-an-email', 'name' => ''], 'step' => 'account']);
$tools('internal.schema.validate', 'unknown step: 404', 'POST', '/admin/_alfakit/schema/validate', ['component' => 'form:wizard', 'state' => [], 'step' => 'nope']);

$tools('internal.schema.deferred', 'deferLoading() component: its schema', 'POST', '/admin/_alfakit/schema/deferred', ['component' => 'form::later']);
$tools('internal.schema.deferred', 'missing component: 400', 'POST', '/admin/_alfakit/schema/deferred', []);
$tools('internal.schema.deferred', 'malformed reference: 400', 'POST', '/admin/_alfakit/schema/deferred', ['component' => 'form-later']);
$tools('internal.schema.deferred', 'unknown key: 404', 'POST', '/admin/_alfakit/schema/deferred', ['component' => 'form::nope']);
$tools('internal.schema.deferred', 'only=badge on a non-tab: 404', 'POST', '/admin/_alfakit/schema/deferred', ['component' => 'form::later', 'only' => 'badge']);

// ================================================================== table.*

$table = static function (string $route, string $name, string $url, array $body, string $tweak = '', string $headers = 'FXE_JSON', string $after = '') use ($case): void {
    $bodyPhp = var_export($body, true);
    $case($route, $name, <<<PHP
{$tweak}
fxe_panel();
\$app->actingAs(fx_user());
fxe_post(1); fxe_post(2); fxe_post(3);
\$token = fxe_token(\$app, '/admin/posts');
\$out = fxe_send(\$app, 'POST', '{$url}', ['token' => \$token, ...{$bodyPhp}], {$headers});
{$after}
return \$out;
PHP);
};
$state = "\$out['response']['records'] = Fx\\Post::query()->orderBy('id')->get(['id', 'title', 'is_published', 'rating'])->toArray();";
$table('internal.table.cell', 'ToggleColumn: JSON {state}', '/admin/_alfakit/table/cell', ['component' => 'table', 'column' => 'is_published', 'record' => '2', 'state' => true], after: $state);
$table('internal.table.cell', 'TextInputColumn: Inertia → 302 back', '/admin/_alfakit/table/cell', ['component' => 'table', 'column' => 'rating', 'record' => '1', 'state' => '9'], headers: 'FXE_INERTIA', after: $state);
$table('internal.table.cell', 'TextInputColumn rules fail: 422', '/admin/_alfakit/table/cell', ['component' => 'table', 'column' => 'rating', 'record' => '1', 'state' => 'abc'], 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->columns([AlfaSix\Alfakit\Tables\Columns\TextInputColumn::make(\'rating\')->rules([\'integer\'])]);');
$table('internal.table.cell', 'plain TextColumn (not editable): 404', '/admin/_alfakit/table/cell', ['component' => 'table', 'column' => 'title', 'record' => '1', 'state' => 'x']);
$table('internal.table.cell', 'unknown record: 404', '/admin/_alfakit/table/cell', ['component' => 'table', 'column' => 'is_published', 'record' => '99', 'state' => true]);
$table('internal.table.cell', 'unknown table component: 404', '/admin/_alfakit/table/cell', ['component' => 'table:nope', 'column' => 'is_published', 'record' => '1', 'state' => true]);

$sheet = 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->spreadsheet()->columns([AlfaSix\Alfakit\Tables\Columns\TextColumn::make(\'title\')->editable()->rules([\'required\', \'max:20\']), AlfaSix\Alfakit\Tables\Columns\TextColumn::make(\'rating\')->editable()->rules([\'integer\'])]);';
$table('internal.table.cells', 'spreadsheet batch save', '/admin/_alfakit/table/cells', ['component' => 'table', 'changes' => [['record' => '1', 'column' => 'title', 'state' => 'One', 'original' => 'Post 1'], ['record' => '2', 'column' => 'rating', 'state' => '7']]], $sheet, after: $state);
$table('internal.table.cells', 'spreadsheet: invalid change (atomic) → 422 with errors', '/admin/_alfakit/table/cells', ['component' => 'table', 'changes' => [['record' => '1', 'column' => 'title', 'state' => ''], ['record' => '2', 'column' => 'rating', 'state' => '7']]], $sheet, after: $state);
$table('internal.table.cells', 'spreadsheet dry run', '/admin/_alfakit/table/cells', ['component' => 'table', 'dryRun' => true, 'changes' => [['record' => '1', 'column' => 'title', 'state' => ''], ['record' => '2', 'column' => 'title', 'state' => 'Fine']]], $sheet, after: $state);
$table('internal.table.cells', 'changes not a list: 422', '/admin/_alfakit/table/cells', ['component' => 'table', 'changes' => ['a' => 1]], $sheet);

$reorder = 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->reorderable(\'rating\');';
$table('internal.table.reorder', 'reorderable: JSON {ok}', '/admin/_alfakit/table/reorder', ['component' => 'table', 'order' => ['3', '1', '2']], $reorder, after: $state);
$table('internal.table.reorder', 'reorderable: Inertia → 302 back', '/admin/_alfakit/table/reorder', ['component' => 'table', 'order' => ['2', '3', '1']], $reorder, 'FXE_INERTIA', $state);
$table('internal.table.reorder', 'table not reorderable: ok, nothing changes', '/admin/_alfakit/table/reorder', ['component' => 'table', 'order' => ['3', '1', '2']], after: $state);

$columns = 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->reorderableColumns();';
$table('internal.table.columns', 'reorderableColumns: persisted order', '/admin/_alfakit/table/columns', ['component' => 'table', 'columns' => ['rating', 'title', 'is_published']], $columns, after: "\$out['response']['userPreferences'] = Illuminate\\Support\\Facades\\DB::table('alfakit_user_preferences')->get()->map(fn (\$r) => (array) \$r)->all();");
$table('internal.table.columns', 'Inertia → 302 back', '/admin/_alfakit/table/columns', ['component' => 'table', 'columns' => ['rating', 'title']], $columns, 'FXE_INERTIA');
$table('internal.table.columns', 'default (columns reorderable unless the table has a content layout)', '/admin/_alfakit/table/columns', ['component' => 'table', 'columns' => ['rating']]);
$table('internal.table.columns', 'reorderableColumns(false): 404', '/admin/_alfakit/table/columns', ['component' => 'table', 'columns' => ['rating']], 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->reorderableColumns(false);');

$table('internal.table.totals', 'deferTotals: count and summaries', '/admin/_alfakit/table/totals', ['component' => 'table'], 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->deferTotals()->columns([AlfaSix\Alfakit\Tables\Columns\TextColumn::make(\'title\'), AlfaSix\Alfakit\Tables\Columns\TextColumn::make(\'rating\')->summarize(AlfaSix\Alfakit\Tables\Columns\Summarizers\Sum::make())]);');
$table('internal.table.totals', 'deferTotals with search', '/admin/_alfakit/table/totals', ['component' => 'table', 'search' => 'Post 2'], 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->deferTotals();');

$views = 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->savedViews();';
$table('internal.table.views', 'create a view', '/admin/_alfakit/table/views', ['component' => 'table', 'operation' => 'create', 'name' => 'My view', 'search' => 'Post'], $views);
$table('internal.table.views', 'create: blank name → 422', '/admin/_alfakit/table/views', ['component' => 'table', 'operation' => 'create', 'name' => '  '], $views);
$table('internal.table.views', 'rename, update, share, default, bogus, delete', '/admin/_alfakit/table/views', ['component' => 'table', 'operation' => 'create', 'name' => 'First'], $views, after: <<<'PHP'
$slug = json_decode(json_encode($out['response']['body']), true)['view'] ?? null;
$steps = ['create' => $out];
foreach ([['operation' => 'rename', 'target' => $slug, 'name' => 'Renamed'], ['operation' => 'update', 'target' => $slug], ['operation' => 'share', 'target' => $slug, 'shared' => true], ['operation' => 'default', 'target' => $slug], ['operation' => 'default', 'none' => true], ['operation' => 'bogus', 'target' => $slug], ['operation' => 'delete', 'target' => $slug], ['operation' => 'delete', 'target' => $slug]] as $i => $body) {
    $steps[$i.' '.$body['operation']] = fxe_send($app, 'POST', '/admin/_alfakit/table/views', ['token' => $token, 'component' => 'table', ...$body]);
}
$out = ['steps' => $steps];
PHP);
$table('internal.table.views', 'default (saved views follow the panel\'s tableSavedViews(), on)', '/admin/_alfakit/table/views', ['component' => 'table', 'operation' => 'create', 'name' => 'x']);
$table('internal.table.views', 'savedViews(false): 404', '/admin/_alfakit/table/views', ['component' => 'table', 'operation' => 'create', 'name' => 'x'], 'FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->savedViews(false);');

// ================================================================== locale

$case('internal.locale', 'switch locale: session key, cookie, 302 back', <<<'PHP'
fxe_panel(fn ($p) => $p->locales(['en', 'ar']));
$app->actingAs(fx_user());
return fxe_send($app, 'POST', '/admin/_alfakit/locale', ['locale' => 'ar'], FXE_INERTIA);
PHP);
$case('internal.locale', 'unknown locale (Inertia): 302 back with errors', <<<'PHP'
fxe_panel(fn ($p) => $p->locales(['en', 'ar']));
return fxe_send($app, 'POST', '/admin/_alfakit/locale', ['locale' => 'xx'], FXE_INERTIA);
PHP);
$case('internal.locale', 'unknown locale (JSON): 422', <<<'PHP'
fxe_panel(fn ($p) => $p->locales(['en', 'ar']));
return fxe_send($app, 'POST', '/admin/_alfakit/locale', ['locale' => 'xx']);
PHP);
$case('internal.locale', 'persistLocaleUsing() runs for signed-in users', <<<'PHP'
fxe_panel(fn ($p) => $p->locales(['en', 'ar'])->persistLocaleUsing(fn ($user, string $locale) => $user->forceFill(['locale' => $locale])->save()));
$app->actingAs(fx_user());
$out = fxe_send($app, 'POST', '/admin/_alfakit/locale', ['locale' => 'ar'], FXE_INERTIA);
$out['response']['userLocale'] = Fx\User::query()->value('locale');
return $out;
PHP);

// ================================================================== pages.call

$call = static function (string $name, array $body, string $before = '') use ($tools): void {
    $tools('internal.pages.call', $name, 'POST', '/admin/_alfakit/pages/call', $body, "fxe_post(1);\n".$before);
};
$call('positional arguments, notification, reloadProps', ['method' => 'rename', 'arguments' => [1, 'Renamed']]);
$call('named arguments', ['method' => 'rename', 'arguments' => ['post' => '1', 'title' => 'Named']]);
$call('Expose rules fail: 422 {message, errors}', ['method' => 'create', 'arguments' => ['name' => 'ab', 'priority' => 'mid']]);
$call('enum cast', ['method' => 'create', 'arguments' => ['name' => 'abc', 'priority' => 'high']]);
$call('type cast failure: 422', ['method' => 'rename', 'arguments' => ['post' => 'x', 'title' => 'y']]);
$call('missing required argument: 422', ['method' => 'rename', 'arguments' => ['title' => 'y']]);
$call('rate limit: second call 429 {retryAfter}', ['method' => 'ping'], "\$t = fxe_token(\$app, '/admin/tools'); fxe_send(\$app, 'POST', '/admin/_alfakit/pages/call', ['token' => \$t, 'method' => 'ping']);");
$call('authorize ability denied: 403', ['method' => 'purge']);
$call('redirect result: {redirect}', ['method' => 'leave']);
$call('Halt: {halted: true}', ['method' => 'stop']);
$call('public method without #[Expose]: 404', ['method' => 'secret']);
$call('missing method: 400', ['method' => '']);
$call('arguments not an array: 422', ['method' => 'ping', 'arguments' => 'x']);

// ================================================================== actions.undo

$case('internal.actions.undo', 'undo a delete (DeleteAction::undoable): restored; second undo 409', <<<'PHP'
FxEndpoints\PostResource::$tweakTable = fn ($t) => $t->recordActions([AlfaSix\Alfakit\Actions\DeleteAction::make()->undoable()]);
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1);
$token = fxe_token($app, '/admin/posts');
$run = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'table', 'action' => 'delete', 'record' => '1'], FXE_INERTIA);
$flash = json_decode(json_encode(session('inertia.flash_data.alfakitNotifications') ?? []), true);
$undo = data_get($flash, '0.undo.token') ?? data_get($flash, '0.undo');
app('session.store')->forget('inertia');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions/undo', ['undo' => $undo]);
$out['response']['trashed'] = Fx\Post::withTrashed()->find(1)?->trashed();
return ['steps' => [
    'delete' => $run,
    'undo (JSON)' => $out,
    'undo again (already redeemed)' => fxe_send($app, 'POST', '/admin/_alfakit/actions/undo', ['undo' => $undo]),
]];
PHP);
$case('internal.actions.undo', 'custom undo (Action::undoable(closure)): runs the closure; Inertia → 302 back', <<<'PHP'
FxEndpoints\ToolsPage::$actions = fn () => [AlfaSix\Alfakit\Actions\Action::make('soft')->undoable(fn () => AlfaSix\Alfakit\Notifications\Notification::make()->title('Custom undo ran')->send())->action(fn () => null)];
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
$run = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'soft'], FXE_INERTIA);
$flash = json_decode(json_encode(session('inertia.flash_data.alfakitNotifications') ?? []), true);
$undo = data_get($flash, '0.undo.token');
app('session.store')->forget('inertia');
return ['steps' => [
    'run' => $run,
    'undo (Inertia)' => fxe_send($app, 'POST', '/admin/_alfakit/actions/undo', ['undo' => $undo], FXE_INERTIA),
]];
PHP);
$case('internal.actions.undo', 'undo token of another user: 403', <<<'PHP'
FxEndpoints\ToolsPage::$actions = fn () => [AlfaSix\Alfakit\Actions\Action::make('soft')->undoable(fn () => null)->action(fn () => null)];
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'soft'], FXE_INERTIA);
$undo = data_get(json_decode(json_encode(session('inertia.flash_data.alfakitNotifications') ?? []), true), '0.undo.token');
app('session.store')->forget('inertia');
$app->actingAs(fx_user(['email' => 'other@example.com']));
return fxe_send($app, 'POST', '/admin/_alfakit/actions/undo', ['undo' => $undo]);
PHP);
$case('internal.actions.undo', 'missing undo token: 400', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/actions/undo', []);");
$case('internal.actions.undo', 'garbage undo token', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/actions/undo', ['undo' => 'garbage']);");

// ================================================================== actions.download

$case('internal.actions.download', 'signed one-time link of an action download', <<<'PHP'
FxEndpoints\ToolsPage::$actions = fn () => [AlfaSix\Alfakit\Actions\Action::make('export')->action(fn () => response()->streamDownload(fn () => print("a,b\n1,2\n"), 'posts.csv', ['Content-Type' => 'text/csv']))];
fxe_panel();
$app->actingAs(fx_user());
$token = fxe_token($app, '/admin/tools');
$run = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'export'], FXE_INERTIA);
$download = session('inertia.flash_data.alfakitAction.download');
$url = is_array($download) ? ($download['url'] ?? null) : $download;
$path = str_replace('http://localhost', '', (string) $url);
return ['steps' => [
    'run' => $run,
    'download' => fxe_send($app, 'GET', $path, [], ['Accept' => '*/*']),
    'second download (file deleted after send): 404' => fxe_send($app, 'GET', $path, [], ['Accept' => '*/*']),
    'bad signature: 403' => fxe_send($app, 'GET', preg_replace('/signature=[^&]+/', 'signature=bad', $path), [], ['Accept' => '*/*']),
]];
PHP);

// ================================================================== dashboard.layout

$dash = static function (string $name, array $body, bool $customizable = true) use ($case): void {
    $bodyPhp = var_export($body, true);
    $opt = $customizable ? '->customizableDashboards()' : '';
    $case('internal.dashboard.layout', $name, <<<PHP
fxe_panel(fn (\$p) => \$p{$opt});
\$app->actingAs(fx_user());
\$token = fxe_token(\$app, '/admin');
return fxe_send(\$app, 'POST', '/admin/_alfakit/dashboard/layout', ['token' => \$token, ...{$bodyPhp}]);
PHP);
};
$dash('save layout (ids from the page props)', ['layout' => [['id' => 'fx-endpoints-stats-b', 'span' => 'full'], ['id' => 'fx-endpoints-stats-a', 'span' => 1, 'hidden' => true]]]);
$dash('span must be an int or "full": 422', ['layout' => [['id' => 'fx-endpoints-stats-a', 'span' => 'half']]]);
$dash('reset layout', ['reset' => true]);
$dash('unknown widget: 422 layout.0', ['layout' => [['id' => 'Nope']]]);
$dash('layout not a list: 422', ['layout' => 'x']);
$dash('dashboard not customizable: 403', ['layout' => []], false);

// ================================================================== conflicts

$conflict = static function (string $name, string $panel, string $change) use ($case): void {
    $case('internal.conflicts', $name, <<<PHP
fxe_panel({$panel});
\$app->actingAs(fx_user());
fxe_post(1);
\$token = fxe_token(\$app, '/admin/posts/1/edit');
{$change}
return fxe_send(\$app, 'POST', '/admin/_alfakit/conflicts', ['token' => \$token, 'original' => ['title' => 'Post 1', 'body' => null], 'state' => ['title' => 'My edit', 'body' => null]]);
PHP);
};
$conflict('detectConflicts(): changed elsewhere', 'fn ($p) => $p->detectConflicts()', "Fx\\Post::query()->whereKey(1)->update(['title' => 'Changed elsewhere']);");
$conflict('detectConflicts(): no conflict', 'fn ($p) => $p->detectConflicts()', '');
$conflict('panel default (isDetectingConflicts() is on unless turned off)', 'null', '');
$conflict('detectConflicts(false): 404', 'fn ($p) => $p->detectConflicts(false)', '');

// ================================================================== uploads

$png = 'Illuminate\Http\UploadedFile::fake()->createWithContent(\'pixel.png\', base64_decode(\'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=\'))';
$disk = "Illuminate\\Support\\Facades\\Storage::disk(config('alfakit.uploads.temporary_disk', config('filesystems.default')))";
$case('internal.uploads.store', 'store a temporary file (default policy)', <<<PHP
fxe_panel();
\$app->actingAs(fx_user());
\$out = fxe_send(\$app, 'POST', '/admin/_alfakit/uploads', [], FXE_JSON, ['file' => {$png}]);
\$out['response']['stored'] = {$disk}->allFiles();
\$out['response']['metadata'] = collect({$disk}->allFiles())->filter(fn (\$f) => str_ends_with(\$f, '.json'))->map(fn (\$f) => json_decode({$disk}->get(\$f), true))->values()->all();
return \$out;
PHP);
$case('internal.uploads.store', 'policy token restricts types: 422', <<<PHP
fxe_panel();
\$app->actingAs(fx_user());
fxe_current();
return fxe_send(\$app, 'POST', '/admin/_alfakit/uploads', ['policy' => AlfaSix\\Alfakit\\Support\\UploadPolicy::token(10, ['application/pdf'])], FXE_JSON, ['file' => {$png}]);
PHP);
$case('internal.uploads.store', 'policy token max size: 422', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_current();
return fxe_send($app, 'POST', '/admin/_alfakit/uploads', ['policy' => AlfaSix\Alfakit\Support\UploadPolicy::token(1, null)], FXE_JSON, ['file' => Illuminate\Http\UploadedFile::fake()->create('big.txt', 5, 'text/plain')]);
PHP);
$case('internal.uploads.store', 'missing file: 422', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/uploads', []);");
$case('internal.uploads.store', 'guest (JSON): 401', "fxe_panel();\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/uploads', [], FXE_JSON, ['file' => {$png}]);");
$case('internal.uploads.store', 'guest (HTML): redirect to login', "fxe_panel();\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/uploads', [], ['Accept' => 'text/html'], ['file' => {$png}]);");
$case('internal.uploads.destroy', 'delete a temporary upload', <<<PHP
fxe_panel();
\$app->actingAs(fx_user());
\$stored = fxe_send(\$app, 'POST', '/admin/_alfakit/uploads', [], FXE_JSON, ['file' => {$png}]);
\$out = fxe_send(\$app, 'DELETE', '/admin/_alfakit/uploads', ['key' => \$stored['response']['body']->key]);
\$out['response']['remaining'] = {$disk}->allFiles();
return \$out;
PHP);
$case('internal.uploads.destroy', 'malformed key: 400', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'DELETE', '/admin/_alfakit/uploads', ['key' => '../etc/passwd']);");

$case('internal.uploads.chunks.start', 'chunked upload lifecycle (start, show, chunks, complete, destroy)', <<<'PHP'
config()->set('alfakit.uploads.chunk_size', 262144); // the floor (max(256 KiB, config))
fxe_panel();
$app->actingAs(fx_user());
fxe_current();
$content = str_repeat('a', 262144).str_repeat('b', 262144).'tail';
$steps = [];
$steps['start'] = $start = fxe_send($app, 'POST', '/admin/_alfakit/uploads/chunks', ['name' => 'hello.txt', 'size' => strlen($content), 'type' => 'text/plain']);
$steps['start']['response']['state'] = collect(Illuminate\Support\Facades\Storage::disk(config('alfakit.uploads.temporary_disk', config('filesystems.default')))->allFiles())->all();
$body = (array) $start['response']['body'];
$id = $body['upload'] ?? $body['id'] ?? 'missing';
$steps['show'] = fxe_send($app, 'GET', "/admin/_alfakit/uploads/chunks/{$id}");
$steps['resume (same name and size)'] = fxe_send($app, 'POST', '/admin/_alfakit/uploads/chunks', ['name' => 'hello.txt', 'size' => strlen($content), 'upload' => $id]);
$steps['complete too early: 422'] = fxe_send($app, 'POST', "/admin/_alfakit/uploads/chunks/{$id}/complete");
$steps['chunk of the wrong size: 422'] = fxe_send($app, 'POST', "/admin/_alfakit/uploads/chunks/{$id}", ['index' => 0], FXE_JSON, ['chunk' => Illuminate\Http\UploadedFile::fake()->createWithContent('blob', 'xx')]);
$steps['chunk index out of range: 422'] = fxe_send($app, 'POST', "/admin/_alfakit/uploads/chunks/{$id}", ['index' => 9], FXE_JSON, ['chunk' => Illuminate\Http\UploadedFile::fake()->createWithContent('blob', 'tail')]);
foreach (str_split($content, 262144) as $i => $part) {
    $steps["chunk {$i}"] = fxe_send($app, 'POST', "/admin/_alfakit/uploads/chunks/{$id}", ['index' => $i], FXE_JSON, ['chunk' => Illuminate\Http\UploadedFile::fake()->createWithContent('blob', $part)]);
}
$steps['complete'] = fxe_send($app, 'POST', "/admin/_alfakit/uploads/chunks/{$id}/complete");
$steps['show after complete: 404'] = fxe_send($app, 'GET', "/admin/_alfakit/uploads/chunks/{$id}");
$steps['start too large: 422'] = fxe_send($app, 'POST', '/admin/_alfakit/uploads/chunks', ['name' => 'big.bin', 'size' => 999999999999]);
$steps['start with a type the policy refuses: 422'] = fxe_send($app, 'POST', '/admin/_alfakit/uploads/chunks', ['name' => 'a.exe', 'size' => 3, 'type' => 'application/x-msdownload', 'policy' => AlfaSix\Alfakit\Support\UploadPolicy::token(10, ['image/*'])]);
$again = (array) fxe_send($app, 'POST', '/admin/_alfakit/uploads/chunks', ['name' => 'x.txt', 'size' => 3])['response']['body'];
$steps['destroy'] = fxe_send($app, 'DELETE', '/admin/_alfakit/uploads/chunks/'.($again['upload'] ?? $again['id'] ?? 'missing'));
$steps['destroy unknown (still ok)'] = fxe_send($app, 'DELETE', '/admin/_alfakit/uploads/chunks/nope');
return ['steps' => $steps];
PHP);

// ================================================================== global search, command palette, shortcuts

$case('internal.global-search', 'groups of matching records', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
fxe_post(1, ['title' => 'Laravel tips']); fxe_post(2, ['title' => 'Rust tips']); fxe_post(3, ['title' => 'Other']);
return fxe_send($app, 'GET', '/admin/_alfakit/global-search', ['search' => 'tips']);
PHP);
$case('internal.global-search', 'blank search: {groups: []}', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/global-search', ['search' => '  ']);");
$case('internal.global-search', 'guest: 401', "fxe_panel();\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/global-search', ['search' => 'x']);");
$case('internal.command-palette', 'create links and recent records', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/command-palette');");
$case('internal.command-palette', 'commandPalette(false): empty lists', "fxe_panel(fn (\$p) => \$p->commandPalette(false));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/command-palette');");
$case('internal.shortcuts.update', 'save customised shortcuts (null resets)', "fxe_panel(fn (\$p) => \$p->keyboardShortcuts(customizable: true));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/shortcuts', ['shortcuts' => ['global-search' => ['mod+j'], 'command-palette' => null]]);");
$case('internal.shortcuts.update', 'invalid binding: 422', "fxe_panel(fn (\$p) => \$p->keyboardShortcuts(customizable: true));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/shortcuts', ['shortcuts' => ['global-search' => [str_repeat('x', 200)]]]);");
$case('internal.shortcuts.update', 'shortcuts not an object: 422', "fxe_panel(fn (\$p) => \$p->keyboardShortcuts(customizable: true));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/shortcuts', ['shortcuts' => 'x']);");
$case('internal.shortcuts.update', 'default panel (shortcuts customizable by default)', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/shortcuts', ['shortcuts' => []]);");
$case('internal.shortcuts.update', 'keyboardShortcuts(customizable: false): 403', "fxe_panel(fn (\$p) => \$p->keyboardShortcuts(customizable: false));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/shortcuts', ['shortcuts' => []]);");

// ================================================================== starter kit, standalone

$case('internal.starter-kit', 'starterKit(): panel data for host pages', "fxe_panel(fn (\$p) => \$p->starterKit());\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/starter-kit');");
$case('internal.starter-kit', 'not a starter kit panel: 404', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/starter-kit');");
$case('internal.standalone.components', 'token of a panel page (not a standalone component): 400', "fxe_panel(fn (\$p) => \$p->starterKit());\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/standalone/components', ['token' => fxe_mint(FxEndpoints\\ToolsPage::class), 'targets' => 'a,b']);");

// ================================================================== notifications

$seed = <<<'PHP'
fxe_panel();
$user = fx_user();
$app->actingAs($user);
AlfaSix\Alfakit\Notifications\Notification::make()->title('First')->body('Hello')->success()->sendToDatabase($user);
Illuminate\Support\Carbon::setTestNow(now()->addMinute());
AlfaSix\Alfakit\Notifications\Notification::make()->title('Second')->icon('bell')->actions([AlfaSix\Alfakit\Notifications\Actions\Action::make('view')->url('/admin/posts')->markAsRead()])->sendToDatabase($user);
PHP;
$case('internal.notifications.index', 'list (latest first), unreadCount, hasMore, page', $seed."\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/notifications');");
$case('internal.notifications.index', 'page 2', $seed."\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/notifications', ['page' => 2]);");
$case('internal.notifications.index', 'guest: 401', "fxe_panel();\nreturn fxe_send(\$app, 'GET', '/admin/_alfakit/notifications');");
$case('internal.notifications.read', 'mark one read / unread; unknown 404', $seed.<<<'PHP'

$id = Illuminate\Notifications\DatabaseNotification::query()->orderBy('created_at')->value('id');
return ['steps' => [
    'read' => fxe_send($app, 'POST', "/admin/_alfakit/notifications/{$id}/read"),
    'unread' => fxe_send($app, 'POST', "/admin/_alfakit/notifications/{$id}/read", ['unread' => true]),
    'unknown: 404' => fxe_send($app, 'POST', '/admin/_alfakit/notifications/nope/read'),
]];
PHP);
$case('internal.notifications.read-all', 'mark all as read', $seed."\n\$out = fxe_send(\$app, 'POST', '/admin/_alfakit/notifications/read-all');\n\$out['response']['unread'] = \$user->unreadNotifications()->count();\nreturn \$out;");
$case('internal.notifications.destroy-all', 'delete all', $seed."\n\$out = fxe_send(\$app, 'DELETE', '/admin/_alfakit/notifications');\n\$out['response']['remaining'] = \$user->notifications()->count();\nreturn \$out;");

// ================================================================== imports / exports

$signed = static fn (string $route, array $params): string => "str_replace('http://localhost', '', URL::signedRoute('alfakit.admin.internal.{$route}', ".var_export($params, true).'))';
$case('internal.imports.example', 'example CSV of an importer (signed)', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
$sign = fn (array $p) => str_replace('http://localhost', '', URL::signedRoute('alfakit.admin.internal.imports.example', $p));
return ['steps' => [
    'download' => fxe_send($app, 'GET', $sign(['importer' => FxEndpoints\PostImporter::class]), [], ['Accept' => '*/*']),
    'unsigned: 403' => fxe_send($app, 'GET', '/admin/_alfakit/imports/example?importer='.urlencode(FxEndpoints\PostImporter::class), [], ['Accept' => '*/*']),
    'not an importer: 404' => fxe_send($app, 'GET', $sign(['importer' => Fx\Post::class]), [], ['Accept' => '*/*']),
]];
PHP);
$case('internal.imports.failed-rows', 'failed rows CSV of the owner\'s import (signed)', <<<'PHP'
fxe_panel();
$user = fx_user();
$app->actingAs($user);
$owner = ['user_type' => $user->getMorphClass(), 'user_id' => (string) $user->getKey()];
$import = AlfaSix\Alfakit\Actions\Imports\Models\Import::query()->create([...$owner, 'file_name' => 'posts.csv', 'importer' => FxEndpoints\PostImporter::class, 'total_rows' => 2, 'processed_rows' => 2, 'successful_rows' => 1]);
$import->failedRows()->create(['data' => ['title' => '', 'rating' => 'x'], 'validation_error' => 'The title field is required.']);
$other = AlfaSix\Alfakit\Actions\Imports\Models\Import::query()->create(['user_type' => $user->getMorphClass(), 'user_id' => '999', 'file_name' => 'x.csv', 'importer' => FxEndpoints\PostImporter::class]);
$sign = fn (array $p) => str_replace('http://localhost', '', URL::signedRoute('alfakit.admin.internal.imports.failed-rows', $p));
return ['steps' => [
    'download' => fxe_send($app, 'GET', $sign(['import' => $import->getKey()]), [], ['Accept' => '*/*']),
    'someone else\'s import: 404' => fxe_send($app, 'GET', $sign(['import' => $other->getKey()]), [], ['Accept' => '*/*']),
]];
PHP);
$case('internal.exports.download', 'completed export of the owner (signed, ?format=)', <<<'PHP'
fxe_panel();
$user = fx_user();
$app->actingAs($user);
$export = AlfaSix\Alfakit\Actions\Exports\Models\Export::query()->create(['user_type' => $user->getMorphClass(), 'user_id' => (string) $user->getKey(), 'file_name' => 'posts-export', 'file_disk' => 'local', 'exporter' => FxEndpoints\PostExporter::class, 'total_rows' => 1, 'processed_rows' => 1, 'successful_rows' => 1, 'completed_at' => now()]);
Illuminate\Support\Facades\Storage::disk('local')->put($export->getFilePath(AlfaSix\Alfakit\Actions\Exports\Enums\ExportFormat::Csv), "ID,Title\n1,Post 1\n");
$sign = fn (array $p) => str_replace('http://localhost', '', URL::signedRoute('alfakit.admin.internal.exports.download', $p));
return ['steps' => [
    'download csv' => fxe_send($app, 'GET', $sign(['export' => $export->getKey(), 'format' => 'csv']), [], ['Accept' => '*/*']),
    'format without a file: 404' => fxe_send($app, 'GET', $sign(['export' => $export->getKey(), 'format' => 'xlsx']), [], ['Accept' => '*/*']),
    'unsigned: 403' => fxe_send($app, 'GET', '/admin/_alfakit/exports/'.$export->getKey().'/download?format=csv', [], ['Accept' => '*/*']),
]];
PHP);

// ================================================================== auth routes

$case('auth.logout', 'logout: 302 to login, session invalidated', <<<'PHP'
fxe_panel();
$app->actingAs(fx_user());
app('session.store')->put('something', 'dropped');
$out = fxe_send($app, 'POST', '/admin/logout', [], FXE_INERTIA);
$out['response']['signedIn'] = alfakit()->getPanel('admin')->auth()->check();
return $out;
PHP);
$case('auth.impersonation.leave', 'not impersonating: 302 to the panel', "fxe_panel();\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/impersonation/leave', [], FXE_INERTIA);");
$case('auth.impersonation.leave', 'impersonating: back to the impersonator, 302 to the back URL', <<<'PHP'
fxe_panel();
$admin = fx_user();
$other = fx_user(['name' => 'Bob', 'email' => 'bob@example.com']);
$app->actingAs($other);
app('session.store')->put(AlfaSix\Alfakit\Auth\Impersonation\Impersonation::sessionKey(alfakit()->getPanel('admin')), ['impersonator' => $admin->getKey(), 'back' => 'http://localhost/admin/posts']);
$out = fxe_send($app, 'POST', '/admin/impersonation/leave', [], FXE_INERTIA);
$out['response']['userId'] = alfakit()->getPanel('admin')->auth()->id();
return $out;
PHP);
$case('auth.email-verification.verify', 'verify (signed): marks verified, notification, 302 to panel', <<<'PHP'
config()->set('auth.providers.users.model', FxEndpoints\VerifiableUser::class);
fxe_panel(fn ($p) => $p->emailVerification());
$user = FxEndpoints\VerifiableUser::query()->create(['name' => 'V', 'email' => 'v@example.com', 'password' => 'password']);
$app->actingAs($user);
$sign = fn (string $hash) => str_replace('http://localhost', '', URL::temporarySignedRoute('alfakit.admin.auth.email-verification.verify', now()->addHour(), ['id' => $user->getKey(), 'hash' => $hash]));
$verify = fxe_send($app, 'GET', $sign(sha1('v@example.com')), [], FXE_INERTIA);
$verify['response']['verified'] = $user->fresh()->hasVerifiedEmail();
return ['steps' => [
    'verify' => $verify,
    'wrong hash: 403' => fxe_send($app, 'GET', $sign('x'), [], FXE_INERTIA),
    'unsigned: 403' => fxe_send($app, 'GET', '/admin/email-verification/verify/'.$user->getKey().'/'.sha1('v@example.com'), [], FXE_INERTIA),
]];
PHP);
$case('auth.email-change-verification.verify', 'verify / block a pending email change (signed links from the emails)', <<<'PHP'
Illuminate\Support\Facades\Notification::fake();
fxe_panel(fn ($p) => $p->emailChangeVerification());
$user = fx_user();
$panel = alfakit()->getPanel('admin');
$app->actingAs($user);
$links = [];
AlfaSix\Alfakit\Auth\EmailChange\EmailChangeVerification::request($panel, $user, 'new@example.com');
Illuminate\Support\Facades\Notification::assertSentOnDemand(AlfaSix\Alfakit\Auth\Notifications\VerifyEmailChange::class, function ($n) use (&$links) { $links['verify'] = $n->url; return true; });
Illuminate\Support\Facades\Notification::assertSentOnDemand(AlfaSix\Alfakit\Auth\Notifications\NoticeOfEmailChangeRequest::class, function ($n) use (&$links) { $links['block'] = $n->blockUrl; return true; });
$path = fn (?string $url) => str_replace('http://localhost', '', (string) $url);
$verify = $links['verify'] ?? null;
$block = $links['block'] ?? null;
$steps = [];
$steps['block: success notification, 302 profile'] = fxe_send($app, 'GET', $path($block), [], FXE_INERTIA);
$steps['verify after block (invalid): danger notification'] = fxe_send($app, 'GET', $path($verify), [], FXE_INERTIA);
app('session.store')->forget('inertia');
AlfaSix\Alfakit\Auth\EmailChange\EmailChangeVerification::request($panel, $user, 'new@example.com');
Illuminate\Support\Facades\Notification::assertSentOnDemand(AlfaSix\Alfakit\Auth\Notifications\VerifyEmailChange::class, function ($n) use (&$verify) { $verify = $n->url; return true; });
$steps['verify: success notification, email changed'] = fxe_send($app, 'GET', $path($verify), [], FXE_INERTIA);
$steps['verify: success notification, email changed']['response']['email'] = $user->fresh()->email;
$steps['unsigned: 403'] = fxe_send($app, 'GET', '/admin/email-change-verification/verify/'.$user->getKey().'/x', [], FXE_INERTIA);
return ['steps' => $steps];
PHP);
$case('auth.multi-factor.recovery-codes', 'download flashed recovery codes; 404 without', <<<'PHP'
fxe_panel(fn ($p) => $p->multiFactorAuthentication([AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication::make()]));
$app->actingAs(fx_user());
$none = fxe_send($app, 'GET', '/admin/profile/recovery-codes', [], ['Accept' => '*/*']);
Illuminate\Support\Carbon::setTestNow(); // flashRecoveryCodes() stamps now(), getFlashedRecoveryCodes() compares with time()
AlfaSix\Alfakit\Auth\MultiFactor\MultiFactorAuthentication::flashRecoveryCodes(alfakit()->getPanel('admin'), ['aaaa-bbbb', 'cccc-dddd']);
return ['steps' => ['no codes: 404' => $none, 'download' => fxe_send($app, 'GET', '/admin/profile/recovery-codes', [], ['Accept' => '*/*'])]];
PHP);

// ================================================================== panel home, custom routes

$case('home', 'no page at the panel root: 302 to the panel URL', "fx_panel('admin', fn (\$p) => \$p->login()->pages([FxEndpoints\\ToolsPage::class]));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'GET', '/admin', [], FXE_INERTIA);");
$case('home', 'guest', "fx_panel('admin', fn (\$p) => \$p->login()->pages([FxEndpoints\\ToolsPage::class]));\nreturn ['steps' => ['Inertia: 302 login' => fxe_send(\$app, 'GET', '/admin', [], FXE_INERTIA), 'JSON: 401' => fxe_send(\$app, 'GET', '/admin', [], FXE_JSON)]];");
$case('hello', 'custom routes: routes() (no auth) and authenticatedRoutes()', <<<'PHP'
fxe_panel(fn ($p) => $p->routes(fn ($router) => $router->get('/hello', fn () => response()->json(['hi' => true]))->name('hello'))->authenticatedRoutes(fn ($router) => $router->get('/private', fn () => 'secret')->name('private')));
return ['steps' => [
    'routes(): guest ok' => fxe_send($app, 'GET', '/admin/hello'),
    'authenticatedRoutes(): guest 401' => fxe_send($app, 'GET', '/admin/private'),
]];
PHP);

// ================================================================== PWA, push, realtime

$pwa = "fxe_panel(fn (\$p) => \$p->pwa(name: 'Acme Admin', shortName: 'Acme', themeColor: '#2563eb'));";
$case('pwa.manifest', 'manifest', $pwa."\nreturn fxe_send(\$app, 'GET', '/admin/manifest.webmanifest', [], ['Accept' => '*/*']);");
$case('pwa.manifest', 'pwa() not enabled: no route (404)', "fxe_panel();\nreturn fxe_send(\$app, 'GET', '/admin/manifest.webmanifest', [], ['Accept' => '*/*']);");
$case('pwa.service-worker', 'service worker script', $pwa."\nreturn fxe_send(\$app, 'GET', '/admin/sw.js', [], ['Accept' => '*/*']);");
$case('pwa.offline', 'offline page (HTML)', $pwa."\nreturn fxe_send(\$app, 'GET', '/admin/offline', [], ['Accept' => 'text/html']);");
$case('pwa.icon', 'generated icons', $pwa."\n\$png = fxe_send(\$app, 'GET', '/admin/pwa/icon-192.png', [], ['Accept' => '*/*']);\n\$png['response']['body'] = '<png '.strlen((string) \$app->get('/admin/pwa/icon-192.png')->getContent()).' bytes>';\nreturn ['steps' => ['monogram.svg' => fxe_send(\$app, 'GET', '/admin/pwa/icon-monogram.svg', [], ['Accept' => '*/*']), 'icon-192.png' => \$png, 'unknown icon: 404' => fxe_send(\$app, 'GET', '/admin/pwa/icon-64.png', [], ['Accept' => '*/*'])]];");
$p256 = rtrim(strtr(base64_encode("\x04".str_repeat("\x01", 64)), '+/', '-_'), '=');
$auth = rtrim(strtr(base64_encode(str_repeat("\x02", 16)), '+/', '-_'), '=');
$case('pwa.push', 'subscribe; not https 422; short key 422; unsubscribe', <<<PHP
config()->set('alfakit.pwa.vapid', ['public_key' => 'BPub', 'private_key' => 'priv', 'subject' => 'mailto:a@example.com']);
fxe_panel(fn (\$p) => \$p->pwa(push: true));
\$app->actingAs(fx_user());
\$keys = ['p256dh' => '{$p256}', 'auth' => '{$auth}'];
\$steps = [];
\$steps['subscribe'] = fxe_send(\$app, 'POST', '/admin/_alfakit/pwa/push', ['endpoint' => 'https://push.example.com/abc', 'keys' => \$keys]);
\$steps['subscribe']['response']['rows'] = Illuminate\\Support\\Facades\\DB::table('alfakit_push_subscriptions')->get(['panel', 'endpoint', 'endpoint_hash', 'public_key', 'auth_token', 'user_agent'])->map(fn (\$r) => (array) \$r)->all();
\$steps['not https: 422'] = fxe_send(\$app, 'POST', '/admin/_alfakit/pwa/push', ['endpoint' => 'http://push.example.com/abc', 'keys' => \$keys]);
\$steps['short p256dh: 422'] = fxe_send(\$app, 'POST', '/admin/_alfakit/pwa/push', ['endpoint' => 'https://push.example.com/abc', 'keys' => ['p256dh' => 'AAAA', 'auth' => '{$auth}']]);
\$steps['unsubscribe'] = fxe_send(\$app, 'DELETE', '/admin/_alfakit/pwa/push', ['endpoint' => 'https://push.example.com/abc']);
\$steps['unsubscribe']['response']['rows'] = Illuminate\\Support\\Facades\\DB::table('alfakit_push_subscriptions')->count();
return ['steps' => \$steps];
PHP);
$case('pwa.push', 'VAPID keys not configured: 404', "fxe_panel(fn (\$p) => \$p->pwa(push: true));\n\$app->actingAs(fx_user());\nreturn fxe_send(\$app, 'POST', '/admin/_alfakit/pwa/push', ['endpoint' => 'https://push.example.com/abc', 'keys' => ['p256dh' => '{$p256}', 'auth' => '{$auth}']]);");
$case('internal.realtime.auth', 'Echo channel auth (null broadcaster)', <<<'PHP'
config()->set('broadcasting.default', 'null');
fxe_panel(fn ($p) => $p->realtime());
$app->actingAs(fx_user());
return fxe_send($app, 'POST', '/admin/_alfakit/broadcasting/auth', ['socket_id' => '1.1', 'channel_name' => 'private-App.Models.User.1']);
PHP);

// ================================================================== tenancy: token tenant vs URL tenant

$tenancy = <<<'PHP'
config()->set('auth.providers.users.model', FxEndpoints\TenantUser::class);
Illuminate\Support\Facades\Schema::table('fx_posts', fn ($t) => $t->foreignId('team_id')->nullable());
fx_panel('app', fn ($p) => $p->login()->tenant(Fx\Team::class, slugAttribute: 'slug')->pages([FxEndpoints\ToolsPage::class])->resources([FxEndpoints\TeamPostResource::class]));
$user = FxEndpoints\TenantUser::query()->create(['name' => 'T', 'email' => 't@example.com', 'password' => 'password']);
$a = Fx\Team::query()->create(['name' => 'Alpha', 'slug' => 'alpha']);
$b = Fx\Team::query()->create(['name' => 'Beta', 'slug' => 'beta']);
$c = Fx\Team::query()->create(['name' => 'Gamma', 'slug' => 'gamma']);
$user->teams()->attach([$a->getKey(), $b->getKey()]);
$app->actingAs($user);
FxEndpoints\ToolsPage::$actions = fn () => [AlfaSix\Alfakit\Actions\Action::make('who')->action(fn () => AlfaSix\Alfakit\Notifications\Notification::make()->title('tenant '.alfakit()->getTenant()?->slug)->send())];
$token = fxe_token($app, '/app/alpha/tools');
PHP;
$case('internal.tenant.actions.execute', 'tenant endpoints: token tenant must match the URL tenant', $tenancy.<<<'PHP'

return ['steps' => [
    'same tenant: ok' => fxe_send($app, 'POST', '/app/alpha/_alfakit/actions', ['token' => $token, 'action' => 'who'], FXE_JSON),
    'tenant-less endpoint (tenant from the token): ok' => fxe_send($app, 'POST', '/app/_alfakit/actions', ['token' => $token, 'action' => 'who'], FXE_JSON),
    'other tenant of the user in the URL: 404' => fxe_send($app, 'POST', '/app/beta/_alfakit/actions', ['token' => $token, 'action' => 'who'], FXE_JSON),
    'tenant the user does not belong to (token minted for gamma): 404' => fxe_send($app, 'POST', '/app/_alfakit/actions', ['token' => fxe_mint(FxEndpoints\ToolsPage::class, ['panel' => 'app', 'parameters' => ['tenant' => 'gamma']]), 'action' => 'who'], FXE_JSON),
]];
PHP);
$case('internal.tenant.global-search', 'tenancy: global search exists only under /{tenant}', $tenancy.<<<'PHP'

FxEndpoints\TeamPost::query()->create(['title' => 'Tenant post', 'team_id' => $a->getKey()]);
FxEndpoints\TeamPost::query()->create(['title' => 'Tenant post of beta', 'team_id' => $b->getKey()]);
return ['steps' => [
    'under tenant' => fxe_send($app, 'GET', '/app/alpha/_alfakit/global-search', ['search' => 'Tenant']),
    'tenant-less: 404' => fxe_send($app, 'GET', '/app/_alfakit/global-search', ['search' => 'Tenant']),
]];
PHP);

// ================================================================== MFA challenge, email verification prompt, profile MFA

/*
 * The MFA challenge page (`/admin/multi-factor-challenge/{method?}`) submits its `verify` and
 * `resend` form actions to `_alfakit/actions` with a guest token. The pending challenge is the
 * session key `alfakit.mfa.{panel}` = {user, remember, expires}. startChallenge() stamps
 * `expires` with now() but getChallengedUser() compares it with time()
 * (src/Auth/MultiFactor/MultiFactorAuthentication.php:72-87): under the frozen clock the
 * challenge stamped at login is already "expired", so the cases prepare it by hand with
 * expires = 4102444800 (2100-01-01). TOTP codes are computed from time() (Totp::timestep()),
 * so the code sent is replaced by "<Totp::code(secret)>" in the request after the run.
 */
$mfa = <<<'PHP'
config()->set('auth.providers.users.model', FxEndpoints\MfaUser::class);
fxe_panel(fn ($p) => $p->multiFactorAuthentication([AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication::make()->recoverable(), AlfaSix\Alfakit\Auth\MultiFactor\Email\EmailAuthentication::make()]));
$user = FxEndpoints\MfaUser::query()->create(['name' => 'Mia', 'email' => 'mia@example.com', 'password' => 'password', 'email_verified_at' => now()]);
$secret = 'JBSWY3DPEHPK3PXP';
$user->saveAppAuthenticationSecret($secret);
$user->saveAppAuthenticationRecoveryCodes([AlfaSix\Alfakit\Auth\MultiFactor\MultiFactorAuthentication::hashRecoveryCode('abcd-efgh'), AlfaSix\Alfakit\Auth\MultiFactor\MultiFactorAuthentication::hashRecoveryCode('ijkl-mnop')]);
app('session.store')->put('alfakit.mfa.admin', ['user' => $user->getKey(), 'remember' => false, 'expires' => 4102444800]);
PHP;
$case('internal.actions.execute', 'login with MFA set up: password accepted, 302 to the challenge, session alfakit.mfa.{panel}', <<<PHP
config()->set('auth.providers.users.model', FxEndpoints\\MfaUser::class);
fxe_panel(fn (\$p) => \$p->multiFactorAuthentication([AlfaSix\\Alfakit\\Auth\\MultiFactor\\App\\AppAuthentication::make()->recoverable()]));
\$user = FxEndpoints\\MfaUser::query()->create(['name' => 'Mia', 'email' => 'mia@example.com', 'password' => 'password', 'email_verified_at' => now()]);
\$user->saveAppAuthenticationSecret('JBSWY3DPEHPK3PXP');
\$token = fxe_token(\$app, '/admin/login');
return fxe_send(\$app, 'POST', '/admin/_alfakit/actions', ['token' => \$token, 'action' => 'authenticate', 'data' => ['email' => 'mia@example.com', 'password' => 'password', 'remember' => true]], FXE_INERTIA);
PHP);
$case('internal.actions.execute', 'MFA challenge (app): right code → signed in, challenge cleared, 302 intended', $mfa.<<<'PHP'

$token = fxe_token($app, '/admin/multi-factor-challenge');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => AlfaSix\Alfakit\Auth\MultiFactor\App\Totp::code($secret)]], FXE_INERTIA);
$out['request']['body']['data']['code'] = '<Totp::code(JBSWY3DPEHPK3PXP) at time()>';
$out['response']['signedIn'] = alfakit()->getPanel('admin')->auth()->id();
return $out;
PHP);
$case('internal.actions.execute', 'MFA challenge (app): wrong code → errors.code', $mfa.<<<'PHP'

$token = fxe_token($app, '/admin/multi-factor-challenge');
return ['steps' => [
    'Inertia' => fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '000000']], FXE_INERTIA),
    'JSON' => fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '000000']], FXE_JSON),
]];
PHP);
$case('internal.actions.execute', 'MFA challenge: sixth wrong code is throttled (5 per 300 s)', $mfa.<<<'PHP'

$token = fxe_token($app, '/admin/multi-factor-challenge');
for ($i = 0; $i < 5; $i++) {
    fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '000000']], FXE_JSON);
}
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '000000']], FXE_JSON);
PHP);
$case('internal.actions.execute', 'MFA challenge (recovery code, /multi-factor-challenge/recovery): code used up', $mfa.<<<'PHP'

$token = fxe_token($app, '/admin/multi-factor-challenge/recovery');
$out = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => 'ABCD-EFGH']], FXE_INERTIA);
$out['response']['remainingRecoveryCodes'] = count($user->fresh()->getAppAuthenticationRecoveryCodes() ?? []);
return $out;
PHP);
$case('internal.actions.execute', 'MFA challenge: no pending challenge → errors.code expired', <<<'PHP'
config()->set('auth.providers.users.model', FxEndpoints\MfaUser::class);
fxe_panel(fn ($p) => $p->multiFactorAuthentication([AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication::make()]));
$token = fxe_mint(AlfaSix\Alfakit\Auth\Pages\MultiFactorChallenge::class, ['user' => null]);
return fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '123456']], FXE_JSON);
PHP);
$case('internal.actions.execute', 'MFA challenge (email, /multi-factor-challenge/email): code, wrong code, resend throttled and sent', $mfa.<<<'PHP'

Illuminate\Support\Facades\Notification::fake();
$user->forceFill(['app_authentication_secret' => null, 'app_authentication_recovery_codes' => null, 'has_email_authentication' => true])->save();
$token = fxe_token($app, '/admin/multi-factor-challenge/email'); // the page GET emails a code (beforeChallenge)
$known = fn () => app('session.store')->put('alfakit.mfa.admin-email-code', ['user' => $user->getKey(), 'hash' => AlfaSix\Alfakit\Auth\MultiFactor\MultiFactorAuthentication::hashRecoveryCode('123456'), 'expires' => 4102444800]);
$mask = function (array $step): array {
    if (isset($step['response']['session']['alfakit']['mfa']['admin-email-code']['hash'])) {
        $step['response']['session']['alfakit']['mfa']['admin-email-code']['hash'] = '<hmac-sha256(app.key, random 6-digit code)>';
        $step['response']['session']['alfakit']['mfa']['admin-email-code']['expires'] = '<now()+10 min>';
    }
    return $step;
};
$known();
$steps = [];
$steps['resend within 60 s of the page GET: warning notification'] = $mask(fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'resend'], FXE_INERTIA));
app('session.store')->forget('inertia');
Illuminate\Support\Facades\RateLimiter::clear('alfakit-mfa-email|'.$user->getKey());
$steps['resend: success notification, new code in session'] = $mask(fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'resend'], FXE_INERTIA));
$steps['resend: success notification, new code in session']['response']['mailed'] = Illuminate\Support\Facades\Notification::sent($user, AlfaSix\Alfakit\Auth\MultiFactor\Email\Notifications\VerifyEmailAuthentication::class)->count();
app('session.store')->forget('inertia');
$known();
$steps['wrong code'] = $mask(fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '654321']], FXE_JSON));
$steps['right code (123456, prepared in session)'] = $mask(fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'verify', 'data' => ['code' => '123456']], FXE_INERTIA));
return ['steps' => $steps];
PHP);

$case('internal.actions.execute', 'email verification prompt: resend (notification; 2 per minute)', <<<'PHP'
Illuminate\Support\Facades\Notification::fake();
config()->set('auth.providers.users.model', FxEndpoints\VerifiableUser::class);
fxe_panel(fn ($p) => $p->emailVerification());
$user = FxEndpoints\VerifiableUser::query()->create(['name' => 'V', 'email' => 'v@example.com', 'password' => 'password']);
$app->actingAs($user);
$token = fxe_token($app, '/admin/email-verification/prompt');
$steps = [];
foreach ([1, 2, 3] as $i) {
    $steps["resend {$i}"] = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'action' => 'resend'], FXE_INERTIA);
    app('session.store')->forget('inertia');
}
$steps['resend 3']['response']['mailsSent'] = Illuminate\Support\Facades\Notification::sent($user, Illuminate\Auth\Notifications\VerifyEmail::class)->count();
return ['steps' => $steps];
PHP);

/*
 * Profile page MFA management: the Section header actions of the profile infolist are field
 * actions (`component: field:infolist::section-0` app, `section-1` email). They answer JSON.
 * The app set-up secret is pending in session `alfakit.mfa.{panel}-app-setup`; it is prepared
 * by hand so the QR code and the code are deterministic.
 */
$profileMfa = <<<'PHP'
Illuminate\Support\Facades\Notification::fake();
config()->set('auth.providers.users.model', FxEndpoints\MfaUser::class);
fxe_panel(fn ($p) => $p->multiFactorAuthentication([AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication::make()->recoverable()->recoveryCodeCount(2), AlfaSix\Alfakit\Auth\MultiFactor\Email\EmailAuthentication::make()]));
$user = FxEndpoints\MfaUser::query()->create(['name' => 'Mia', 'email' => 'mia@example.com', 'password' => 'password', 'email_verified_at' => now()]);
$app->actingAs($user);
$secret = 'JBSWY3DPEHPK3PXP';
app('session.store')->put('alfakit.mfa.admin-app-setup', $secret);
$token = fxe_token($app, '/admin/profile');
PHP;
$case('internal.actions.execute', 'profile: set up app authentication (modal, wrong code, right code → recovery codes flashed)', $profileMfa.<<<'PHP'

$field = ['token' => $token, 'component' => 'field:infolist::section-0', 'action' => 'setUpAppAuthentication', 'state' => []];
$steps = [];
$steps['modal (QR code of the pending secret)'] = fxe_send($app, 'POST', '/admin/_alfakit/actions/modal', $field);
$steps['wrong code: 422'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'data' => ['code' => '000000']]);
$right = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'data' => ['code' => AlfaSix\Alfakit\Auth\MultiFactor\App\Totp::code($secret)]]);
$right['request']['body']['data']['code'] = '<Totp::code(JBSWY3DPEHPK3PXP) at time()>';
if (isset($right['response']['session']['alfakit']['mfa-recovery-codes']['admin'])) {
    $right['response']['session']['alfakit']['mfa-recovery-codes']['admin'] = ['codes' => '<2 random recovery codes>', 'expires' => '<now()+10 min>'];
}
$right['response']['secretSaved'] = $user->fresh()->getAppAuthenticationSecret() === $secret;
$steps['right code'] = $right;
return ['steps' => $steps];
PHP);
$case('internal.actions.execute', 'profile: remove app authentication / regenerate recovery codes (current password)', $profileMfa.<<<'PHP'

$user->saveAppAuthenticationSecret($secret);
$user->saveAppAuthenticationRecoveryCodes([AlfaSix\Alfakit\Auth\MultiFactor\MultiFactorAuthentication::hashRecoveryCode('abcd-efgh')]);
$token = fxe_token($app, '/admin/profile');
$field = ['token' => $token, 'component' => 'field:infolist::section-0', 'state' => []];
$steps = [];
$steps['regenerate, wrong password: 422'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'action' => 'regenerateAppAuthenticationRecoveryCodes', 'data' => ['current_password' => 'nope']]);
$steps['regenerate'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'action' => 'regenerateAppAuthenticationRecoveryCodes', 'data' => ['current_password' => 'password']]);
if (isset($steps['regenerate']['response']['session']['alfakit']['mfa-recovery-codes']['admin'])) {
    $steps['regenerate']['response']['session']['alfakit']['mfa-recovery-codes']['admin'] = ['codes' => '<2 random recovery codes>', 'expires' => '<now()+10 min>'];
}
$steps['remove'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'action' => 'removeAppAuthentication', 'data' => ['current_password' => 'password']]);
$steps['remove']['response']['secret'] = $user->fresh()->getAppAuthenticationSecret();
foreach ($steps as $k => $s) {
    if (isset($s['response']['session']['alfakit']['mfa-recovery-codes']['admin'])) {
        $steps[$k]['response']['session']['alfakit']['mfa-recovery-codes']['admin'] = ['codes' => '<2 random recovery codes>', 'expires' => '<now()+10 min>'];
    }
}
return ['steps' => $steps];
PHP);
$case('internal.actions.execute', 'profile: set up and remove email authentication', $profileMfa.<<<'PHP'

$field = ['token' => $token, 'component' => 'field:infolist::section-1', 'state' => []];
$steps = [];
$steps['modal (opening it emails a code)'] = fxe_send($app, 'POST', '/admin/_alfakit/actions/modal', [...$field, 'action' => 'setUpEmailAuthentication']);
app('session.store')->put('alfakit.mfa.admin-email-code', ['user' => $user->getKey(), 'hash' => AlfaSix\Alfakit\Auth\MultiFactor\MultiFactorAuthentication::hashRecoveryCode('123456'), 'expires' => 4102444800]);
$steps['wrong code: 422'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'action' => 'setUpEmailAuthentication', 'data' => ['code' => '000000']]);
$steps['right code (123456, prepared in session)'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', [...$field, 'action' => 'setUpEmailAuthentication', 'data' => ['code' => '123456']]);
$steps['right code (123456, prepared in session)']['response']['enabled'] = $user->fresh()->hasEmailAuthentication();
$token = fxe_token($app, '/admin/profile');
$steps['remove'] = fxe_send($app, 'POST', '/admin/_alfakit/actions', ['token' => $token, 'component' => 'field:infolist::section-1', 'state' => [], 'action' => 'removeEmailAuthentication', 'data' => ['current_password' => 'password']]);
$steps['remove']['response']['enabled'] = $user->fresh()->hasEmailAuthentication();
foreach ($steps as $k => $s) {
    if (isset($s['response']['session']['alfakit']['mfa']['admin-email-code']['hash']) && $s['response']['session']['alfakit']['mfa']['admin-email-code']['expires'] !== 4102444800) {
        $steps[$k]['response']['session']['alfakit']['mfa']['admin-email-code']['hash'] = '<hmac-sha256(app.key, random 6-digit code)>';
        $steps[$k]['response']['session']['alfakit']['mfa']['admin-email-code']['expires'] = '<now()+10 min>';
    }
}
return ['steps' => $steps];
PHP);
