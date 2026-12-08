<?php

/*
 * Throwaway pages and resources for the endpoint fixtures (namespace FxEndpoints), on the
 * Fx models of ../_php/server-lib.php. Its source is embedded in every fixture as "setup".
 * Cases configure them through the public static properties.
 */

namespace FxEndpoints {
    use AlfaSix\Alfakit\Actions\Action;
    use AlfaSix\Alfakit\Actions\DeleteAction;
    use AlfaSix\Alfakit\Actions\DeleteBulkAction;
    use AlfaSix\Alfakit\Actions\EditAction;
    use AlfaSix\Alfakit\Forms\Components\Select;
    use AlfaSix\Alfakit\Forms\Components\TextInput;
    use AlfaSix\Alfakit\Notifications\Notification;
    use AlfaSix\Alfakit\Pages\Attributes\Expose;
    use AlfaSix\Alfakit\Pages\Page;
    use AlfaSix\Alfakit\Resources\Pages\CreateRecord;
    use AlfaSix\Alfakit\Resources\Pages\EditRecord;
    use AlfaSix\Alfakit\Resources\Pages\ListRecords;
    use AlfaSix\Alfakit\Resources\Resource;
    use AlfaSix\Alfakit\Schemas\Components\Section;
    use AlfaSix\Alfakit\Schemas\Components\Utilities\Set;
    use AlfaSix\Alfakit\Schemas\Components\Wizard;
    use AlfaSix\Alfakit\Schemas\Components\Wizard\Step;
    use AlfaSix\Alfakit\Schemas\Schema;
    use AlfaSix\Alfakit\Tables\Columns\TextColumn;
    use AlfaSix\Alfakit\Tables\Columns\TextInputColumn;
    use AlfaSix\Alfakit\Tables\Columns\ToggleColumn;
    use AlfaSix\Alfakit\Tables\Table;
    use AlfaSix\Alfakit\Widgets\StatsOverviewWidget;
    use AlfaSix\Alfakit\Widgets\StatsOverviewWidget\Stat;
    use Closure;
    use Fx\Category;
    use Fx\Post;

    enum Priority: string
    {
        case Low = 'low';
        case High = 'high';
    }

    /** A custom page: header actions set per case, a reactive form, a wizard, exposed methods. */
    class ToolsPage extends Page
    {
        protected static ?string $slug = 'tools';

        protected static ?string $navigationLabel = 'Tools';

        /** @var (Closure(): array<Action>)|null */
        public static ?Closure $actions = null;

        public static bool $allowed = true;

        public static function canAccess(): bool
        {
            return static::$allowed;
        }

        protected function getHeaderActions(): array
        {
            return static::$actions === null ? [] : (static::$actions)();
        }

        public function form(Schema $schema): Schema
        {
            return $schema->components([
                TextInput::make('title')->required()->live()
                    ->afterStateUpdated(fn (Set $set, ?string $state) => $set('slug', str($state ?? '')->slug()->toString())),
                TextInput::make('slug')->suffixAction(
                    Action::make('generate')->icon('wand')->action(function (Set $set, \AlfaSix\Alfakit\Schemas\Components\Utilities\Get $get): void {
                        $set('slug', str((string) $get('title'))->slug()->append('-1')->toString());
                        Notification::make()->title('Slug generated')->send();
                    }),
                ),
                Select::make('category_id')->label('Category')->searchable()
                    ->getSearchResultsUsing(fn (string $search): array => Category::query()->where('name', 'like', "%{$search}%")->orderBy('id')->pluck('name', 'id')->all())
                    ->getOptionLabelUsing(fn ($value): ?string => Category::query()->find($value)?->name),
                Section::make('Later')->key('later')->deferLoading()->schema([TextInput::make('notes')]),
            ]);
        }

        public function wizardForm(Schema $schema): Schema
        {
            return $schema->components([
                Wizard::make([
                    Step::make('Account')->key('account')->schema([TextInput::make('email')->email()->required()]),
                    Step::make('Profile')->key('profile')->schema([TextInput::make('name')->required()]),
                ]),
            ]);
        }

        #[Expose]
        public function rename(int $post, string $title): array
        {
            $record = Post::query()->findOrFail($post);
            $record->update(['title' => $title]);
            Notification::make()->success()->title('Renamed')->send();
            $this->reloadProps('posts');

            return ['id' => $record->getKey(), 'title' => $record->title];
        }

        #[Expose(rules: ['name' => 'required|string|min:3', 'priority' => 'nullable|in:low,high'])]
        public function create(string $name, ?Priority $priority = null): array
        {
            return ['name' => $name, 'priority' => $priority?->value];
        }

        #[Expose(rateLimit: 1)]
        public function ping(): string
        {
            return 'pong';
        }

        #[Expose(authorize: 'never-allowed')]
        public function purge(): bool
        {
            return true;
        }

        #[Expose]
        public function leave(): \Illuminate\Http\RedirectResponse
        {
            return redirect()->to('/admin/posts');
        }

        #[Expose]
        public function stop(): void
        {
            Notification::make()->title('Halted')->warning()->send();

            throw new \AlfaSix\Alfakit\Actions\Exceptions\Halt;
        }

        public function secret(): string
        {
            return 'never';
        }
    }

    class StatsA extends StatsOverviewWidget
    {
        protected static bool $isLazy = false;

        protected static ?int $sort = 1;

        protected function getStats(): array
        {
            return [Stat::make('Posts', 1)];
        }
    }

    class StatsB extends StatsOverviewWidget
    {
        protected static bool $isLazy = false;

        protected static ?int $sort = 2;

        protected function getStats(): array
        {
            return [Stat::make('Tags', 2)];
        }
    }

    class Dashboard extends \AlfaSix\Alfakit\Pages\Dashboard
    {
        public function getWidgets(): array
        {
            return [StatsA::class, StatsB::class];
        }
    }

    class PostResource extends Resource
    {
        protected static ?string $model = Post::class;

        protected static ?string $recordTitleAttribute = 'title';

        protected static ?string $navigationIcon = 'file-text';

        /** @var (Closure(Table): Table)|null */
        public static ?Closure $tweakTable = null;

        public static function form(Schema $schema): Schema
        {
            return $schema->components([
                TextInput::make('title')->required()->maxLength(100),
                TextInput::make('body'),
            ]);
        }

        public static function table(Table $table): Table
        {
            $table = $table
                ->columns([
                    TextColumn::make('title')->searchable()->sortable(),
                    ToggleColumn::make('is_published'),
                    TextInputColumn::make('rating'),
                ])
                ->recordActions([EditAction::make(), DeleteAction::make()])
                ->bulkActions([DeleteBulkAction::make()]);

            return static::$tweakTable !== null ? (static::$tweakTable)($table) : $table;
        }

        public static function getPages(): array
        {
            return [
                'index' => ListPosts::route('/'),
                'create' => CreatePost::route('/create'),
                'edit' => EditPost::route('/{record}/edit'),
            ];
        }
    }

    /** A tenancy user: members of teams (team_user). */
    class TenantUser extends \Fx\User implements \AlfaSix\Alfakit\Contracts\HasTenants
    {
        public function teams(): \Illuminate\Database\Eloquent\Relations\BelongsToMany
        {
            return $this->belongsToMany(\Fx\Team::class, 'team_user', 'user_id', 'team_id');
        }

        public function getTenants(\AlfaSix\Alfakit\Panel $panel): array
        {
            return $this->teams()->orderBy('id')->get()->all();
        }

        public function canAccessTenant(\Illuminate\Database\Eloquent\Model $tenant): bool
        {
            return $this->teams()->whereKey($tenant->getKey())->exists();
        }
    }

    /** A user with app (TOTP + recovery codes) and email second factors. */
    class MfaUser extends \Fx\User implements \AlfaSix\Alfakit\Auth\MultiFactor\App\Contracts\HasAppAuthentication, \AlfaSix\Alfakit\Auth\MultiFactor\App\Contracts\HasAppAuthenticationRecovery, \AlfaSix\Alfakit\Auth\MultiFactor\Email\Contracts\HasEmailAuthentication
    {
        use \AlfaSix\Alfakit\Auth\MultiFactor\Concerns\InteractsWithAppAuthentication;
        use \AlfaSix\Alfakit\Auth\MultiFactor\Concerns\InteractsWithAppAuthenticationRecovery;
        use \AlfaSix\Alfakit\Auth\MultiFactor\Concerns\InteractsWithEmailAuthentication;
    }

    /** A user that must verify their email address. */
    class VerifiableUser extends \Fx\User implements \Illuminate\Contracts\Auth\MustVerifyEmail
    {
        use \Illuminate\Auth\MustVerifyEmail;
    }

    class RegisterTeam extends \AlfaSix\Alfakit\Tenancy\Pages\RegisterTenant
    {
        public static function getLabel(): string
        {
            return 'Create team';
        }

        public function form(Schema $schema): Schema
        {
            return $schema->components([TextInput::make('name')->required(), TextInput::make('slug')->required()]);
        }

        protected function handleRegistration(array $data): \Illuminate\Database\Eloquent\Model
        {
            return \Fx\Team::query()->create($data);
        }
    }

    class EditTeam extends \AlfaSix\Alfakit\Tenancy\Pages\EditTenantProfile
    {
        public static function getLabel(): string
        {
            return 'Team settings';
        }

        public function form(Schema $schema): Schema
        {
            return $schema->components([TextInput::make('name')->required()]);
        }
    }

    class PostImporter extends \AlfaSix\Alfakit\Actions\Imports\Importer
    {
        protected static ?string $model = Post::class;

        public static function getColumns(): array
        {
            return [
                \AlfaSix\Alfakit\Actions\Imports\ImportColumn::make('title')->requiredMapping()->rules(['required', 'max:100'])->example('Hello world'),
                \AlfaSix\Alfakit\Actions\Imports\ImportColumn::make('rating')->integer()->rules(['nullable', 'integer'])->examples(['1', '2']),
            ];
        }

        public function resolveRecord(): ?\Illuminate\Database\Eloquent\Model
        {
            return new Post;
        }
    }

    class PostExporter extends \AlfaSix\Alfakit\Actions\Exports\Exporter
    {
        protected static ?string $model = Post::class;

        public static function getColumns(): array
        {
            return [\AlfaSix\Alfakit\Actions\Exports\ExportColumn::make('id')->label('ID'), \AlfaSix\Alfakit\Actions\Exports\ExportColumn::make('title')];
        }
    }

    /** Posts of a team, for the tenancy panel (fx_posts gets a team_id column in those cases). */
    class TeamPost extends Post
    {
        public function team(): \Illuminate\Database\Eloquent\Relations\BelongsTo
        {
            return $this->belongsTo(\Fx\Team::class, 'team_id');
        }
    }

    class TeamPostResource extends Resource
    {
        protected static ?string $model = TeamPost::class;

        protected static ?string $recordTitleAttribute = 'title';

        protected static ?string $slug = 'posts';

        public static function table(Table $table): Table
        {
            return $table->columns([TextColumn::make('title')]);
        }

        public static function getPages(): array
        {
            return ['index' => ListTeamPosts::route('/'), 'edit' => EditTeamPost::route('/{record}/edit')];
        }
    }

    class ListTeamPosts extends ListRecords
    {
        protected static string $resource = TeamPostResource::class;
    }

    class EditTeamPost extends EditRecord
    {
        protected static string $resource = TeamPostResource::class;
    }

    class ListPosts extends ListRecords
    {
        protected static string $resource = PostResource::class;
    }

    class CreatePost extends CreateRecord
    {
        protected static string $resource = PostResource::class;
    }

    class EditPost extends EditRecord
    {
        protected static string $resource = PostResource::class;
    }
}

namespace {
    use AlfaSix\Alfakit\Panel;

    /** Request headers the renderers send: JSON endpoints (core http.ts) and Inertia visits (router.post). */
    const FXE_JSON = ['Accept' => 'application/json', 'X-Requested-With' => 'XMLHttpRequest'];
    const FXE_INERTIA = ['X-Inertia' => 'true', 'X-Inertia-Version' => '', 'X-Requested-With' => 'XMLHttpRequest', 'Accept' => 'text/html, application/xhtml+xml'];

    /** The `admin` panel every case starts from; $extra adds options. */
    function fxe_panel(?Closure $extra = null, string $id = 'admin', bool $default = true): Panel
    {
        $GLOBALS['fxe_referer'] = null;

        return fx_panel($id, static function (Panel $panel) use ($extra): Panel {
            $panel->login()->registration()->passwordReset()->profile()
                ->resources([FxEndpoints\PostResource::class])
                ->pages([FxEndpoints\Dashboard::class, FxEndpoints\ToolsPage::class])
                ->databaseNotifications();

            return $extra !== null ? $extra($panel) : $panel;
        }, $default);
    }

    /** Make $id the current panel outside a request (what SetUpPanel does per request), for code that mints tokens. */
    function fxe_current(string $id = 'admin'): void
    {
        alfakit()->setCurrentPanel(alfakit()->getPanel($id));
    }

    /** The context token a page sends with its props (`props.page.token`). */
    function fxe_token(FixtureApp $app, string $url): string
    {
        $response = $app->fxRequest('GET', $url);
        // back() of the next request returns here, as in a browser.
        $GLOBALS['fxe_referer'] = 'http://localhost'.$url;
        $token = $response->json('props.page.token');
        if (! is_string($token)) {
            throw new RuntimeException("No token on {$url} (status {$response->status()}): ".substr((string) $response->getContent(), 0, 500));
        }

        return $token;
    }

    /** A SchemaContext token minted by hand. */
    function fxe_mint(string $page, array $overrides = []): string
    {
        $c = [
            'panel' => 'admin', 'page' => $page, 'parameters' => [], 'component' => null,
            'user' => auth()->id() === null ? null : (string) auth()->id(), 'issued_at' => now()->getTimestamp(),
            ...$overrides,
        ];

        return Illuminate\Support\Facades\Crypt::encryptString(json_encode($c, JSON_THROW_ON_ERROR));
    }

    /**
     * Send a request and capture it. JSON bodies go as application/json (core http.ts);
     * with $files the body is multipart; GET bodies become the query string.
     *
     * @return array{request: array<string, mixed>, response: array<string, mixed>}
     */
    function fxe_send(FixtureApp $app, string $method, string $url, array $body = [], array $headers = FXE_JSON, array $files = []): array
    {
        $method = strtoupper($method);
        $server = [];
        foreach ($headers as $name => $value) {
            $key = strtoupper(str_replace('-', '_', $name));
            $server[in_array($key, ['CONTENT_TYPE', 'CONTENT_LENGTH'], true) ? $key : 'HTTP_'.$key] = $value;
        }
        $server['HTTP_REFERER'] ??= $GLOBALS['fxe_referer'] ?? 'http://localhost/admin';
        if ($method === 'GET' && $body !== []) {
            $url .= (str_contains($url, '?') ? '&' : '?').http_build_query($body);
            $response = $app->call('GET', $url, [], [], [], $server);
        } elseif ($files !== []) {
            $response = $app->call($method, $url, $body, [], $files, $server);
        } else {
            $server['CONTENT_TYPE'] = 'application/json';
            $response = $app->call($method, $url, [], [], [], $server, json_encode($body, JSON_THROW_ON_ERROR));
        }
        $capture = fx_capture($response);
        if ($response->baseResponse instanceof Symfony\Component\HttpFoundation\BinaryFileResponse) {
            ob_start();
            $response->baseResponse->sendContent();
            $capture['body'] = ob_get_clean();
        }
        // A redirect's body is Symfony's "Redirecting to" page: not part of the contract.
        if ($capture['status'] >= 300 && $capture['status'] < 400) {
            unset($capture['body']);
        }
        $session = [];
        foreach (app('session.store')->all() as $key => $value) {
            // Laravel's own keys; AuthenticateSession's password hashes (bcrypt, random salt).
            if (in_array($key, ['_token', '_previous', '_flash'], true) || str_starts_with($key, 'password_hash_') || array_key_exists($key, (array) ($capture['flash'] ?? []))) {
                continue;
            }
            if ($key === 'alfakit' && is_array($value)) {
                unset($value['password_hash']);
                if ($value === []) {
                    continue;
                }
            }
            $session[$key] = $value;
        }
        if ($session !== []) {
            $capture['session'] = $session;
        }
        $cookies = [];
        foreach ($response->baseResponse->headers->getCookies() as $cookie) {
            if (in_array($cookie->getName(), ['XSRF-TOKEN', 'laravel_session'], true)) {
                continue;
            }
            $cookies[$cookie->getName()] = ['value' => $cookie->getValue(), 'expires' => $cookie->getExpiresTime(), 'path' => $cookie->getPath(), 'httpOnly' => $cookie->isHttpOnly()];
        }
        if ($cookies !== []) {
            $capture['cookies'] = $cookies;
        }

        return [
            'request' => array_filter(['method' => $method, 'url' => $url, 'headers' => $headers, 'body' => $method === 'GET' ? null : ($files !== [] ? [...$body, ...array_map(static fn ($f) => '<file '.$f->getClientOriginalName().' '.$f->getSize().' bytes>', $files)] : $body)], static fn ($v) => $v !== null),
            'response' => $capture,
        ];
    }

    function fxe_post(int $id = 1, array $attributes = []): Fx\Post
    {
        return Fx\Post::query()->create(['title' => "Post {$id}", 'slug' => "post-{$id}", 'rating' => $id, ...$attributes]);
    }
}
