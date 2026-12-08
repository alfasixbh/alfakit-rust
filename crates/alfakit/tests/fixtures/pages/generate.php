<?php

/**
 * Golden fixtures for full Inertia page objects: custom pages, the dashboard, auth pages and
 * resource pages (list, create, edit, view, related records, relation managers, nested and
 * singular resources). See README.md.
 *
 *   ALFAKIT_PATH=/path/to/alfakit php crates/alfakit/tests/fixtures/pages/generate.php
 */

declare(strict_types=1);

require __DIR__.'/../_php/server-lib.php';

/** The throwaway panel, resources, pages and widgets every case uses (also stored in each fixture as "setup"). */
const FXP_SETUP = <<<'PHP'
namespace FxPages {
    use AlfaSix\Alfakit\Actions\Action;
    use AlfaSix\Alfakit\Actions\CreateAction;
    use AlfaSix\Alfakit\Actions\DeleteAction;
    use AlfaSix\Alfakit\Actions\DeleteBulkAction;
    use AlfaSix\Alfakit\Actions\EditAction;
    use AlfaSix\Alfakit\Actions\ForceDeleteAction;
    use AlfaSix\Alfakit\Actions\RestoreAction;
    use AlfaSix\Alfakit\Actions\ViewAction;
    use AlfaSix\Alfakit\Auth\MultiFactor\App\AppAuthentication;
    use AlfaSix\Alfakit\Auth\MultiFactor\App\Contracts\HasAppAuthentication;
    use AlfaSix\Alfakit\Auth\MultiFactor\App\Contracts\HasAppAuthenticationRecovery;
    use AlfaSix\Alfakit\Auth\MultiFactor\Concerns\InteractsWithAppAuthentication;
    use AlfaSix\Alfakit\Auth\MultiFactor\Concerns\InteractsWithAppAuthenticationRecovery;
    use AlfaSix\Alfakit\Auth\MultiFactor\Concerns\InteractsWithEmailAuthentication;
    use AlfaSix\Alfakit\Auth\MultiFactor\Email\Contracts\HasEmailAuthentication;
    use AlfaSix\Alfakit\Auth\MultiFactor\Email\EmailAuthentication;
    use AlfaSix\Alfakit\Clusters\Cluster;
    use AlfaSix\Alfakit\Forms\Components\Select;
    use AlfaSix\Alfakit\Forms\Components\Textarea;
    use AlfaSix\Alfakit\Forms\Components\TextInput;
    use AlfaSix\Alfakit\Forms\Components\Toggle;
    use AlfaSix\Alfakit\Infolists\Components\TextEntry;
    use AlfaSix\Alfakit\Navigation\NavigationItem;
    use AlfaSix\Alfakit\Navigation\SubNavigationPosition;
    use AlfaSix\Alfakit\Pages\Dashboard;
    use AlfaSix\Alfakit\Pages\Dashboard\Concerns\HasFiltersForm;
    use AlfaSix\Alfakit\Pages\Page;
    use AlfaSix\Alfakit\Panel;
    use AlfaSix\Alfakit\Resources\Pages\CreateRecord;
    use AlfaSix\Alfakit\Resources\Pages\EditRecord;
    use AlfaSix\Alfakit\Resources\Pages\ListRecords;
    use AlfaSix\Alfakit\Resources\Pages\ManageRelatedRecords;
    use AlfaSix\Alfakit\Resources\Pages\ManageSingularRecord;
    use AlfaSix\Alfakit\Resources\Pages\ViewRecord;
    use AlfaSix\Alfakit\Resources\ParentResourceRegistration;
    use AlfaSix\Alfakit\Resources\RelationManagers\RelationGroup;
    use AlfaSix\Alfakit\Resources\RelationManagers\RelationManager;
    use AlfaSix\Alfakit\Resources\Resource;
    use AlfaSix\Alfakit\Schemas\Components\Section;
    use AlfaSix\Alfakit\Schemas\Components\Tabs\Tab;
    use AlfaSix\Alfakit\Schemas\Components\Text;
    use AlfaSix\Alfakit\Schemas\Schema;
    use AlfaSix\Alfakit\Tables\Columns\TextColumn;
    use AlfaSix\Alfakit\Tables\Filters\TernaryFilter;
    use AlfaSix\Alfakit\Tables\Filters\TrashedFilter;
    use AlfaSix\Alfakit\Tables\Table;
    use AlfaSix\Alfakit\Widgets\ChartWidget;
    use AlfaSix\Alfakit\Widgets\StatsOverviewWidget;
    use AlfaSix\Alfakit\Widgets\StatsOverviewWidget\Stat;
    use AlfaSix\Alfakit\Widgets\TableWidget;
    use AlfaSix\Alfakit\Contracts\CanAccessPanel;
    use Fx\Category;
    use Fx\Comment;
    use Fx\Post;
    use Fx\Tag;
    use Illuminate\Database\Eloquent\Builder;
    use Illuminate\Database\Eloquent\Model;

    /** The panel of every case; $more adds options. */
    function panel(?\Closure $more = null): Panel
    {
        return fx_panel('admin', function (Panel $panel) use ($more): Panel {
            $panel = $panel
                ->login()
                ->registration()
                ->passwordReset()
                ->emailVerification()
                ->profile()
                ->brandName('Fixture')
                ->navigationGroups(['Content', 'Settings'])
                ->pages([Dashboard::class, ReportsPage::class, SecretPage::class, SettingsCluster::class, GeneralSettings::class, SecuritySettings::class])
                ->resources([PostResource::class, CommentResource::class, CategoryResource::class, TagSettingsResource::class]);

            return $more ? $more($panel) : $panel;
        });
    }

    /** Deterministic records: 2 categories, 2 tags, 3 posts (one soft-deleted), 2 comments. */
    function seed(): void
    {
        $news = Category::query()->create(['name' => 'News']);
        Category::query()->create(['name' => 'Tech']);
        $php = Tag::query()->create(['name' => 'php']);
        $rust = Tag::query()->create(['name' => 'rust']);
        $first = Post::query()->create(['title' => 'Hello world', 'slug' => 'hello-world', 'body' => 'First post', 'status' => 'published', 'is_published' => true, 'rating' => 5, 'category_id' => $news->id, 'author_id' => 1, 'published_at' => now()->subDay()]);
        Post::query()->create(['title' => 'Draft notes', 'slug' => 'draft-notes', 'status' => 'draft', 'category_id' => $news->id, 'author_id' => 1]);
        Post::query()->create(['title' => 'Old news', 'slug' => 'old-news', 'status' => 'archived', 'author_id' => 1])->delete();
        $first->tags()->attach($php->id, ['note' => 'main']);
        $first->tags()->attach($rust->id);
        Comment::query()->create(['post_id' => $first->id, 'body' => 'Nice post']);
        Comment::query()->create(['post_id' => $first->id, 'body' => 'Thanks']);
    }

    class MfaUser extends \Fx\User implements CanAccessPanel, HasAppAuthentication, HasAppAuthenticationRecovery, HasEmailAuthentication
    {
        use InteractsWithAppAuthentication;
        use InteractsWithAppAuthenticationRecovery;
        use InteractsWithEmailAuthentication;

        public function canAccessPanel(Panel $panel): bool
        {
            return $this->getAttribute('email') !== 'banned@example.com';
        }
    }

    class VerifiableUser extends \Fx\User implements \Illuminate\Contracts\Auth\MustVerifyEmail
    {
        use \Illuminate\Auth\MustVerifyEmail;
    }

    class DenyAllPolicy
    {
        public function viewAny($user): bool { return false; }
        public function view($user, $record): bool { return false; }
        public function create($user): bool { return false; }
        public function update($user, $record): bool { return false; }
        public function delete($user, $record): bool { return false; }
    }

    class ReadOnlyPolicy
    {
        public function viewAny($user): bool { return true; }
        public function view($user, $record): bool { return true; }
        public function create($user): bool { return false; }
        public function update($user, $record): bool { return false; }
        public function delete($user, $record): bool { return false; }
    }

    // ------------------------------------------------------------ custom pages

    class ReportsPage extends Page
    {
        protected static ?string $slug = 'reports';
        protected static ?string $title = 'Reports';
        protected static ?string $navigationIcon = 'chart-bar';
        protected static ?string $navigationGroup = 'Content';
        protected static ?int $navigationSort = 3;

        public static function getNavigationBadge(): string|int|null { return 4; }

        public function getSubheading(): ?string { return 'Monthly figures'; }

        protected function getHeaderActions(): array
        {
            return [
                Action::make('refresh')->label('Refresh')->icon('refresh-cw')->action(fn () => null),
                Action::make('docs')->label('Docs')->url('https://alfakit.dev')->openUrlInNewTab(),
            ];
        }

        public function content(Schema $schema): Schema
        {
            return $schema->components([
                Section::make('Summary')->description('This month')->schema([
                    Text::make('Revenue is up 12%.'),
                ]),
            ]);
        }
    }

    class SecretPage extends Page
    {
        protected static ?string $slug = 'secret';
        public static function canAccess(): bool { return false; }
    }

    class PublicPage extends Page
    {
        protected static ?string $slug = 'public';
        protected static bool $isGuestAccessible = true;
    }

    class SettingsCluster extends Cluster
    {
        protected static ?string $navigationIcon = 'settings';
        protected static ?int $navigationSort = 9;
    }

    class GeneralSettings extends Page
    {
        protected static ?string $cluster = SettingsCluster::class;
        protected static ?string $title = 'General';
        protected static ?string $navigationIcon = 'sliders';
        protected static ?int $navigationSort = 1;
    }

    class SecuritySettings extends Page
    {
        protected static ?string $cluster = SettingsCluster::class;
        protected static ?string $title = 'Security';
        protected static ?string $navigationIcon = 'lock';
        protected static ?int $navigationSort = 2;
    }

    // ------------------------------------------------------------ dashboard

    class PostStats extends StatsOverviewWidget
    {
        protected function getStats(): array
        {
            return [
                Stat::make('Posts', Post::query()->count())->description('All time')->icon('file-text')->color('primary'),
                Stat::make('Published', Post::query()->where('is_published', true)->count())->color('success'),
            ];
        }
    }

    class PostsChart extends ChartWidget
    {
        protected ?string $heading = 'Posts per status';

        protected function getChartType(): string { return 'bar'; }

        protected function getData(): array
        {
            return ['datasets' => [['label' => 'Posts', 'data' => [1, 1, 1]]], 'labels' => ['published', 'draft', 'archived']];
        }
    }

    class LatestPosts extends TableWidget
    {
        protected int|string|array $columnSpan = 'full';

        public function table(Table $table): Table
        {
            return $table->query(Post::query())->columns([TextColumn::make('title'), TextColumn::make('status')->badge()])->paginated(false);
        }
    }

    class FilteredDashboard extends Dashboard
    {
        use HasFiltersForm;

        public function filtersForm(Schema $schema): Schema
        {
            return $schema->components([
                Select::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
                TextInput::make('search')->maxLength(20),
            ]);
        }

        public function getWidgets(): array { return [PostStats::class, PostsChart::class, LatestPosts::class]; }

        public function getColumns(): int|array { return 2; }
    }

    // ------------------------------------------------------------ resources

    class PostResource extends Resource
    {
        protected static ?string $model = Post::class;
        protected static ?string $navigationIcon = 'file-text';
        protected static ?string $navigationGroup = 'Content';
        protected static ?string $recordTitleAttribute = 'title';
        protected static ?SubNavigationPosition $subNavigationPosition = SubNavigationPosition::Top;

        public static function form(Schema $schema): Schema
        {
            return $schema->components([
                Section::make('Content')->schema([
                    TextInput::make('title')->required()->maxLength(100),
                    TextInput::make('slug'),
                    Select::make('category_id')->label('Category')->relationship('category', 'name'),
                    Toggle::make('is_published'),
                    Textarea::make('body'),
                ]),
            ]);
        }

        public static function infolist(Schema $schema): Schema
        {
            return $schema->components([
                TextEntry::make('title'),
                TextEntry::make('category.name')->label('Category'),
                TextEntry::make('status')->badge(),
            ]);
        }

        public static function table(Table $table): Table
        {
            return $table
                ->columns([
                    TextColumn::make('title')->searchable()->sortable(),
                    TextColumn::make('category.name')->label('Category'),
                    TextColumn::make('status')->badge(),
                ])
                ->filters([TernaryFilter::make('is_published'), TrashedFilter::make()])
                ->recordActions([ViewAction::make(), EditAction::make(), DeleteAction::make()])
                ->toolbarActions([DeleteBulkAction::make()]);
        }

        public static function getRelations(): array
        {
            return [
                CommentsRelationManager::class,
                RelationGroup::make('Taxonomy', [TagsRelationManager::class]),
            ];
        }

        public static function getGloballySearchableAttributes(): array { return ['title', 'slug']; }

        public static function getGlobalSearchResultDetails(Model $record): array { return ['Status' => $record->status]; }

        public static function getRecordSubNavigation(\AlfaSix\Alfakit\Resources\Pages\Page $page): array
        {
            return $page->generateNavigationItems([ViewPost::class, EditPost::class, ManagePostComments::class]);
        }

        public static function getPages(): array
        {
            return [
                'index' => ListPosts::route('/'),
                'create' => CreatePost::route('/create'),
                'view' => ViewPost::route('/{record}'),
                'edit' => EditPost::route('/{record}/edit'),
                'comments' => ManagePostComments::route('/{record}/discussion'),
            ];
        }
    }

    class ListPosts extends ListRecords
    {
        protected static string $resource = PostResource::class;

        protected function getHeaderActions(): array { return [CreateAction::make()]; }

        public function getTabs(): array
        {
            return [
                'all' => Tab::make('All'),
                'published' => Tab::make('Published')->icon('check')->badge(1)->modifyQueryUsing(fn (Builder $query) => $query->where('is_published', true)),
                'drafts' => Tab::make('Drafts')->modifyQueryUsing(fn (Builder $query) => $query->where('status', 'draft')),
            ];
        }
    }

    class CreatePost extends CreateRecord
    {
        protected static string $resource = PostResource::class;
    }

    class EditPost extends EditRecord
    {
        protected static string $resource = PostResource::class;

        protected function getHeaderActions(): array
        {
            return [ViewAction::make(), DeleteAction::make(), ForceDeleteAction::make(), RestoreAction::make()];
        }
    }

    class ViewPost extends ViewRecord
    {
        protected static string $resource = PostResource::class;

        protected function getHeaderActions(): array { return [EditAction::make()]; }
    }

    class ManagePostComments extends ManageRelatedRecords
    {
        protected static string $resource = PostResource::class;
        protected static string $relationship = 'comments';
        protected static ?string $navigationIcon = 'message-square';

        public function form(Schema $schema): Schema
        {
            return $schema->components([Textarea::make('body')->required()]);
        }

        public function table(Table $table): Table
        {
            return $table->columns([TextColumn::make('body')])->headerActions([CreateAction::make()])->recordActions([EditAction::make(), DeleteAction::make()]);
        }
    }

    class CommentsRelationManager extends RelationManager
    {
        protected static string $relationship = 'comments';

        public function form(Schema $schema): Schema
        {
            return $schema->components([Textarea::make('body')->required()]);
        }

        public function table(Table $table): Table
        {
            return $table->columns([TextColumn::make('body')])->headerActions([CreateAction::make()])->recordActions([EditAction::make(), DeleteAction::make()]);
        }
    }

    class TagsRelationManager extends RelationManager
    {
        protected static string $relationship = 'tags';

        public function table(Table $table): Table
        {
            return $table->columns([TextColumn::make('name'), TextColumn::make('note')]);
        }
    }

    /** Nested under posts: /admin/posts/{parent}/comments… */
    class CommentResource extends Resource
    {
        protected static ?string $model = Comment::class;
        protected static ?string $slug = 'comments';
        protected static ?string $recordTitleAttribute = 'body';

        public static function getParentResourceRegistration(): ?ParentResourceRegistration
        {
            return PostResource::asParent()->relationship('comments')->inverseRelationship('post');
        }

        public static function form(Schema $schema): Schema
        {
            return $schema->components([Textarea::make('body')->required()]);
        }

        public static function table(Table $table): Table
        {
            return $table->columns([TextColumn::make('body')])->recordActions([EditAction::make()]);
        }

        public static function getPages(): array
        {
            return [
                'index' => ListComments::route('/'),
                'create' => CreateComment::route('/create'),
                'edit' => EditComment::route('/{record}/edit'),
            ];
        }
    }

    class ListComments extends ListRecords
    {
        protected static string $resource = CommentResource::class;

        protected function getHeaderActions(): array { return [CreateAction::make()]; }
    }

    class CreateComment extends CreateRecord
    {
        protected static string $resource = CommentResource::class;
    }

    class EditComment extends EditRecord
    {
        protected static string $resource = CommentResource::class;
    }

    /** "Manage records": one list page, create and edit in modals (Filament's ManageRecords). */
    class CategoryResource extends Resource
    {
        protected static ?string $model = Category::class;
        protected static ?string $navigationIcon = 'folder';
        protected static ?string $navigationGroup = 'Content';
        protected static ?string $recordTitleAttribute = 'name';

        public static function form(Schema $schema): Schema
        {
            return $schema->components([TextInput::make('name')->required()]);
        }

        public static function table(Table $table): Table
        {
            return $table->columns([TextColumn::make('name')->searchable()])->recordActions([EditAction::make(), DeleteAction::make()]);
        }

        public static function getPages(): array
        {
            return ['index' => ManageCategories::route('/')];
        }
    }

    class ManageCategories extends ListRecords
    {
        protected static string $resource = CategoryResource::class;

        protected function getHeaderActions(): array { return [CreateAction::make()]; }
    }

    /** A resource for one record (ManageSingularRecord). */
    class TagSettingsResource extends Resource
    {
        protected static ?string $model = Tag::class;
        protected static ?string $slug = 'tag-settings';
        protected static ?string $navigationGroup = 'Settings';
        protected static ?string $navigationLabel = 'Tag settings';

        public static function form(Schema $schema): Schema
        {
            return $schema->components([TextInput::make('name')->required()]);
        }

        public static function getPages(): array
        {
            return ['index' => ManageTagSettings::route('/')];
        }
    }

    class ManageTagSettings extends ManageSingularRecord
    {
        protected static string $resource = TagSettingsResource::class;
    }
}
PHP;

eval(FXP_SETUP);

// ------------------------------------------------------------------ helpers

/** fx_capture(), with HTML error/redirect pages reduced to the exception they render. */
function fxp_capture(Illuminate\Testing\TestResponse $response): array
{
    $out = fx_capture($response);
    if (isset($out['body']) && is_string($out['body']) && str_starts_with(ltrim($out['body']), '<!DOCTYPE html>')) {
        if ($out['status'] >= 300 && $out['status'] < 400) {
            $out['body'] = '<redirect page html>';
        } elseif ($out['status'] >= 400) {
            $e = $response->exception;
            $out['body'] = '<error page html>';
            if ($e !== null) {
                $out['exception'] = get_class($e).($e->getMessage() !== '' ? ': '.$e->getMessage() : '');
            }
        } else {
            // Full page loads: keep only the data-page JSON of the root view.
            $html = (string) $response->baseResponse->getContent();
            if (preg_match('#(<script data-page="app" type="application/json">)(.*?)(</script>)#s', $html, $m)) {
                $out['dataPage'] = json_decode($m[2], false);
                $html = str_replace($m[0], $m[1].'<data-page>'.$m[3], $html);
            }
            $out['body'] = $html;
        }
    }

    return $out;
}

/**
 * PHP for one page request. $before runs after panel + user + seed; $panel adds panel options.
 */
function fxp_code(string $url, string $as = 'user', string $panel = '', string $before = '', array $headers = [], bool $inertia = true, string $method = 'GET', array $data = []): string
{
    $lines = [];
    $lines[] = $panel === '' ? '\FxPages\panel();' : '\FxPages\panel(fn (AlfaSix\Alfakit\Panel $panel) => $panel'.$panel.');';
    if ($as === 'user') {
        $lines[] = '$app->actingAs(fx_user());';
    } elseif ($as === 'unverified' || $as === 'verified') {
        $lines[] = 'config()->set(\'auth.providers.users.model\', \\FxPages\\VerifiableUser::class); app(\'auth\')->forgetGuards();';
        $lines[] = '$app->actingAs(\\FxPages\\VerifiableUser::query()->create([\'name\' => \'Ada Admin\', \'email\' => \'ada@example.com\', \'password\' => \'password\', \'email_verified_at\' => '.($as === 'verified' ? 'now()' : 'null').']));';
    } elseif ($as === 'guest') {
        $lines[] = 'fx_user();';
    }
    $lines[] = '\FxPages\seed();';
    if ($before !== '') {
        $lines[] = trim($before);
    }
    $req = ['method' => $method, 'url' => $url, 'headers' => array_filter([...($inertia ? ['X-Inertia' => 'true', 'X-Inertia-Version' => ''] : []), ...$headers])];
    if ($data !== []) {
        $req['data'] = $data;
    }
    $reqExport = var_export($req, true);
    $h = var_export($headers, true);
    $d = var_export($data, true);
    $in = $inertia ? 'true' : 'false';
    $lines[] = "return ['request' => {$reqExport}, 'response' => fxp_capture(\$app->fxRequest('{$method}', '{$url}', {$d}, {$h}, inertia: {$in}))];";

    return implode("\n", $lines);
}

/** A partial reload of $props of $component (deferred props, lazy props). */
function fxp_partial(string $url, string $component, string $props, string $as = 'user', string $panel = '', string $before = ''): string
{
    return fxp_code($url, $as, $panel, $before, ['X-Inertia-Partial-Component' => $component, 'X-Inertia-Partial-Data' => $props]);
}

/** @var array<string, array{class: string, cases: list<array{0: string, 1: string}>}> $files */
$files = [];
$add = static function (string $file, string $class, string $name, string $code) use (&$files): void {
    $files[$file]['class'] ??= $class;
    $files[$file]['cases'][] = [$name, $code];
};

$P = 'AlfaSix\\Alfakit\\';

// ------------------------------------------------------------------ custom pages

$add('Page', $P.'Pages\\Page', 'custom page: title, subheading, header actions, content, navigation badge', fxp_code('/admin/reports'));
$add('Page', $P.'Pages\\Page', 'custom page as full HTML (no X-Inertia): root view data-page', fxp_code('/admin/reports', inertia: false));
$add('Page', $P.'Pages\\Page', 'canAccess() false: 403', fxp_code('/admin/secret'));
$add('Page', $P.'Pages\\Page', 'unknown page: 404', fxp_code('/admin/nope'));
$add('Page', $P.'Pages\\Page', 'guest on an auth page: redirect to login (Inertia request)', fxp_code('/admin/reports', 'guest'));
$add('Page', $P.'Pages\\Page', 'guest on an auth page: redirect to login (plain request)', fxp_code('/admin/reports', 'guest', inertia: false));
$add('Page', $P.'Pages\\Page', 'guestAccess(): guest-accessible page served to a guest', fxp_code('/admin/public', 'guest', '->guestAccess()->pages([\\AlfaSix\\Alfakit\\Pages\\Dashboard::class, \\FxPages\\PublicPage::class])'));
$add('Page', $P.'Pages\\Page', 'cluster page with sub-navigation', fxp_code('/admin/settings/general-settings'));
$add('Page', $P.'Pages\\Page', 'cluster root redirects to its first page', fxp_code('/admin/settings'));
$add('Page', $P.'Pages\\Page', 'Inertia version mismatch: 409 with X-Inertia-Location', fxp_code('/admin/reports', headers: ['X-Inertia-Version' => 'stale']));
$add('Page', $P.'Pages\\Page', 'notification sent in the previous request arrives as Inertia flash (alfakitNotifications)', fxp_code('/admin/reports', before: '\\AlfaSix\\Alfakit\\Notifications\\Notification::make()->title(\'Saved\')->body(\'All good\')->success()->send(); app(\'session.store\')->save();'));

// ------------------------------------------------------------------ dashboard

$add('Dashboard', $P.'Pages\\Dashboard', 'default dashboard without widgets', fxp_code('/admin'));
$add('Dashboard', $P.'Pages\\Dashboard', 'dashboard with filters form, stats, chart and table widgets, 2 columns', fxp_code('/admin', panel: '->pages([\\FxPages\\FilteredDashboard::class])'));
$add('Dashboard', $P.'Pages\\Dashboard', 'dashboard filters from the query string', fxp_code('/admin?filters[status]=draft&filters[search]=x', panel: '->pages([\\FxPages\\FilteredDashboard::class])'));
$add('Dashboard', $P.'Pages\\Dashboard', 'panel widgets() on the default dashboard', fxp_code('/admin', panel: '->widgets([\\FxPages\\PostStats::class])'));
$add('Dashboard', $P.'Pages\\Dashboard', 'customizable dashboards', fxp_code('/admin', panel: '->customizableDashboards()->widgets([\\FxPages\\PostStats::class, \\FxPages\\PostsChart::class])'));

// ------------------------------------------------------------------ auth pages

$add('Login', $P.'Auth\\Pages\\Login', 'guest login page', fxp_code('/admin/login', 'guest'));
$add('Login', $P.'Auth\\Pages\\Login', 'guest login page (plain request)', fxp_code('/admin/login', 'guest', inertia: false));
$add('Login', $P.'Auth\\Pages\\Login', 'signed-in user on login: redirect to the panel', fxp_code('/admin/login'));
$add('Login', $P.'Auth\\Pages\\Login', 'login with revealable passwords off and custom slug', fxp_code('/admin/sign-in', 'guest', '->loginRouteSlug("sign-in")->revealablePasswords(false)'));
$add('Login', $P.'Auth\\Pages\\Login', 'login after an intended URL was stored', fxp_code('/admin/login', 'guest', before: '$app->withSession([\'url.intended\' => \'http://localhost/admin/reports\']);'));
$add('Register', $P.'Auth\\Pages\\Register', 'guest registration page', fxp_code('/admin/register', 'guest'));
$add('Register', $P.'Auth\\Pages\\Register', 'signed-in user on register: redirect', fxp_code('/admin/register'));
$add('RequestPasswordReset', $P.'Auth\\Pages\\RequestPasswordReset', 'guest request password reset page', fxp_code('/admin/password-reset/request', 'guest'));
$add('ResetPassword', $P.'Auth\\Pages\\ResetPassword', 'guest reset password page with token and email', fxp_code('/admin/password-reset/reset?token=abc123&email=ada%40example.com', 'guest'));
$add('ResetPassword', $P.'Auth\\Pages\\ResetPassword', 'guest reset password page without query', fxp_code('/admin/password-reset/reset', 'guest'));
$add('EmailVerificationPrompt', $P.'Auth\\Pages\\EmailVerificationPrompt', 'unverified user: prompt', fxp_code('/admin/email-verification/prompt', 'unverified'));
$add('EmailVerificationPrompt', $P.'Auth\\Pages\\EmailVerificationPrompt', 'verified user: redirect to the panel', fxp_code('/admin/email-verification/prompt', 'verified'));
$add('EmailVerificationPrompt', $P.'Auth\\Pages\\EmailVerificationPrompt', 'unverified user on the dashboard: redirect to the prompt', fxp_code('/admin', 'unverified'));
$add('EditProfile', $P.'Auth\\Pages\\EditProfile', 'profile page', fxp_code('/admin/profile'));
$add('EditProfile', $P.'Auth\\Pages\\EditProfile', 'profile page with app and email MFA providers', fxp_code('/admin/profile', 'none', '->multiFactorAuthentication([\\AlfaSix\\Alfakit\\Auth\\MultiFactor\\App\\AppAuthentication::make()->recoverable(), \\AlfaSix\\Alfakit\\Auth\\MultiFactor\\Email\\EmailAuthentication::make()])', 'config()->set(\'auth.providers.users.model\', \\FxPages\\MfaUser::class); app(\'auth\')->forgetGuards(); $app->actingAs(\\FxPages\\MfaUser::query()->create([\'name\' => \'Ada Admin\', \'email\' => \'ada@example.com\', \'password\' => \'password\', \'email_verified_at\' => now()]));'));
$add('EditProfile', $P.'Auth\\Pages\\EditProfile', 'simple profile page (profile(isSimple: true))', fxp_code('/admin/profile', panel: '->profile(isSimple: true)'));
$add('EditProfile', $P.'Auth\\Pages\\EditProfile', 'guest on profile: redirect to login', fxp_code('/admin/profile', 'guest'));
$mfaUser = 'config()->set(\'auth.providers.users.model\', \\FxPages\\MfaUser::class); app(\'auth\')->forgetGuards(); \\FxPages\\MfaUser::query()->create([\'name\' => \'Ada Admin\', \'email\' => \'ada@example.com\', \'password\' => \'password\', \'email_verified_at\' => now(), \'has_email_authentication\' => true]);';
$mfaPanel = '->multiFactorAuthentication([\\AlfaSix\\Alfakit\\Auth\\MultiFactor\\Email\\EmailAuthentication::make(), \\AlfaSix\\Alfakit\\Auth\\MultiFactor\\App\\AppAuthentication::make()->recoverable()])';
// MultiFactorAuthentication::getChallengedUser() compares the pending expiry with time() (wall clock), so it is set far ahead.
$pending = '$app->withSession([\'alfakit.mfa.admin\' => [\'user\' => 1, \'remember\' => false, \'expires\' => 4102444800]]);';
$add('MultiFactorChallenge', $P.'Auth\\Pages\\MultiFactorChallenge', 'no pending challenge: redirect to login', fxp_code('/admin/multi-factor-challenge', 'none', $mfaPanel, $mfaUser));
$add('MultiFactorChallenge', $P.'Auth\\Pages\\MultiFactorChallenge', 'pending challenge, email provider (default method)', fxp_code('/admin/multi-factor-challenge', 'none', $mfaPanel, $mfaUser.' '.$pending.' Illuminate\Support\Facades\Notification::fake();'));
$add('MultiFactorChallenge', $P.'Auth\\Pages\\MultiFactorChallenge', 'pending challenge, recovery method', fxp_code('/admin/multi-factor-challenge/recovery', 'none', $mfaPanel, $mfaUser.' '.$pending));

// ------------------------------------------------------------------ resources

$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'list page: table, tabs, header actions, record actions, filters', fxp_code('/admin/posts'));
$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'list page with ?activeTab=published', fxp_code('/admin/posts?activeTab=published'));
$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'list page with search, sort and filter query', fxp_code('/admin/posts?search=hello&sort=title&direction=desc&filters[is_published][value]=1'));
$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'list page with trashed filter "with"', fxp_code('/admin/posts?filters[trashed][value]=1'));
$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'ManageRecords-style list (create/edit in modals)', fxp_code('/admin/categories'));
$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'policy denies viewAny: 403', fxp_code('/admin/categories', before: 'Illuminate\Support\Facades\Gate::policy(Fx\Category::class, \FxPages\DenyAllPolicy::class);'));
$add('ListRecords', $P.'Resources\\Pages\\ListRecords', 'read-only policy: no create, edit or delete actions', fxp_code('/admin/categories', before: 'Illuminate\Support\Facades\Gate::policy(Fx\Category::class, \FxPages\ReadOnlyPolicy::class);'));
$add('CreateRecord', $P.'Resources\\Pages\\CreateRecord', 'create page', fxp_code('/admin/posts/create'));
$add('CreateRecord', $P.'Resources\\Pages\\CreateRecord', 'create denied by policy: 403', fxp_code('/admin/posts/create', before: 'Illuminate\Support\Facades\Gate::policy(Fx\Post::class, \FxPages\ReadOnlyPolicy::class);'));
$add('EditRecord', $P.'Resources\\Pages\\EditRecord', 'edit page with header actions, relation managers and sub-navigation', fxp_code('/admin/posts/1/edit'));
$add('EditRecord', $P.'Resources\\Pages\\EditRecord', 'edit page, second relation manager active (?relation=1)', fxp_code('/admin/posts/1/edit?relation=1'));
$add('EditRecord', $P.'Resources\\Pages\\EditRecord', 'missing record: 404', fxp_code('/admin/posts/999/edit'));
$add('EditRecord', $P.'Resources\\Pages\\EditRecord', 'soft-deleted record', fxp_code('/admin/posts/3/edit'));
$add('EditRecord', $P.'Resources\\Pages\\EditRecord', 'update denied by policy: 403', fxp_code('/admin/posts/1/edit', before: 'Illuminate\Support\Facades\Gate::policy(Fx\Post::class, \FxPages\ReadOnlyPolicy::class);'));
$add('EditRecord', $P.'Resources\\Pages\\EditRecord', 'guest: redirect to login', fxp_code('/admin/posts/1/edit', 'guest'));
$add('ViewRecord', $P.'Resources\\Pages\\ViewRecord', 'view page: infolist, relation managers, sub-navigation', fxp_code('/admin/posts/1'));
$add('ViewRecord', $P.'Resources\\Pages\\ViewRecord', 'view page, view denied by policy: 403', fxp_code('/admin/posts/1', before: 'Illuminate\Support\Facades\Gate::policy(Fx\Post::class, \FxPages\DenyAllPolicy::class);'));
$add('ManageRelatedRecords', $P.'Resources\\Pages\\ManageRelatedRecords', 'related records page /posts/{record}/discussion', fxp_code('/admin/posts/1/discussion'));
$add('ManageSingularRecord', $P.'Resources\\Pages\\ManageSingularRecord', 'singular record page (existing record)', fxp_code('/admin/tag-settings'));
$add('ManageSingularRecord', $P.'Resources\\Pages\\ManageSingularRecord', 'singular record page (no record yet)', fxp_code('/admin/tag-settings', before: 'Fx\Tag::query()->delete();'));
$add('NestedResource', $P.'Resources\\ParentResourceRegistration', 'nested list /posts/{parent}/comments', fxp_code('/admin/posts/1/comments-list-probe'));
$add('RelationManager', $P.'Resources\\RelationManagers\\RelationManager', 'relation managers on the edit page (props.page.relationManagers)', fxp_code('/admin/posts/1/edit'));
$add('RelationGroup', $P.'Resources\\RelationManagers\\RelationGroup', 'relation group tab active (?relation=1)', fxp_code('/admin/posts/1?relation=1'));
$add('Resource', $P.'Resources\\Resource', 'resource navigation with record title in breadcrumbs (view page)', fxp_code('/admin/posts/2'));
$add('Resource', $P.'Resources\\Resource', 'record route key: slug ($recordRouteKeyName not set → id; unknown key → 404)', fxp_code('/admin/posts/hello-world'));

// Nested resource URLs are discovered at run time (see below) and appended.

// ------------------------------------------------------------------ run

$methodsFor = static function (string $class): array {
    return class_exists($class) ? fx_methods($class) : [];
};

// Find the nested resource's routes once.
$probe = fx_app();
\FxPages\panel();
$nested = [];
foreach (app('router')->getRoutes() as $route) {
    if (str_contains((string) $route->getName(), 'posts.comments.') || str_contains((string) $route->getName(), '.comments.')) {
        $nested[(string) $route->getName()] = $route->uri();
    }
}
$routeList = [];
foreach (app('router')->getRoutes() as $route) {
    if (str_starts_with($route->uri(), 'admin') && ! str_contains($route->uri(), '_alfakit')) {
        $routeList[] = implode('|', array_diff($route->methods(), ['HEAD'])).' /'.$route->uri().'  '.$route->getName();
    }
}
$probe->down();

// Replace the placeholder nested case with the real nested routes.
foreach ($files['NestedResource']['cases'] as $i => $case) {
    unset($files['NestedResource']['cases'][$i]);
}
foreach ($nested as $name => $uri) {
    $url = '/'.str_replace(['{parent}', '{record}'], ['1', '1'], $uri);
    if (str_contains($url, '{')) {
        $url = preg_replace('/\{[^}]+\}/', '1', $url);
    }
    $files['NestedResource']['cases'][] = ["nested route {$name}", fxp_code($url)];
}
$files['NestedResource']['cases'][] = ['nested edit of a comment under the wrong parent: 404', fxp_code('/'.preg_replace('/\{[^}]+\}/', '2', $nested[array_key_last(array_filter($nested, fn ($u) => str_contains($u, 'edit')))] ?? 'admin/x'))];

// Deferred props: partial reloads for every page that announced some (filled in after the first pass).
fx_clean('pages');
$total = 0;
foreach ($files as $file => ['class' => $class, 'cases' => $cases]) {
    $out = [];
    foreach ($cases as [$name, $code]) {
        $case = fx_run($name, $code, null, ['strip_translations' => true]);
        $out[] = $case;
        // Follow up with a partial reload for each deferred group the page announced.
        $body = $case['response']->body ?? null;
        if (is_object($body) && isset($body->deferredProps) && preg_match("/fxRequest\\('GET', '([^']+)'/", $code, $m)) {
            foreach ((array) $body->deferredProps as $group => $props) {
                $partial = str_replace(
                    "fxRequest('GET', '{$m[1]}', array (\n), array (\n)",
                    "fxRequest('GET', '{$m[1]}', array (\n), array ('X-Inertia-Partial-Component' => '{$body->component}', 'X-Inertia-Partial-Data' => '".implode(',', $props)."')",
                    $code,
                );
                $partial = str_replace("'headers' => \n  array (\n    'X-Inertia' => 'true',", "'headers' => \n  array (\n    'X-Inertia-Partial-Component' => '{$body->component}',\n    'X-Inertia-Partial-Data' => '".implode(',', $props)."',\n    'X-Inertia' => 'true',", $partial);
                $out[] = fx_run("{$name} — partial reload of deferred group '{$group}'", $partial, null, ['strip_translations' => true]);
            }
        }
    }
    $total += count($out);
    fx_write('pages', $file, [
        'class' => $class,
        'setup' => FXP_SETUP,
        'routes' => $routeList,
        'methods' => $methodsFor($class),
        'cases' => $out,
        'uncovered' => class_exists($class) ? fx_uncovered($class, array_map(static fn ($c) => ['php' => $c['php']."\n".FXP_SETUP], $out)) : [],
    ]);
}
fx_done('pages');
