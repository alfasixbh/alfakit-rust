<?php

/**
 * Golden fixtures for src/Actions and src/Notifications.
 *
 *   ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/actions/generate.php
 *
 * Every action case runs in a fresh app: panel `fx` (ActionsPage + PostResource with two
 * relation managers + UserResource, see setup.inc.php), user #1 signed in, posts #1
 * "Hello" (comment #1, tag #1 attached) and #2 "World" seeded. The action is placed in a
 * slot of a real page, the page is fetched like the renderer does (Inertia GET), and:
 *   schema = the action's JSON as it appears in the page props (Action::toSchema()),
 *   modal  = GET /fx/_alfakit/actions/modal (Action::toModalSchema()) when it has a modal,
 *   run    = POST /fx/_alfakit/actions (execute) when the case runs it, plus `after`.
 */

declare(strict_types=1);

require __DIR__.'/../_php/server-lib.php';
require __DIR__.'/setup.inc.php';

use FxActions\Slot;

const FXA_SETUP_FILE = __DIR__.'/setup.inc.php';

/**
 * Place, render, open and optionally run an action.
 *
 * $slot: page | list | edit | view | record | bulk | toolbar | comments-header |
 * comments-record | comments-bulk | tags-header | tags-record | tags-bulk | users-record.
 * $o: modal (bool, default: when the schema says hasModal), run (array{data?, arguments?,
 * password?, records?}), guest (bool), panel (Closure(Panel): Panel), seed (Closure),
 * after (Closure returning extra output), record (key, default 1 for record slots),
 * modalQuery (extra query for the modal request), mountedData.
 *
 * @return array<string, mixed>
 */
function fxa(FixtureApp $app, string $slot, string $name, array $o = []): array
{
    $configure = $o['panel'] ?? null;
    // A second fxa() call in the same case reuses the panel, user and records.
    $fresh = Fx\User::query()->doesntExist();
    if ($fresh) {
    fx_panel('fx', static function (AlfaSix\Alfakit\Panel $p) use ($configure) {
        $p = $p->login()->pages([FxActions\ActionsPage::class])->resources([FxActions\PostResource::class, FxActions\UserResource::class]);

        return $configure ? $configure($p) : $p;
    });
    $user = fx_user();
    if (! ($o['guest'] ?? false)) {
        $app->actingAs(isset($o['actingAs']) ? ($o['actingAs'])() : $user);
    }
    $hello = Fx\Post::query()->create(['title' => 'Hello', 'slug' => 'hello', 'author_id' => 1]);
    Fx\Post::query()->create(['title' => 'World', 'slug' => 'world', 'author_id' => 1]);
    $hello->comments()->create(['body' => 'First comment']);
    $tag = Fx\Tag::query()->create(['name' => 'news']);
    Fx\Tag::query()->create(['name' => 'tips']);
    $hello->tags()->attach($tag->id, ['note' => 'pinned']);
    if (isset($o['seed'])) {
        ($o['seed'])();
    }
    } elseif (! ($o['guest'] ?? false)) {
        $app->actingAs(Fx\User::query()->findOrFail(1));
    }

    [$url, $component] = match (true) {
        $slot === 'page' => ['/fx/actions', null],
        $slot === 'list', $slot === 'toolbar', $slot === 'record', $slot === 'bulk' => ['/fx/posts', in_array($slot, ['list'], true) ? null : 'table'],
        $slot === 'edit' => ['/fx/posts/1/edit', null],
        $slot === 'view' => ['/fx/posts/1', null],
        str_starts_with($slot, 'comments-') => ['/fx/posts/1/edit', 'relationManager:FxActions\\CommentsRelationManager'],
        str_starts_with($slot, 'tags-') => ['/fx/posts/1/edit', 'relationManager:FxActions\\TagsRelationManager'],
        $slot === 'users-record' => ['/fx/users', 'table'],
    };

    $page = json_decode($app->fxRequest('GET', $url)->getContent(), true);
    $props = $page['props'] ?? [];
    $token = $props['page']['token'] ?? null;
    $table = null;
    if (str_starts_with((string) $component, 'relationManager:')) {
        $lazy = json_decode($app->fxRequest('GET', $url, [], ['X-Inertia-Partial-Data' => 'alfakitLazy', 'X-Inertia-Partial-Component' => 'Alfakit/Page'])->getContent(), true);
        $table = $lazy['props']['alfakitLazy'][$component]['table'] ?? null;
    } elseif ($component === 'table') {
        foreach ($props['page']['content'] ?? [] as $block) {
            if (($block['type'] ?? null) === 'Table') {
                $table = $block;
            }
        }
    }
    $kind = preg_replace('/^(comments|tags|users)-/', '', $slot);
    $list = match (true) {
        $table !== null && $kind === 'header', $kind === 'toolbar' => $table['headerActions'] ?? [],
        $table !== null && $kind === 'record' => $table['records'][0]['actions'] ?? [],
        $table !== null && $kind === 'bulk' => $table['bulkActions'] ?? [],
        default => $props['page']['headerActions'] ?? [],
    };

    $out = [];
    $schema = fxa_find($list, $name);
    $out['schema'] = $schema ?? ['<not rendered>' => $list];

    $record = $o['record'] ?? (in_array($kind, ['record'], true) ? ($table['records'][0]['key'] ?? null) : null);
    $bulk = $kind === 'bulk';
    $base = array_filter([
        'token' => $token,
        'action' => $o['action'] ?? $name,
        'component' => $component,
        'record' => $record,
        'bulk' => $bulk ? 1 : null,
    ], static fn ($v) => $v !== null);

    $wantsModal = $o['modal'] ?? (is_array($schema) && ! empty($schema['hasModal']));
    if ($wantsModal) {
        $query = [...$base, ...($bulk ? ['records' => $o['run']['records'] ?? [1]] : []), ...($o['modalQuery'] ?? [])];
        $out['modalRequest'] = ['method' => 'GET', 'url' => '/fx/_alfakit/actions/modal', 'query' => $query, 'headers' => ['Accept' => 'application/json']];
        $res = $app->fxRequest('GET', '/fx/_alfakit/actions/modal?'.http_build_query($query), [], [], inertia: false, json: true);
        $out['modal'] = fxa_capture($res);
    }

    if (array_key_exists('run', $o)) {
        $run = (array) $o['run'];
        $body = [...$base, 'data' => $run['data'] ?? [], 'arguments' => $run['arguments'] ?? []];
        if ($bulk) {
            $body['records'] = $run['records'] ?? [1];
            if (! empty($run['allRecords'])) {
                $body['allRecords'] = 1;
            }
        }
        if (isset($run['password'])) {
            $body[AlfaSix\Alfakit\Actions\Action::PASSWORD_CONFIRMATION_INPUT] = $run['password'];
        }
        if (isset($run['mountedData'])) {
            $body['mountedData'] = $run['mountedData'];
        }
        $times = $run['times'] ?? 1;
        $out['runRequest'] = ['method' => 'POST', 'url' => '/fx/_alfakit/actions', 'headers' => ['X-Inertia' => 'true', 'Referer' => 'http://localhost'.$url], 'body' => $body];
        $runs = [];
        for ($i = 0; $i < $times; $i++) {
            $runs[] = fxa_capture($app->fxRequest('POST', '/fx/_alfakit/actions', $body, ['Referer' => 'http://localhost'.$url]));
        }
        $out['run'] = $times === 1 ? $runs[0] : $runs;
        // What the page the browser lands on carries (flashed notifications, alfakitAction).
        $last = end($runs);
        $location = $last['headers']['Location'] ?? null;
        $nextUrl = is_string($location) && str_starts_with($location, 'http://localhost/') ? substr($location, strlen('http://localhost')) : $url;
        $next = json_decode($app->fxRequest('GET', $nextUrl)->getContent(), true);
        $out['nextPage'] = $nextUrl;
        $out['nextPageFlash'] = $next['flash'] ?? null;
    }

    if (isset($o['after'])) {
        $out['after'] = ($o['after'])();
    }

    return $out;
}

/**
 * fx_capture() without the HTML bodies Symfony writes for redirects and error pages: a
 * redirect keeps its Location, an error keeps the exception message.
 *
 * @return array<string, mixed>
 */
function fxa_capture(Illuminate\Testing\TestResponse $response): array
{
    $out = fx_capture($response);
    if (isset($out['body']) && is_string($out['body']) && str_contains($out['body'], '<html')) {
        if ($out['status'] >= 300 && $out['status'] < 400) {
            unset($out['body']);
        } else {
            $e = $response->exception;
            $out['body'] = '<html error page>';
            if ($e !== null) {
                $out['exception'] = get_class($e).': '.$e->getMessage();
            }
        }
        unset($out['headers']['Content-Type']);
    }

    return $out;
}

/** @param array<int, array<string, mixed>> $list */
function fxa_find(array $list, string $name): ?array
{
    if ($name === '*') {
        return $list;
    }
    foreach ($list as $item) {
        if (($item['type'] ?? null) === 'Action' && ($item['name'] ?? null) === $name) {
            return $item;
        }
        if (($item['type'] ?? null) === 'ActionGroup' && ($item['label'] ?? null) === $name) {
            return $item;
        }
        if (isset($item['actions']) && is_array($item['actions']) && ($found = fxa_find($item['actions'], $name)) !== null) {
            return $found;
        }
    }

    return null;
}

/** Posts left in the database (for `after`). */
function fxa_posts(): array
{
    return Fx\Post::withTrashed()->orderBy('id')->get(['id', 'title', 'slug', 'deleted_at'])->map(static fn ($p) => [$p->id, $p->title, $p->slug, $p->deleted_at?->toIso8601String()])->all();
}

// =========================================================================== cases

$files = [];

/**
 * @param  list<array{0: string, 1: string}>  $cases
 */
$add = static function (string $class, array $cases, ?Closure $serialise = null) use (&$files): void {
    $files[$class] = [$cases, $serialise];
};

$P = 'use AlfaSix\\Alfakit\\Actions\\Action; use FxActions\\Slot;';
$h = static fn (string $actions, string $slot = 'page', string $name = 'go', string $opts = '[]'): string => "Slot::\$header = fn () => [{$actions}];\nreturn fxa(\$app, '{$slot}', '{$name}', {$opts});";
$slotCode = static fn (string $property, string $actions, string $slot, string $name, string $opts = '[]'): string => "Slot::\${$property} = fn () => [{$actions}];\nreturn fxa(\$app, '{$slot}', '{$name}', {$opts});";

// ------------------------------------------------------------------ Action
$A = 'AlfaSix\\Alfakit\\Actions\\Action';
$add('AlfaSix\\Alfakit\\Actions\\Action', [
    ['default', $h("Action::make('go')")],
    ['with handler (hasAction)', $h("Action::make('go')->action(fn () => null)")],
    ['label', $h("Action::make('go')->label('Go now')")],
    ['label closure', $h("Action::make('go')->label(fn (): string => 'Computed '.strtoupper('x'))")],
    ['hiddenLabel', $h("Action::make('go')->icon('rocket')->hiddenLabel()")],
    ['labeledFrom', $h("Action::make('go')->icon('rocket')->labeledFrom('md')")],
    ['icon + iconPosition after', $h("Action::make('go')->icon('rocket')->iconPosition(AlfaSix\\Alfakit\\Support\\Enums\\IconPosition::After)")],
    ['icon enum-ish heroicon alias', $h("Action::make('go')->icon('heroicon-o-pencil')")],
    ['color danger', $h("Action::make('go')->color('danger')")],
    ['color enum', $h("Action::make('go')->color(AlfaSix\\Alfakit\\Support\\Enums\\Color::Success)")],
    ['color custom hex', $h("Action::make('go')->color('#ff0000')")],
    ['button', $h("Action::make('go')->button()")],
    ['link', $h("Action::make('go')->link()")],
    ['ghost', $h("Action::make('go')->ghost()")],
    ['iconButton', $h("Action::make('go')->icon('rocket')->iconButton()")],
    ['variant outline enum', $h("Action::make('go')->variant(AlfaSix\\Alfakit\\Support\\Enums\\ActionVariant::Outline)")],
    ['outlined', $h("Action::make('go')->button()->outlined()")],
    ['size sm', $h("Action::make('go')->size(AlfaSix\\Alfakit\\Support\\Enums\\Size::Small)")],
    ['size xl', $h("Action::make('go')->size(AlfaSix\\Alfakit\\Support\\Enums\\Size::ExtraLarge)")],
    ['badge', $h("Action::make('go')->badge(5)")],
    ['badge trigger (no value)', $h("Action::make('go')->badge()")],
    ['badge + badgeColor closure', $h("Action::make('go')->badge(12)->badgeColor(fn (\$badge) => \$badge > 10 ? 'danger' : 'gray')")],
    ['tooltip', $h("Action::make('go')->tooltip('Does the thing')")],
    ['keyBindings', $h("Action::make('go')->keyBindings(['mod+g', 'shift+g'])")],
    ['extraAttributes', $h("Action::make('go')->extraAttributes(['class' => 'x', 'data-test' => 'go'])")],
    ['extraAttributes merge', $h("Action::make('go')->extraAttributes(['class' => 'a'])->extraAttributes(['data-x' => '1'], merge: true)")],
    ['sort order of two actions', $h("Action::make('b')->sort(2), Action::make('a')->sort(1)", 'page', '*')],
    ['hidden', $h("Action::make('go')->hidden(), Action::make('other')", 'page', '*')],
    ['visible false', $h("Action::make('go')->visible(false), Action::make('other')", 'page', '*')],
    ['visible closure', $h("Action::make('go')->visible(fn (): bool => auth()->id() === 1)")],
    ['disabled', $h("Action::make('go')->disabled()")],
    ['disabled closure', $h("Action::make('go')->disabled(fn () => true)->action(fn () => null)")],
    ['url', $h("Action::make('go')->url('https://example.com/docs')")],
    ['url new tab', $h("Action::make('go')->url('https://example.com', shouldOpenInNewTab: true)")],
    ['openUrlInNewTab', $h("Action::make('go')->url('/fx/posts')->openUrlInNewTab()")],
    ['url closure', $h("Action::make('go')->url(fn (): string => url('/fx/posts'))")],
    ['postToUrl', $h("Action::make('go')->url('/fx/posts')->postToUrl()")],
    ['download', $h("Action::make('go')->url('/files/report.csv')->download()")],
    ['url javascript: is sanitised?', $h("Action::make('go')->url('javascript:alert(1)')")],
    ['requiresConfirmation (modal)', $h("Action::make('go')->requiresConfirmation()->action(fn () => null)")],
    ['requiresConfirmation closure false', $h("Action::make('go')->requiresConfirmation(fn () => false)->action(fn () => null)")],
    ['confirmation with color and icon', $h("Action::make('go')->requiresConfirmation()->color('danger')->icon('trash-2')->action(fn () => null)")],
    ['modalHeading/Description/Icon/IconColor', $h("Action::make('go')->requiresConfirmation()->modalHeading('Really?')->modalDescription('This cannot be undone.')->modalIcon('alert-triangle')->modalIconColor('warning')->action(fn () => null)")],
    ['modalWidth enum', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->modalWidth(AlfaSix\\Alfakit\\Support\\Enums\\Width::FiveExtraLarge)->action(fn () => null)")],
    ['modalWidth string', $h("Action::make('go')->requiresConfirmation()->modalWidth('sm')->action(fn () => null)")],
    ['slideOver', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->slideOver()->action(fn () => null)")],
    ['slideOver start', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->slideOver()->slideOverPosition(AlfaSix\\Alfakit\\Support\\Enums\\SlideOverPosition::Start)->action(fn () => null)")],
    ['modalAlignment center', $h("Action::make('go')->requiresConfirmation()->modalAlignment(AlfaSix\\Alfakit\\Support\\Enums\\Alignment::Center)->action(fn () => null)")],
    ['modalFooterActionsAlignment end', $h("Action::make('go')->requiresConfirmation()->modalFooterActionsAlignment(AlfaSix\\Alfakit\\Support\\Enums\\Alignment::End)->action(fn () => null)")],
    ['sticky header/footer', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->stickyModalHeader()->stickyModalFooter()->action(fn () => null)")],
    ['modalClickThrough', $h("Action::make('go')->requiresConfirmation()->modalClickThrough()->action(fn () => null)")],
    ['window/overlay attributes', $h("Action::make('go')->requiresConfirmation()->extraModalWindowAttributes(['class' => 'w'])->extraModalOverlayAttributes(['class' => 'o'])->action(fn () => null)")],
    ['modalAutofocus false, closeModalByClickingAway false, closeModalByEscaping false, modalCloseButton false', $h("Action::make('go')->requiresConfirmation()->modalAutofocus(false)->closeModalByClickingAway(false)->closeModalByEscaping(false)->modalCloseButton(false)->action(fn () => null)")],
    ['submit/cancel labels', $h("Action::make('go')->requiresConfirmation()->modalSubmitActionLabel('Yes, do it')->modalCancelActionLabel('No')->action(fn () => null)")],
    ['modalSubmitAction false', $h("Action::make('go')->requiresConfirmation()->modalSubmitAction(false)->action(fn () => null)")],
    ['modalCancelAction false', $h("Action::make('go')->requiresConfirmation()->modalCancelAction(false)->action(fn () => null)")],
    ['modalHidden', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->modalHidden()->action(fn () => null)")],
    ['modalContent text + footer', $h("Action::make('go')->modalContent('Plain content')->modalContentFooter(new Illuminate\\Support\\HtmlString('<b>footer</b>'))->action(fn () => null)")],
    ['modalContent components', $h("Action::make('go')->modalContent([AlfaSix\\Alfakit\\Schemas\\Components\\Text::make('Hello world')])->action(fn () => null)")],
    ['unsavedChangesAlert', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->unsavedChangesAlert()->action(fn () => null)")],
    ['form in modal', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')->required(), AlfaSix\\Alfakit\\Forms\\Components\\Toggle::make('notify')])->action(fn (array \$data) => null)")],
    ['schema() alias + fillForm', $h("Action::make('go')->schema([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->fillForm(['name' => 'prefilled'])->action(fn () => null)")],
    ['fillForm closure from record (edit page)', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])->fillForm(fn (\$record) => ['title' => \$record->title])->action(fn () => null)", 'edit')],
    ['disabledForm', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->fillForm(['name' => 'x'])->disabledForm()->action(fn () => null)")],
    ['mountUsing', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->mountUsing(fn (\$form) => \$form->fill(['name' => 'mounted']))->action(fn () => null)")],
    ['mountUsing cancel -> {cancelled}', $h("Action::make('go')->requiresConfirmation()->mountUsing(function (Action \$action) { AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Nope')->danger()->send(); \$action->cancel(); })->action(fn () => null)")],
    ['wizard steps', $h("Action::make('go')->steps([AlfaSix\\Alfakit\\Schemas\\Components\\Wizard\\Step::make('One')->schema([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('a')]), AlfaSix\\Alfakit\\Schemas\\Components\\Wizard\\Step::make('Two')->schema([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('b')])])->action(fn () => null)")],
    ['wizard startOnStep + skippableSteps', $h("Action::make('go')->steps([AlfaSix\\Alfakit\\Schemas\\Components\\Wizard\\Step::make('One')->schema([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('a')]), AlfaSix\\Alfakit\\Schemas\\Components\\Wizard\\Step::make('Two')->schema([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('b')])])->startOnStep(2)->skippableSteps()->action(fn () => null)")],
    ['extraModalFooterActions + makeModalSubmitAction', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->extraModalFooterActions(fn (Action \$action) => [\$action->makeModalSubmitAction('another', ['another' => true])->label('Save & another'), Action::make('help')->url('https://example.com/help')])->action(fn () => null)")],
    ['nested modal action (registerModalActions) + child modal', "Slot::\$header = fn () => [Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->registerModalActions([Action::make('child')->requiresConfirmation()->overlayParentActions()->cancelParentActionsOnClose()->action(fn () => null)])->action(fn () => null)];\nreturn ['parent' => fxa(\$app, 'page', 'go'), 'child' => fxa(\$app, 'page', 'go', ['modal' => true, 'action' => 'go>child'])];"],
    ['cancelParentActions on run', $h("Action::make('go')->requiresConfirmation()->registerModalActions([Action::make('child')->cancelParentActions()->action(fn () => null)])->action(fn () => null)", 'page', 'go', "['modal' => false, 'action' => 'go>child', 'run' => []]")],
    ['submitsModal arguments in footer', $h("Action::make('go')->requiresConfirmation()->extraModalFooterActions([Action::make('publish')->submitsModal()->arguments(['publish' => true])])->action(fn () => null)")],
    ['openDatabaseNotifications', $h("Action::make('go')->openDatabaseNotifications()", 'page', 'go', "['panel' => fn (\$p) => \$p->databaseNotifications()]")],
    ['formId (submits a page form)', $h("Action::make('go')->formId('form')")],
    ['authorize false (hidden)', $h("Action::make('go')->authorize(false), Action::make('other')", 'page', '*')],
    ['authorize false + authorizationTooltip', $h("Action::make('go')->authorize(false)->authorizationTooltip()->authorizationMessage('Admins only')->action(fn () => null)")],
    ['authorize false + authorizationNotification (run)', $h("Action::make('go')->authorize(false)->authorizationNotification()->authorizationMessage('Admins only')->action(fn () => null)", 'page', 'go', "['run' => []]")],
    ['authorize ability string (no policy -> allowed?)', $h("Action::make('go')->authorize('update')->action(fn () => null)", 'edit')],
    ['run: handler returns nothing (redirect back + alfakitAction flash)', $h("Action::make('go')->action(fn () => null)", 'page', 'go', "['run' => []]")],
    ['run: successNotificationTitle', $h("Action::make('go')->action(fn () => null)->successNotificationTitle('Done!')", 'page', 'go', "['run' => []]")],
    ['run: successNotification custom', $h("Action::make('go')->action(fn () => null)->successNotification(AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Custom')->body('Body')->success())", 'page', 'go', "['run' => []]")],
    ['run: failureNotificationTitle after halt', $h("Action::make('go')->action(function (Action \$action) { \$action->failureNotificationTitle('Failed!'); \$action->sendFailureNotification(); \$action->halt(); })", 'page', 'go', "['run' => []]")],
    ['run: halt', $h("Action::make('go')->action(fn (Action \$action) => \$action->halt())", 'page', 'go', "['run' => []]")],
    ['run: cancel', $h("Action::make('go')->action(fn (Action \$action) => \$action->cancel())", 'page', 'go', "['run' => []]")],
    ['run: successRedirectUrl', $h("Action::make('go')->action(fn () => null)->successRedirectUrl('/fx/posts')", 'page', 'go', "['run' => []]")],
    ['run: successRedirectUrl external is sanitised?', $h("Action::make('go')->action(fn () => null)->successRedirectUrl('https://evil.example/x')", 'page', 'go', "['run' => []]")],
    ['run: handler returns redirect()', $h("Action::make('go')->action(fn () => redirect('/fx/posts'))", 'page', 'go', "['run' => []]")],
    ['run: handler returns a download', $h("Action::make('go')->action(fn () => response()->streamDownload(fn () => print('a,b'), 'report.csv'))", 'page', 'go', "['run' => []]")],
    ['run: closeModal false', $h("Action::make('go')->requiresConfirmation()->closeModal(false)->action(fn () => null)", 'page', 'go', "['run' => []]")],
    ['run: replaceMountedAction', $h("Action::make('go')->requiresConfirmation()->action(fn (Action \$action) => \$action->replaceMountedAction('next', ['step' => 2])), Action::make('next')->requiresConfirmation()->action(fn () => null)", 'page', 'go', "['run' => []]")],
    ['run: form validation error', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')->required()->maxLength(3)])->action(fn () => null)", 'page', 'go', "['run' => ['data' => ['name' => 'toolong']]]")],
    ['run: form data reaches handler, mutateFormDataUsing', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->mutateFormDataUsing(fn (array \$data) => [...\$data, 'name' => strtoupper(\$data['name'])])->action(fn (array \$data) => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Got '.\$data['name'])->send())", 'page', 'go', "['run' => ['data' => ['name' => 'ada']]]")],
    ['run: lifecycle hooks order', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->before(fn () => session()->push('fx.hooks', 'before'))->beforeFormValidated(fn () => session()->push('fx.hooks', 'beforeFormValidated'))->afterFormValidated(fn () => session()->push('fx.hooks', 'afterFormValidated'))->after(fn () => session()->push('fx.hooks', 'after'))->action(fn () => session()->push('fx.hooks', 'action'))", 'page', 'go', "['run' => ['data' => ['name' => 'x']], 'after' => fn () => session('fx.hooks')]")],
    ['run: arguments', $h("Action::make('go')->action(fn (array \$arguments) => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title(json_encode(\$arguments))->send())", 'page', 'go', "['run' => ['arguments' => ['a' => 1]]]")],
    ['run: url action cannot be executed (400)', $h("Action::make('go')->url('/fx/posts')", 'page', 'go', "['run' => []]")],
    ['run: rateLimit 1 per minute, 2 runs', $h("Action::make('go')->rateLimit(1)->action(fn () => null)", 'page', 'go', "['run' => ['times' => 2]]")],
    ['run: rateLimit custom notification title', $h("Action::make('go')->rateLimit(1, 30)->rateLimitedNotificationTitle('Slow down')->action(fn () => null)", 'page', 'go', "['run' => ['times' => 2]]")],
    ['requiresPasswordConfirmation modal', $h("Action::make('go')->requiresPasswordConfirmation()->action(fn () => null)")],
    ['run: requiresPasswordConfirmation without password', $h("Action::make('go')->requiresPasswordConfirmation()->action(fn () => null)", 'page', 'go', "['run' => []]")],
    ['run: requiresPasswordConfirmation wrong password', $h("Action::make('go')->requiresPasswordConfirmation()->action(fn () => null)", 'page', 'go', "['run' => ['password' => 'nope']]")],
    ['run: requiresPasswordConfirmation right password, remember 5 min', $h("Action::make('go')->requiresPasswordConfirmation(rememberForMinutes: 5)->action(fn () => null)", 'page', 'go', "['run' => ['password' => 'password'], 'after' => fn () => ['auth.password_confirmed_at (unix time, real clock)' => is_int(session('auth.password_confirmed_at'))]]")],
    ['run: databaseTransaction rolls back on exception', $h("Action::make('go')->databaseTransaction()->action(function () { Fx\\Post::query()->create(['title' => 'tx']); throw new RuntimeException('boom'); })", 'page', 'go', "['run' => [], 'after' => fn () => fxa_posts()]")],
    ['undoable custom undo (run + undo token)', $h("Action::make('go')->undoable(fn () => null)->action(fn () => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Archived')->success()->send())", 'page', 'go', "['run' => []]")],
    ['undoable schema skipConfirmationWhenUndoable', $h("Action::make('go')->requiresConfirmation()->undoable(fn () => null, 10)->skipConfirmationWhenUndoable()->action(fn () => null)")],
    ['closure injection: record, model, arguments on edit page', $h("Action::make('go')->label(fn (\$record, \$model) => \$record->title.' / '.class_basename(\$model))->action(fn () => null)", 'edit')],
    ['recordTitle', $h("Action::make('go')->recordTitle('Custom title')->requiresConfirmation()->modalHeading(fn (Action \$action) => 'Delete '.\$action->getRecordTitle())->action(fn () => null)", 'edit')],
    ['record action (table row) with record key', $slotCode('record', "Action::make('go')->requiresConfirmation()->action(fn () => null)", 'record', 'go')],
    ['modal hooks beforeFormFilled/afterFormFilled + modifyFormUsing', $h("Action::make('go')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('name')])->beforeFormFilled(fn () => session()->push('fx.hooks', 'beforeFormFilled'))->afterFormFilled(fn () => session()->push('fx.hooks', 'afterFormFilled'))->modifyFormUsing(fn (\$form) => \$form->components([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('replaced')]))->action(fn () => null)", 'page', 'go', "['after' => fn () => session('fx.hooks')]")],
    ['run: failureNotification custom', $h("Action::make('go')->failureNotification(AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Custom failure')->danger())->action(function (Action \$action) { \$action->sendFailureNotification(); \$action->halt(); })", 'page', 'go', "['run' => []]")],
    ['run: rateLimitedNotification custom', $h("Action::make('go')->rateLimit(1)->rateLimitedNotification(fn (int \$seconds) => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title('Wait '.\$seconds.'s')->warning())->action(fn () => null)", 'page', 'go', "['run' => ['times' => 2]]")],
    ['record + recordKey on a custom page', $h("Action::make('go')->record(Fx\\Post::query()->find(2))->requiresConfirmation()->modalHeading(fn (\$record) => 'About '.\$record->title)->action(fn () => null)")],
    ['recordKey only', $h("Action::make('go')->recordKey('abc')")],
    ['model() on custom page', $h("Action::make('go')->model(Fx\\Post::class)->label(fn (\$model) => class_basename(\$model))")],
    ['accessSelectedRecords on a header action', $slotCode('toolbar', "Action::make('go')->accessSelectedRecords()->action(fn () => null)", 'toolbar', 'go')],
    ['run: undoStrategy snapshot + undoTrackedAttributes on edit page', $h("Action::make('go')->undoable()->undoStrategy(AlfaSix\\Alfakit\\Actions\\Undo\\UndoStrategy::Snapshot)->undoTrackedAttributes(['title'])->action(fn (\$record) => \$record->update(['title' => 'Changed']))->successNotificationTitle('Changed')", 'edit', 'go', "['run' => [], 'after' => fn () => fxa_posts()]")],
    ['run: undoUsing + undoData', $h("Action::make('go')->undoable()->undoUsing(fn (array \$data) => null)->action(fn (Action \$action) => \$action->undoData(['previous' => 'x']))->successNotificationTitle('Done')", 'page', 'go', "['run' => []]")],
    ['combined', $h("Action::make('go')->label('Publish')->icon('send')->color('success')->button()->size(AlfaSix\\Alfakit\\Support\\Enums\\Size::Large)->badge(3)->tooltip('Publish it')->keyBindings(['mod+p'])->extraAttributes(['data-x' => 1])->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('note')])->modalHeading('Publish post')->modalDescription('Goes live now')->modalWidth('lg')->modalSubmitActionLabel('Publish')->slideOver()->stickyModalFooter()->action(fn () => null)")],
]);

// ------------------------------------------------------------------ ActionGroup
$add('AlfaSix\\Alfakit\\Actions\\ActionGroup', [
    ['default dropdown', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a'), Action::make('b')->color('danger')])", 'page', '*')],
    ['label/icon/color/tooltip', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->label('More')->icon('ellipsis')->color('gray')->tooltip('More actions')", 'page', '*')],
    ['button variant + size', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->label('More')->button()->size(AlfaSix\\Alfakit\\Support\\Enums\\Size::Small)", 'page', '*')],
    ['iconButton', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->iconButton()", 'page', '*')],
    ['variant enum + iconPosition', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->label('X')->icon('chevron-down')->iconPosition(AlfaSix\\Alfakit\\Support\\Enums\\IconPosition::After)->variant(AlfaSix\\Alfakit\\Support\\Enums\\ActionVariant::Outline)", 'page', '*')],
    ['dropdown options', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->dropdownPlacement('bottom-end')->dropdownWidth(AlfaSix\\Alfakit\\Support\\Enums\\Width::ExtraSmall)->dropdownOffset(8)->maxHeight('200px')", 'page', '*')],
    ['dropdownWidth string', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->dropdownWidth('16rem')", 'page', '*')],
    ['dropdown(false): inline', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a'), Action::make('b')])->dropdown(false)", 'page', '*')],
    ['buttonGroup', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a'), Action::make('b')])->buttonGroup()", 'page', '*')],
    ['hidden group', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->hidden(), Action::make('other')", 'page', '*')],
    ['all children hidden', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')->hidden()]), Action::make('other')", 'page', '*')],
    ['nested groups', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a'), AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('b'), Action::make('c')])->dropdown(false)])", 'page', '*')],
    ['modal of grouped action', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('go')->requiresConfirmation()->action(fn () => null)])", 'page', 'go')],
    ['closure label', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')])->label(fn (): string => 'Closure')", 'page', '*')],
    ['record + recordKey propagate to children', $h("AlfaSix\\Alfakit\\Actions\\ActionGroup::make([Action::make('a')->label(fn (\$record) => 'For '.\$record->title)])->record(Fx\\Post::query()->find(2))->recordKey(2)", 'page', '*')],
    ['record group in table row', $slotCode('record', "AlfaSix\\Alfakit\\Actions\\ActionGroup::make([AlfaSix\\Alfakit\\Actions\\EditAction::make(), AlfaSix\\Alfakit\\Actions\\DeleteAction::make()])", 'record', '*')],
]);

// ------------------------------------------------------------------ BulkAction / BulkActionGroup
$bulk = static fn (string $actions, string $name, string $opts = '[]'): string => "Slot::\$bulk = fn () => [{$actions}];\nreturn fxa(\$app, 'bulk', '{$name}', {$opts});";
$add('AlfaSix\\Alfakit\\Actions\\BulkAction', [
    ['default', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->action(fn () => null)", 'mark')],
    ['requiresConfirmation + modal with selection', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->requiresConfirmation()->action(fn () => null)", 'mark')],
    ['form in modal', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('reason')])->action(fn () => null)", 'mark')],
    ['run: records reach handler (deselect)', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->action(fn (Illuminate\\Support\\Collection \$records) => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title(\$records->pluck('title')->join(','))->send())", 'mark', "['run' => ['records' => [1, 2]]]")],
    ['run: deselectRecordsAfterCompletion false', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->deselectRecordsAfterCompletion(false)->action(fn () => null)", 'mark', "['run' => ['records' => [1]]]")],
    ['run: allRecords', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->action(fn (Illuminate\\Support\\Collection \$records) => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title((string) \$records->count())->send())", 'mark', "['run' => ['records' => [], 'allRecords' => true], 'modal' => false]")],
    ['accessSelectedRecords', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->accessSelectedRecords()->action(fn () => null)", 'mark')],
    ['run: authorizeIndividualRecords (no policy)', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->authorizeIndividualRecords('update')->unauthorizedRecordsNotificationTitle('Skipped some')->action(fn () => null)", 'mark', "['run' => ['records' => [1, 2]]]")],
    ['run: reportBulkProcessingFailure', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->action(function (Illuminate\\Support\\Collection \$records, AlfaSix\\Alfakit\\Actions\\BulkAction \$action) { \$action->reportBulkProcessingFailure('locked', 'One post is locked'); })", 'mark', "['run' => ['records' => [1, 2]]]")],
    ['run: fetchSelectedRecords(false) + chunkSelectedRecords', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->fetchSelectedRecords(false)->chunkSelectedRecords(1)->action(fn () => null)", 'mark', "['run' => ['records' => [1, 2]]]")],
    ['run: records() override', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->records(fn () => Fx\\Post::query()->whereKey(2)->get())->action(fn (Illuminate\\Support\\Collection \$records) => AlfaSix\\Alfakit\\Notifications\\Notification::make()->title(\$records->pluck('title')->join(','))->send())", 'mark', "['run' => ['records' => [1]]]")],
    ['label/icon/color', $bulk("AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->label('Mark read')->icon('check')->color('success')->action(fn () => null)", 'mark')],
]);
$add('AlfaSix\\Alfakit\\Actions\\BulkActionGroup', [
    ['default', $bulk("AlfaSix\\Alfakit\\Actions\\BulkActionGroup::make([AlfaSix\\Alfakit\\Actions\\DeleteBulkAction::make(), AlfaSix\\Alfakit\\Actions\\BulkAction::make('mark')->action(fn () => null)])", '*')],
    ['label/icon', $bulk("AlfaSix\\Alfakit\\Actions\\BulkActionGroup::make([AlfaSix\\Alfakit\\Actions\\DeleteBulkAction::make()])->label('Bulk')->icon('list')", '*')],
    ['toolbarActions split into header and bulk', "Slot::\$toolbar = fn () => [Action::make('export'), AlfaSix\\Alfakit\\Actions\\BulkActionGroup::make([AlfaSix\\Alfakit\\Actions\\DeleteBulkAction::make()])];\nreturn ['header' => fxa(\$app, 'toolbar', '*'), 'bulk' => fxa(\$app, 'bulk', '*')];"],
]);

// ------------------------------------------------------------------ prebuilt record actions
$E = "AlfaSix\\Alfakit\\Actions\\";
$add('AlfaSix\\Alfakit\\Actions\\CreateAction', [
    ['list page header: link to create page', $h("{$E}CreateAction::make()", 'list', 'create')],
    ['with form: modal', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')->required()])", 'list', 'create')],
    ['run: creates', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')->required()])", 'list', 'create', "['run' => ['data' => ['title' => 'New']], 'after' => fn () => fxa_posts()]")],
    ['run: create another argument', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')->required()])", 'list', 'create', "['run' => ['data' => ['title' => 'New'], 'arguments' => ['another' => true]]]")],
    ['createAnother(false)', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])->createAnother(false)", 'list', 'create')],
    ['createAnotherAction + preserveFormDataWhenCreatingAnother', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])->createAnotherAction(fn (Action \$a) => \$a->label('Save & next'))->preserveFormDataWhenCreatingAnother(['title'])", 'list', 'create')],
    ['run: mutateDataUsing + using', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])->mutateDataUsing(fn (array \$data) => [...\$data, 'slug' => 'mutated'])->using(fn (array \$data, string \$model) => \$model::query()->create([...\$data, 'title' => \$data['title'].'!']))", 'list', 'create', "['run' => ['data' => ['title' => 'Via using']], 'after' => fn () => fxa_posts()]")],
    ['run: validation error', $h("{$E}CreateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')->required()])", 'list', 'create', "['run' => ['data' => []]]")],
    ['relation manager header (comments)', $slotCode('commentsHeader', "{$E}CreateAction::make()", 'comments-header', 'create', "['run' => ['data' => ['body' => 'New comment']], 'after' => fn () => Fx\\Comment::query()->pluck('body', 'post_id')->all()]")],
    ['relation manager header (tags, BelongsToMany)', $slotCode('tagsHeader', "{$E}CreateAction::make()", 'tags-header', 'create', "['run' => ['data' => ['name' => 'fresh']], 'after' => fn () => Illuminate\\Support\\Facades\\DB::table('fx_post_tag')->get()->all()]")],
    ['custom page: model()', $h("{$E}CreateAction::make()->model(Fx\\Post::class)->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])", 'page', 'create', "['run' => ['data' => ['title' => 'From page']], 'after' => fn () => fxa_posts()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\EditAction', [
    ['table row: link to edit page', $slotCode('record', "{$E}EditAction::make()", 'record', 'edit')],
    ['view page header', $h("{$E}EditAction::make()", 'view', 'edit')],
    ['table row with form: modal filled from record', $slotCode('record', "{$E}EditAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])", 'record', 'edit')],
    ['run: saves', $slotCode('record', "{$E}EditAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])", 'record', 'edit', "['run' => ['data' => ['title' => 'Edited']], 'after' => fn () => fxa_posts()]")],
    ['run: mutateRecordDataUsing + mutateDataUsing + using', $slotCode('record', "{$E}EditAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])->mutateRecordDataUsing(fn (array \$data) => [...\$data, 'title' => 'pre: '.\$data['title']])->mutateDataUsing(fn (array \$data) => [...\$data, 'slug' => 'edited'])->using(function (\$record, array \$data) { \$record->update(\$data); return \$record; })", 'record', 'edit', "['run' => ['data' => ['title' => 'Edited']], 'after' => fn () => fxa_posts()]")],
    ['relation manager row (comments)', $slotCode('commentsRecord', "{$E}EditAction::make()", 'comments-record', 'edit')],
    ['tags row edits pivot? ', $slotCode('tagsRecord', "{$E}EditAction::make()", 'tags-record', 'edit')],
    ['offeredBeforeRecord', $h("{$E}EditAction::make()->offeredBeforeRecord()", 'list', 'edit')],
    ['without offeredBeforeRecord: hidden without record', $h("{$E}EditAction::make(), Action::make('other')", 'list', '*')],
]);
$add('AlfaSix\\Alfakit\\Actions\\ViewAction', [
    ['table row: link to view page', $slotCode('record', "{$E}ViewAction::make()", 'record', 'view')],
    ['edit page header', $h("{$E}ViewAction::make()", 'edit', 'view')],
    ['row with infolist modal (relation manager)', $slotCode('commentsRecord', "{$E}ViewAction::make()", 'comments-record', 'view')],
    ['custom infolist in modal', $slotCode('record', "{$E}ViewAction::make()->url(null)->schema([AlfaSix\\Alfakit\\Infolists\\Components\\TextEntry::make('title')])", 'record', 'view')],
]);
$add('AlfaSix\\Alfakit\\Actions\\DeleteAction', [
    ['edit page header', $h("{$E}DeleteAction::make()", 'edit', 'delete')],
    ['run from edit page: soft deletes, redirects to index', $h("{$E}DeleteAction::make()", 'edit', 'delete', "['run' => [], 'after' => fn () => fxa_posts()]")],
    ['table row', $slotCode('record', "{$E}DeleteAction::make()", 'record', 'delete')],
    ['run from table row', $slotCode('record', "{$E}DeleteAction::make()", 'record', 'delete', "['run' => [], 'after' => fn () => fxa_posts()]")],
    ['hidden for trashed record (view page of trashed post)', $h("{$E}DeleteAction::make(), {$E}RestoreAction::make(), {$E}ForceDeleteAction::make()", 'view', '*', "['seed' => fn () => Fx\\Post::query()->find(1)->delete()]")],
    ['customised', $h("{$E}DeleteAction::make()->label('Remove')->modalHeading('Remove post?')->successNotificationTitle('Gone')", 'edit', 'delete', "['run' => []]")],
    ['relation manager row (comments)', $slotCode('commentsRecord', "{$E}DeleteAction::make()", 'comments-record', 'delete', "['run' => [], 'after' => fn () => Fx\\Comment::query()->count()]")],
    ['undoable delete', $slotCode('record', "{$E}DeleteAction::make()->undoable()", 'record', 'delete', "['run' => [], 'after' => fn () => fxa_posts()]")],
]);
$trashed = "'seed' => fn () => Fx\\Post::query()->find(1)->delete()";
$add('AlfaSix\\Alfakit\\Actions\\ForceDeleteAction', [
    ['view page of trashed record', $h("{$E}ForceDeleteAction::make()", 'view', 'forceDelete', "[{$trashed}]")],
    ['run', $h("{$E}ForceDeleteAction::make()", 'view', 'forceDelete', "[{$trashed}, 'run' => [], 'after' => fn () => fxa_posts()]")],
    ['hidden on non-trashed', $h("{$E}ForceDeleteAction::make(), Action::make('other')", 'view', '*')],
]);
$add('AlfaSix\\Alfakit\\Actions\\RestoreAction', [
    ['view page of trashed record', $h("{$E}RestoreAction::make()", 'view', 'restore', "[{$trashed}]")],
    ['run', $h("{$E}RestoreAction::make()", 'view', 'restore', "[{$trashed}, 'run' => [], 'after' => fn () => fxa_posts()]")],
    ['hidden on non-trashed', $h("{$E}RestoreAction::make(), Action::make('other')", 'view', '*')],
]);
$add('AlfaSix\\Alfakit\\Actions\\ReplicateAction', [
    ['table row', $slotCode('record', "{$E}ReplicateAction::make()", 'record', 'replicate')],
    ['run: replicates', $slotCode('record', "{$E}ReplicateAction::make()->excludeAttributes(['slug'])", 'record', 'replicate', "['run' => [], 'after' => fn () => fxa_posts()]")],
    ['with form + hooks', $slotCode('record', "{$E}ReplicateAction::make()->form([AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('title')])->beforeReplicaSaved(fn (\$replica, array \$data) => \$replica->fill(\$data))->afterReplicaSaved(fn (\$replica) => null)", 'record', 'replicate', "['run' => ['data' => ['title' => 'Copy']], 'after' => fn () => fxa_posts()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\DeleteBulkAction', [
    ['default', $bulk("{$E}DeleteBulkAction::make()", 'delete')],
    ['run', $bulk("{$E}DeleteBulkAction::make()", 'delete', "['run' => ['records' => [1, 2]], 'after' => fn () => fxa_posts()]")],
    ['relation manager (comments)', $slotCode('commentsBulk', "{$E}DeleteBulkAction::make()", 'comments-bulk', 'delete', "['run' => ['records' => [1]], 'after' => fn () => Fx\\Comment::query()->count()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\ForceDeleteBulkAction', [
    ['default', $bulk("{$E}ForceDeleteBulkAction::make()", 'forceDelete')],
    ['run', $bulk("{$E}ForceDeleteBulkAction::make()", 'forceDelete', "['run' => ['records' => [1]], 'after' => fn () => fxa_posts(), {$trashed}]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\RestoreBulkAction', [
    ['default', $bulk("{$E}RestoreBulkAction::make()", 'restore')],
    ['run', $bulk("{$E}RestoreBulkAction::make()", 'restore', "['run' => ['records' => [1]], 'after' => fn () => fxa_posts(), {$trashed}]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\AttachAction', [
    ['tags header', $slotCode('tagsHeader', "{$E}AttachAction::make()", 'tags-header', 'attach')],
    ['options: preloadRecordSelect, multiple, recordSelectSearchColumns', $slotCode('tagsHeader', "{$E}AttachAction::make()->preloadRecordSelect()->multiple()->recordSelectSearchColumns(['name'])", 'tags-header', 'attach')],
    ['with pivot form + recordSelect customised', $slotCode('tagsHeader', "{$E}AttachAction::make()->recordSelect(fn (\$select) => \$select->placeholder('Pick a tag'))->form(fn (\$action) => [\$action->getRecordSelect(), AlfaSix\\Alfakit\\Forms\\Components\\TextInput::make('note')])->recordSelectOptionsQuery(fn (\$query) => \$query->orderBy('name'))", 'tags-header', 'attach')],
    ['run: attaches', $slotCode('tagsHeader', "{$E}AttachAction::make()", 'tags-header', 'attach', "['run' => ['data' => ['recordId' => 2]], 'after' => fn () => Illuminate\\Support\\Facades\\DB::table('fx_post_tag')->get()->all()]")],
    ['allowDuplicates', $slotCode('tagsHeader', "{$E}AttachAction::make()->allowDuplicates()", 'tags-header', 'attach')],
    ['tableSelect', $slotCode('tagsHeader', "{$E}AttachAction::make()->tableSelect(true)", 'tags-header', 'attach')],
]);
$add('AlfaSix\\Alfakit\\Actions\\DetachAction', [
    ['tags row', $slotCode('tagsRecord', "{$E}DetachAction::make()", 'tags-record', 'detach')],
    ['run', $slotCode('tagsRecord', "{$E}DetachAction::make()", 'tags-record', 'detach', "['run' => [], 'after' => fn () => Illuminate\\Support\\Facades\\DB::table('fx_post_tag')->count()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\DetachBulkAction', [
    ['tags bulk', $slotCode('tagsBulk', "{$E}DetachBulkAction::make()", 'tags-bulk', 'detach')],
    ['run', $slotCode('tagsBulk', "{$E}DetachBulkAction::make()", 'tags-bulk', 'detach', "['run' => ['records' => [1]], 'after' => fn () => Illuminate\\Support\\Facades\\DB::table('fx_post_tag')->count()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\AssociateAction', [
    ['comments header', $slotCode('commentsHeader', "{$E}AssociateAction::make()", 'comments-header', 'associate', "['seed' => fn () => Fx\\Comment::query()->create(['body' => 'Orphan'])]")],
    ['options', $slotCode('commentsHeader', "{$E}AssociateAction::make()->preloadRecordSelect()->multiple()->recordSelectSearchColumns(['body'])->recordSelectOptionsQuery(fn (\$query) => \$query->orderBy('body'))->recordSelect(fn (\$select) => \$select->placeholder('Pick'))", 'comments-header', 'associate', "['seed' => fn () => Fx\\Comment::query()->create(['body' => 'Orphan'])]")],
    ['run', $slotCode('commentsHeader', "{$E}AssociateAction::make()", 'comments-header', 'associate', "['seed' => fn () => Fx\\Comment::query()->create(['body' => 'Orphan']), 'run' => ['data' => ['recordId' => 2]], 'after' => fn () => Fx\\Comment::query()->pluck('post_id', 'id')->all()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\DissociateAction', [
    ['comments row', $slotCode('commentsRecord', "{$E}DissociateAction::make()", 'comments-record', 'dissociate')],
    ['run', $slotCode('commentsRecord', "{$E}DissociateAction::make()", 'comments-record', 'dissociate', "['run' => [], 'after' => fn () => Fx\\Comment::query()->pluck('post_id', 'id')->all()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\DissociateBulkAction', [
    ['comments bulk', $slotCode('commentsBulk', "{$E}DissociateBulkAction::make()", 'comments-bulk', 'dissociate')],
    ['run', $slotCode('commentsBulk', "{$E}DissociateBulkAction::make()", 'comments-bulk', 'dissociate', "['run' => ['records' => [1]], 'after' => fn () => Fx\\Comment::query()->pluck('post_id', 'id')->all()]")],
]);

// Import / export need an Importer / Exporter class.
$add('AlfaSix\\Alfakit\\Actions\\ExportAction', [
    ['list header', $h("{$E}ExportAction::make()->exporter(FxActions\\PostExporter::class)", 'list', 'export')],
    ['options', $h("{$E}ExportAction::make()->exporter(FxActions\\PostExporter::class)->formats([AlfaSix\\Alfakit\\Actions\\Exports\\Enums\\ExportFormat::Csv])->columnMapping(false)->chunkSize(50)->maxRows(1000)->fileName('posts')->fileDisk('local')->columnMappingColumns(2)->enableVisibleTableColumnsByDefault()", 'list', 'export')],
    ['modifyQueryUsing + options + job', $h("{$E}ExportAction::make()->exporter(FxActions\\PostExporter::class)->modifyQueryUsing(fn (\$query) => \$query->whereKey(1))->options(['x' => 1])->job(AlfaSix\\Alfakit\\Actions\\Exports\\Jobs\\ExportCsv::class)", 'list', 'export')],
    ['run', $h("{$E}ExportAction::make()->exporter(FxActions\\PostExporter::class)", 'list', 'export', "['run' => ['data' => ['columns' => ['id', 'title'], 'columnLabels' => ['id' => 'Key']]], 'after' => fn () => Illuminate\\Support\\Facades\\DB::table('exports')->get()->map(fn (\$r) => (array) \$r)->all()]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\ExportBulkAction', [
    ['bulk', $bulk("{$E}ExportBulkAction::make()->exporter(FxActions\\PostExporter::class)", 'export')],
    ['options', $bulk("{$E}ExportBulkAction::make()->exporter(FxActions\\PostExporter::class)->formats([AlfaSix\\Alfakit\\Actions\\Exports\\Enums\\ExportFormat::Xlsx])->columnMapping(false)->columnMappingColumns(1)->enableVisibleTableColumnsByDefault()->chunkSize(10)->maxRows(5)->fileName('sel')->fileDisk('local')->options([])", 'export')],
]);
$add('AlfaSix\\Alfakit\\Actions\\ImportAction', [
    ['list header', $h("{$E}ImportAction::make()->importer(FxActions\\PostImporter::class)", 'list', 'import')],
    ['options', $h("{$E}ImportAction::make()->importer(FxActions\\PostImporter::class)->chunkSize(10)->maxRows(500)->maxFileSize(1024)->csvDelimiter(';')->headerOffset(1)->fileRules(['mimes:csv,txt'])->options(['x' => 1])", 'list', 'import')],
]);
$add('AlfaSix\\Alfakit\\Actions\\HistoryAction', [
    ['hidden for a model without HasRecordVersions', $h("{$E}HistoryAction::make(), Action::make('other')", 'edit', '*')],
    ['versioned record (custom page, two versions)', $h("{$E}HistoryAction::make()->record(FxActions\\VersionedPost::query()->find(1))", 'page', 'history', "['seed' => function () { \$p = FxActions\\VersionedPost::query()->find(1); \$p->update(['title' => 'Hello v2']); \$p->update(['title' => 'Hello v3', 'slug' => 'v3']); }]")],
    ['options', $h("{$E}HistoryAction::make()->record(FxActions\\VersionedPost::query()->find(1))->attributeLabels(['title' => 'Headline'])->limit(1)->restorable()", 'page', 'history', "['seed' => function () { \$p = FxActions\\VersionedPost::query()->find(1); \$p->update(['title' => 'Hello v2']); }]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\ImpersonateAction', [
    ['users row (cannot impersonate self)', $slotCode('record', "{$E}ImpersonateAction::make()", 'users-record', '*', "['actingAs' => fn () => FxActions\\AdminUser::query()->find(1)]")],
    ['users row other user (record = first row), run starts impersonation', $slotCode('record', "{$E}ImpersonateAction::make()->redirectTo('/fx')->backTo('/fx/users')", 'users-record', 'impersonate', "['actingAs' => fn () => FxActions\\AdminUser::query()->find(1), 'seed' => fn () => Fx\\User::query()->create(['name' => 'Bob', 'email' => 'bob@example.com', 'password' => 'x']), 'run' => [], 'after' => fn () => ['auth_id' => auth()->id(), 'impersonation' => session()->get('alfakit.impersonation.fx')]]")],
]);
$add('AlfaSix\\Alfakit\\Actions\\LocaleSwitcher', [
    ['explicit locales', $h("AlfaSix\\Alfakit\\Actions\\LocaleSwitcher::make(['en' => 'English', 'ar' => 'العربية'])", 'page', '*')],
    ['panel locales', $h("AlfaSix\\Alfakit\\Actions\\LocaleSwitcher::make()", 'page', '*', "['panel' => fn (\$p) => \$p->locales(['en', 'fr', 'ar'])]")],
    ['run: switch', $h("AlfaSix\\Alfakit\\Actions\\LocaleSwitcher::make(['en', 'fr'])", 'page', 'translatableLocale-fr', "['run' => [], 'modal' => false]")],
]);

// ------------------------------------------------------------------ Notifications
$N = 'AlfaSix\\Alfakit\\Notifications\\Notification';
$NA = 'AlfaSix\\Alfakit\\Notifications\\Actions\\Action';
$notif = static fn (string $expr): string => "\$n = {$expr};\nreturn fxn(\$app, \$n);";
/** toArray, the database payload, the broadcast payload and the bell-menu JSON of a stored row. */
function fxn(FixtureApp $app, AlfaSix\Alfakit\Notifications\Notification $n): array
{
    fx_panel('fx', static fn ($p) => $p->login()->pages([FxActions\ActionsPage::class]));
    $user = fx_user();
    $out = ['toArray' => $n->toArray(), 'databaseMessage' => $n->getDatabaseMessage(), 'broadcastMessage' => $n->getBroadcastMessage()->data];
    $n->sendToDatabase($user);
    $row = Illuminate\Support\Facades\DB::table('notifications')->first();
    $out['storedRow'] = ['type' => $row->type, 'notifiable_type' => $row->notifiable_type, 'data' => json_decode($row->data, true)];
    $out['bellMenu'] = AlfaSix\Alfakit\Notifications\Notification::serializeDatabaseNotifications($user->notifications()->get());

    return $out;
}
$add($N, [
    ['default (title only)', $notif("{$N}::make()->title('Saved')")],
    ['explicit id', $notif("{$N}::make('n-1')->title('Saved')")],
    ['id()', $notif("{$N}::make()->id('n-2')->title('Saved')")],
    ['body', $notif("{$N}::make()->title('Saved')->body('Your <b>post</b> was saved')")],
    ['body Htmlable', $notif("{$N}::make()->title('Saved')->body(new Illuminate\\Support\\HtmlString('<b>bold</b>'))")],
    ['success', $notif("{$N}::make()->title('ok')->success()")],
    ['warning', $notif("{$N}::make()->title('w')->warning()")],
    ['danger', $notif("{$N}::make()->title('d')->danger()")],
    ['info', $notif("{$N}::make()->title('i')->info()")],
    ['status string', $notif("{$N}::make()->title('s')->status('primary')")],
    ['icon + iconColor', $notif("{$N}::make()->title('i')->icon('bell')->iconColor('warning')")],
    ['icon alias heroicon', $notif("{$N}::make()->title('i')->icon('heroicon-o-bell')")],
    ['color', $notif("{$N}::make()->title('c')->color('danger')")],
    ['color enum', $notif("{$N}::make()->title('c')->color(AlfaSix\\Alfakit\\Support\\Enums\\Color::Info)")],
    ['duration ms', $notif("{$N}::make()->title('d')->duration(1500)")],
    ['seconds', $notif("{$N}::make()->title('d')->seconds(3)")],
    ['persistent', $notif("{$N}::make()->title('d')->persistent()")],
    ['view + data', $notif("{$N}::make()->title('v')->view('custom-toast', ['a' => 1])")],
    ['date', $notif("{$N}::make()->title('d')->date('2025-12-31T10:00:00+00:00')")],
    ['undo', $notif("{$N}::make()->title('u')->undo(['token' => 't', 'seconds' => 8, 'url' => '/fx/_alfakit/actions/undo'])")],
    ['closures', $notif("{$N}::make()->title(fn () => 'Closure title')->body(fn () => 'Closure body')->status(fn () => 'success')->duration(fn () => 2000)")],
    ['actions', $notif("{$N}::make()->title('With actions')->actions([{$NA}::make('view')->url('/fx/posts/1'), {$NA}::make('undo')->label('Undo')->color('danger')->button()->markAsRead()->close(), {$NA}::make('ext')->url('https://example.com', shouldOpenInNewTab: true)->icon('external-link')->size(AlfaSix\\Alfakit\\Support\\Enums\\Size::Small)->link()->markAsUnread()->dispatch('post-updated', ['id' => 1])])")],
    ['tenant / forAllTenants', $notif("{$N}::make()->title('t')->forAllTenants()")],
    ['combined', $notif("{$N}::make('combo')->title('Post published')->body('It is live')->success()->icon('send')->iconColor('success')->color('success')->duration(10000)->actions([{$NA}::make('open')->url('/fx/posts/1')])")],
    ['fromArray of a foreign (non-alfakit) database row sanitises body', "fx_panel('fx', fn (\$p) => \$p->login()->pages([FxActions\\ActionsPage::class]));\nreturn ['toArray' => {$N}::fromArray(['title' => 'Foreign', 'body' => '<script>x</script><b>ok</b>', 'actions' => [['name' => 'go', 'url' => 'javascript:alert(1)']]])->toArray()];"],
    ['flash: send() inside an action -> session + next Inertia page', "Slot::\$header = fn () => [Action::make('go')->action(function () { {$N}::make()->title('One')->success()->send(); {$N}::make()->title('Two')->body('second')->danger()->send(); })];\nreturn fxa(\$app, 'page', 'go', ['run' => []]);"],
    ['broadcast(): BroadcastNotification type + payload', "fx_panel('fx', fn (\$p) => \$p->login()->pages([FxActions\\ActionsPage::class]));\n\$user = fx_user();\nIlluminate\\Support\\Facades\\Notification::fake();\n{$N}::make('b-1')->title('Live')->success()->broadcast(\$user);\n\$sent = [];\nIlluminate\\Support\\Facades\\Notification::assertSentTo(\$user, AlfaSix\\Alfakit\\Notifications\\BroadcastNotification::class, function (\$n) use (&\$sent, \$user) { \$sent[] = ['id' => \$n->id, 'type' => \$n->broadcastType(), 'via' => \$n->via(\$user), 'data' => \$n->toBroadcast(\$user)->data]; return true; });\nreturn ['broadcast' => \$sent];"],
    ['bell menu: unread vs read', "fx_panel('fx', fn (\$p) => \$p->login()->pages([FxActions\\ActionsPage::class]));\n\$user = fx_user();\n{$N}::make()->title('Unread')->sendToDatabase(\$user);\n{$N}::make()->title('Read')->sendToDatabase(\$user);\n\$user->notifications()->where('data->title', 'Read')->update(['read_at' => now()]);\nreturn ['bellMenu' => {$N}::serializeDatabaseNotifications(\$user->notifications()->orderBy('id')->get())];"],
]);
$add($NA, [
    ['default', "return ['toArray' => {$NA}::make('view_post')->toArray()];"],
    ['url + new tab', "return ['toArray' => {$NA}::make('v')->url('/fx/posts/1', true)->toArray()];"],
    ['openUrlInNewTab', "return ['toArray' => {$NA}::make('v')->url('/x')->openUrlInNewTab()->toArray()];"],
    ['unsafe url', "return ['toArray' => {$NA}::make('v')->url('javascript:alert(1)')->toArray()];"],
    ['markAsRead/markAsUnread/close', "return ['toArray' => {$NA}::make('v')->markAsRead()->markAsUnread()->close()->toArray()];"],
    ['iconPosition', "return ['toArray' => {$NA}::make('v')->icon('eye')->iconPosition(AlfaSix\\Alfakit\\Support\\Enums\\IconPosition::After)->toArray()];"],
    ['button / link / size / color / icon', "return ['button' => {$NA}::make('a')->button()->size(AlfaSix\\Alfakit\\Support\\Enums\\Size::Large)->color('primary')->icon('eye')->toArray(), 'link' => {$NA}::make('b')->link()->toArray()];"],
    ['label + closures', "return ['toArray' => {$NA}::make('v')->label(fn () => 'Closure')->url(fn () => '/fx')->toArray()];"],
    ['dispatch', "return ['toArray' => {$NA}::make('v')->dispatch('refresh', ['x' => 1])->toArray()];"],
    ['fromAction', "return ['toArray' => {$NA}::fromAction(AlfaSix\\Alfakit\\Actions\\Action::make('go')->label('Go')->url('/fx')->color('success')->icon('rocket'))->toArray()];"],
    ['fromArray round trip', "return ['toArray' => {$NA}::fromArray(['name' => 'x', 'label' => 'X', 'url' => '/a', 'openUrlInNewTab' => true, 'markAsRead' => true, 'size' => 'sm', 'variant' => 'button', 'dispatch' => ['event' => 'e', 'data' => []]])->toArray()];"],
]);

// =========================================================================== run

/**
 * Upload policies (FileUpload `uploadPolicy`, an encrypted token) carry `exp` from the real
 * clock (time()), and the form fingerprint of their component covers that token: both are
 * replaced by placeholders.
 */
function fxa_stabilise(mixed $value): mixed
{
    if ($value instanceof stdClass) {
        if (isset($value->fingerprints, $value->components) && is_array($value->components)) {
            foreach ($value->components as $i => $component) {
                if ($component instanceof stdClass && isset($component->uploadPolicy) && isset($value->fingerprints->{(string) $i})) {
                    $value->fingerprints->{(string) $i} = '<fingerprint: covers uploadPolicy>';
                    fx_note('Form fingerprints of components holding an uploadPolicy token replaced by "<fingerprint: covers uploadPolicy>"');
                }
            }
        }
        foreach (get_object_vars($value) as $k => $v) {
            if ($k === 'exp' && is_int($v) && isset($value->owner)) {
                $value->exp = '<exp: time() + lifetime>';
                fx_note('uploadPolicy token payload `exp` (real clock) replaced by "<exp: time() + lifetime>"');

                continue;
            }
            $value->{$k} = fxa_stabilise($v);
        }

        return $value;
    }
    if (is_array($value)) {
        return array_map(fxa_stabilise(...), $value);
    }

    return $value;
}

/**
 * Setters never called in a case. For subclasses only the methods the parent class does not
 * have (inherited ones are covered in the parent's file).
 */
function fxa_uncovered(string $class, array $cases): array
{
    $missing = fx_uncovered($class, array_map(static fn ($c) => (array) $c, $cases));
    $parent = (new ReflectionClass($class))->getParentClass();
    if ($parent === false || ! str_starts_with($parent->getName(), 'AlfaSix\\Alfakit\\Actions\\')) {
        return $missing;
    }

    return array_values(array_filter($missing, static fn (string $m): bool => ! $parent->hasMethod($m)));
}

$setup = (string) file_get_contents(FXA_SETUP_FILE);
$helpers = (string) file_get_contents(__FILE__);
$helperSource = substr($helpers, (int) strpos($helpers, 'function fxa('), (int) strpos($helpers, '// =========================================================================== cases') - (int) strpos($helpers, 'function fxa('));
$only = getenv('FX_ONLY') ?: null;

fx_clean('actions');
foreach ($files as $class => [$cases, $serialise]) {
    if ($only !== null && ! str_contains($class, $only)) {
        continue;
    }
    fwrite(STDERR, "{$class}\n");
    $out = [];
    foreach ($cases as [$name, $code]) {
        Slot::reset();
        $out[] = fxa_stabilise(json_decode(json_encode(fx_run($name, $P."\n".$code, $serialise)), false));
    }
    $short = substr($class, strrpos($class, '\\') + 1);
    $file = str_contains($class, 'Notifications\\Actions') ? 'NotificationAction' : $short;
    fx_write('actions', $file, [
        'class' => $class,
        'source' => fx_ref($class),
        'methods' => fx_methods($class),
        'setup' => $setup,
        'helpers' => $helperSource,
        'cases' => $out,
        'uncovered' => fxa_uncovered($class, $out),
    ]);
}
fx_done('actions');
