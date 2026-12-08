<?php
// Throwaway panel classes used by the action fixtures (included verbatim as "setup" in each file).
namespace FxActions;

use AlfaSix\Alfakit\Forms\Components\TextInput;
use AlfaSix\Alfakit\Pages\Page;
use AlfaSix\Alfakit\Resources\Pages\CreateRecord;
use AlfaSix\Alfakit\Resources\Pages\EditRecord;
use AlfaSix\Alfakit\Resources\Pages\ListRecords;
use AlfaSix\Alfakit\Resources\Pages\ViewRecord;
use AlfaSix\Alfakit\Resources\Resource;
use AlfaSix\Alfakit\Schemas\Schema;
use AlfaSix\Alfakit\Tables\Columns\TextColumn;
use AlfaSix\Alfakit\Tables\Table;

/** What the current case puts on the pages (closures returning actions). */
final class Slot
{
    public static ?\Closure $header = null;
    public static ?\Closure $record = null;
    public static ?\Closure $bulk = null;
    public static ?\Closure $toolbar = null;
    /** Relation manager tables: comments (HasMany), tags (BelongsToMany). */
    public static ?\Closure $commentsHeader = null;
    public static ?\Closure $commentsRecord = null;
    public static ?\Closure $commentsBulk = null;
    public static ?\Closure $tagsHeader = null;
    public static ?\Closure $tagsRecord = null;
    public static ?\Closure $tagsBulk = null;

    public static function reset(): void
    {
        self::$header = self::$record = self::$bulk = self::$toolbar = self::$commentsHeader = self::$commentsRecord = self::$commentsBulk = self::$tagsHeader = self::$tagsRecord = self::$tagsBulk = null;
    }
}

/** A custom page: header actions = Slot::$header. */
class ActionsPage extends Page
{
    protected static ?string $slug = 'actions';

    protected function getHeaderActions(): array
    {
        return Slot::$header ? (Slot::$header)() : [];
    }
}

class PostResource extends Resource
{
    protected static ?string $model = \Fx\Post::class;

    protected static ?string $recordTitleAttribute = 'title';

    public static function form(Schema $schema): Schema
    {
        return $schema->components([
            TextInput::make('title')->required()->maxLength(100),
            TextInput::make('slug'),
        ]);
    }

    public static function infolist(Schema $schema): Schema
    {
        return $schema->components([\AlfaSix\Alfakit\Infolists\Components\TextEntry::make('title')]);
    }

    public static function table(Table $table): Table
    {
        return $table
            ->columns([TextColumn::make('title')])
            ->recordActions(Slot::$record ? (Slot::$record)() : [])
            ->toolbarActions(Slot::$toolbar ? (Slot::$toolbar)() : [])
            ->bulkActions(Slot::$bulk ? (Slot::$bulk)() : []);
    }

    public static function getRelations(): array
    {
        return [CommentsRelationManager::class, TagsRelationManager::class];
    }

    public static function getPages(): array
    {
        return [
            'index' => ListPosts::route('/'),
            'create' => CreatePost::route('/create'),
            'view' => ViewPost::route('/{record}'),
            'edit' => EditPost::route('/{record}/edit'),
        ];
    }
}

class ListPosts extends ListRecords
{
    protected static string $resource = PostResource::class;

    protected function getHeaderActions(): array
    {
        return Slot::$header ? (Slot::$header)() : [];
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
        return Slot::$header ? (Slot::$header)() : [];
    }
}

class ViewPost extends ViewRecord
{
    protected static string $resource = PostResource::class;

    protected function getHeaderActions(): array
    {
        return Slot::$header ? (Slot::$header)() : [];
    }
}

class CommentsRelationManager extends \AlfaSix\Alfakit\Resources\RelationManagers\RelationManager
{
    protected static string $relationship = 'comments';

    protected static ?string $recordTitleAttribute = 'body';

    public function form(Schema $schema): Schema
    {
        return $schema->components([TextInput::make('body')->required()]);
    }

    public function table(Table $table): Table
    {
        return $table
            ->columns([TextColumn::make('body')])
            ->headerActions(Slot::$commentsHeader ? (Slot::$commentsHeader)() : [])
            ->recordActions(Slot::$commentsRecord ? (Slot::$commentsRecord)() : [])
            ->bulkActions(Slot::$commentsBulk ? (Slot::$commentsBulk)() : []);
    }
}

class TagsRelationManager extends \AlfaSix\Alfakit\Resources\RelationManagers\RelationManager
{
    protected static string $relationship = 'tags';

    protected static ?string $recordTitleAttribute = 'name';

    public function form(Schema $schema): Schema
    {
        return $schema->components([TextInput::make('name')->required()]);
    }

    public function table(Table $table): Table
    {
        return $table
            ->columns([TextColumn::make('name')])
            ->headerActions(Slot::$tagsHeader ? (Slot::$tagsHeader)() : [])
            ->recordActions(Slot::$tagsRecord ? (Slot::$tagsRecord)() : [])
            ->bulkActions(Slot::$tagsBulk ? (Slot::$tagsBulk)() : []);
    }
}

/** For ImpersonateAction: users listed with Slot::$record actions. */
class UserResource extends Resource
{
    protected static ?string $model = AdminUser::class;

    protected static ?string $slug = 'users';

    public static function table(Table $table): Table
    {
        return $table->columns([TextColumn::make('name')])->recordActions(Slot::$record ? (Slot::$record)() : []);
    }

    public static function getPages(): array
    {
        return ['index' => ListUsers::route('/')];
    }
}

class ListUsers extends ListRecords
{
    protected static string $resource = UserResource::class;
}

class PostExporter extends \AlfaSix\Alfakit\Actions\Exports\Exporter
{
    protected static ?string $model = \Fx\Post::class;

    public static function getColumns(): array
    {
        return [
            \AlfaSix\Alfakit\Actions\Exports\ExportColumn::make('id')->label('ID'),
            \AlfaSix\Alfakit\Actions\Exports\ExportColumn::make('title'),
            \AlfaSix\Alfakit\Actions\Exports\ExportColumn::make('slug')->enabledByDefault(false),
        ];
    }
}

class PostImporter extends \AlfaSix\Alfakit\Actions\Imports\Importer
{
    protected static ?string $model = \Fx\Post::class;

    public static function getColumns(): array
    {
        return [
            \AlfaSix\Alfakit\Actions\Imports\ImportColumn::make('title')->requiredMapping()->rules(['required', 'max:100'])->example('Hello world'),
            \AlfaSix\Alfakit\Actions\Imports\ImportColumn::make('slug')->guess(['permalink'])->example('hello-world'),
        ];
    }

    public function resolveRecord(): ?\Illuminate\Database\Eloquent\Model
    {
        return new \Fx\Post;
    }
}

/** For HistoryAction: a post with record versions. */
class VersionedPost extends \Fx\Post
{
    use \AlfaSix\Alfakit\Versions\HasRecordVersions;
}

/** For ImpersonateAction: a user who may impersonate others. */
class AdminUser extends \Fx\User implements \AlfaSix\Alfakit\Contracts\CanImpersonate
{
    public function canImpersonate(): bool
    {
        return true;
    }
}
