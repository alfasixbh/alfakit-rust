<?php

/*
 * Throwaway classes for the panel fixtures (namespace FxPanel). Loaded once by generate.php;
 * the same source is stored in every fixture file as "setup".
 */

namespace FxPanel;

use AlfaSix\Alfakit\Clusters\Cluster;
use AlfaSix\Alfakit\Contracts\Plugin;
use AlfaSix\Alfakit\Forms\Components\TextInput;
use AlfaSix\Alfakit\Navigation\NavigationItem;
use AlfaSix\Alfakit\Pages\Page;
use AlfaSix\Alfakit\Panel;
use AlfaSix\Alfakit\Resources\Pages\ListRecords;
use AlfaSix\Alfakit\Resources\Resource;
use AlfaSix\Alfakit\Schemas\Schema;
use AlfaSix\Alfakit\Tables\Columns\TextColumn;
use AlfaSix\Alfakit\Tables\Table;
use Fx\Category;
use Fx\Post;

class PostResource extends Resource
{
    protected static ?string $model = Post::class;

    protected static ?string $navigationIcon = 'file-text';

    protected static ?string $navigationGroup = 'Content';

    protected static ?int $navigationSort = 1;

    protected static ?string $recordTitleAttribute = 'title';

    public static function getNavigationBadge(): string|int|null
    {
        return Post::query()->count();
    }

    public static function getNavigationBadgeColor(): ?string
    {
        return 'warning';
    }

    public static function getNavigationBadgeTooltip(): ?string
    {
        return 'Posts in total';
    }

    public static function getGloballySearchableAttributes(): array
    {
        return ['title'];
    }

    public static function form(Schema $schema): Schema
    {
        return $schema->components([TextInput::make('title')->required()]);
    }

    public static function table(Table $table): Table
    {
        return $table->columns([TextColumn::make('title')]);
    }

    public static function getPages(): array
    {
        return ['index' => ListPosts::route('/')];
    }
}

class ListPosts extends ListRecords
{
    protected static string $resource = PostResource::class;
}

class CategoryResource extends Resource
{
    protected static ?string $model = Category::class;

    protected static ?string $navigationIcon = 'folder';

    protected static ?string $navigationGroup = 'Content';

    protected static ?int $navigationSort = 2;

    public static function form(Schema $schema): Schema
    {
        return $schema->components([TextInput::make('name')]);
    }

    public static function table(Table $table): Table
    {
        return $table->columns([TextColumn::make('name')]);
    }

    public static function getPages(): array
    {
        return ['index' => ListCategories::route('/')];
    }
}

class ListCategories extends ListRecords
{
    protected static string $resource = CategoryResource::class;
}

class ReportsPage extends Page
{
    protected static ?string $slug = 'reports';

    protected static ?string $title = 'Reports';

    protected static ?string $navigationIcon = 'chart-bar';

    protected static ?string $navigationGroup = 'Insights';

    protected static ?int $navigationSort = 1;

    public static function getNavigationBadge(): string|int|null
    {
        return 'new';
    }
}

class SalesReportPage extends Page
{
    protected static ?string $slug = 'reports/sales';

    protected static ?string $title = 'Sales';

    protected static ?string $navigationGroup = 'Insights';

    protected static ?string $navigationParentItem = 'Reports';
}

class HiddenPage extends Page
{
    protected static ?string $slug = 'hidden';

    protected static bool $shouldRegisterNavigation = false;
}

class SettingsCluster extends Cluster
{
    protected static ?string $navigationIcon = 'settings';

    protected static ?int $navigationSort = 9;
}

class GeneralSettingsPage extends Page
{
    protected static ?string $cluster = SettingsCluster::class;

    protected static ?string $slug = 'general';

    protected static ?string $title = 'General';
}

class GuestPage extends Page
{
    protected static ?string $slug = 'welcome';

    protected static bool $isGuestAccessible = true;
}

class DocsPlugin implements Plugin
{
    public function getId(): string
    {
        return 'docs';
    }

    public function register(Panel $panel): void
    {
        $panel->navigationItems([NavigationItem::make('Docs')->url('https://alfakit.dev')->icon('book')->group('Help')]);
    }

    public function boot(Panel $panel): void {}
}

/** The user model of tenancy cases (auth.providers.users.model is switched to it). */
class TenantUser extends \Fx\User implements \AlfaSix\Alfakit\Contracts\HasTenants
{
    public function teams(): \Illuminate\Database\Eloquent\Relations\BelongsToMany
    {
        return $this->belongsToMany(\Fx\Team::class, 'team_user', 'user_id', 'team_id');
    }

    public function getTenants(Panel $panel): \Illuminate\Support\Collection
    {
        return $this->teams()->get();
    }

    public function canAccessTenant(\Illuminate\Database\Eloquent\Model $tenant): bool
    {
        return $this->teams()->whereKey($tenant->getKey())->exists();
    }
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

class EditTeamProfile extends \AlfaSix\Alfakit\Tenancy\Pages\EditTenantProfile
{
    public static function getLabel(): string
    {
        return 'Team profile';
    }

    public function form(Schema $schema): Schema
    {
        return $schema->components([TextInput::make('name')->required()]);
    }
}

class StatsWidget extends \AlfaSix\Alfakit\Widgets\StatsOverviewWidget
{
    protected function getStats(): array
    {
        return [\AlfaSix\Alfakit\Widgets\StatsOverviewWidget\Stat::make('Posts', 3)];
    }
}

/** A user with a preferred locale (Laravel's HasLocalePreference), for the locale cases. */
class LocaleUser extends \Fx\User implements \Illuminate\Contracts\Translation\HasLocalePreference
{
    public function preferredLocale(): ?string
    {
        return $this->getAttribute('locale');
    }
}
