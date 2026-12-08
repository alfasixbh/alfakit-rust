<?php

declare(strict_types=1);

/*
 * Golden-fixture cases. Each case's `php` is a PHP expression evaluated (after the import
 * prelude in generate.php) and stored verbatim in the fixture. Optional keys:
 *   record    PHP expression creating the record (bound with Schema::record(), operation edit)
 *   operation create|edit|view (default create, or edit when a record is given)
 *   state     array passed to Schema::fill($state) instead of fill() (defaults / record)
 *   setup     PHP statements run before the builder (e.g. selecting a panel)
 *   context   prose describing the context (added automatically for record/state)
 * The fixture JSON is the component's entry in `Schema::toSchema()` (the root schema's
 * serialisation), i.e. exactly what reaches the renderer in `components[]`.
 */

$post = <<<'PHP'
Post::query()->create([
    'author_id' => User::query()->create(['name' => 'Ada Lovelace', 'email' => 'ada@example.com', 'password' => 'secret'])->id,
    'category_id' => Category::query()->create(['name' => 'News', 'slug' => 'news'])->id,
    'title' => 'Hello world', 'slug' => 'hello-world', 'content' => "# Title\n\nSome **bold** text.",
    'is_published' => true, 'published_at' => '2026-01-10 09:30:00', 'rating' => 4,
    'meta' => ['seo' => 'yes', 'lang' => 'en'], 'images' => ['posts/a.png', 'posts/b.png'],
    'tags_list' => ['php', 'rust'], 'status' => 'published',
])
PHP;

$c = static fn (string $name, string $php, array $extra = []): array => ['name' => $name, 'php' => trim($php)] + $extra;

return [

    // =====================================================================  base classes
    '_Component' => ['class' => 'AlfaSix\\Alfakit\\Schemas\\Components\\Component', 'note' => 'Abstract base of every component; options shown on Group (a plain container) and Text (a leaf).', 'cases' => [
        $c('group_bare', "Group::make([TextInput::make('a')])"),
        $c('group_all_base_options', <<<'PHP'
Group::make([TextInput::make('a'), TextInput::make('b')])
    ->label('Group label')->key('my-group')->id('group-id')
    ->columns(['default' => 1, 'md' => 2, 'xl' => 3])
    ->columnSpan(['default' => 'full', 'lg' => 2])->columnStart(['lg' => 2])->columnOrder(['default' => 2, 'lg' => 1])
    ->grow(false)->extraAttributes(['class' => 'my-class', 'data-x' => '1'])->meta(['foo' => 'bar'])
    ->dense()->gap(false)->disabled()->inlineLabel()
PHP),
        $c('group_columns_int', "Group::make([TextInput::make('a')])->columns(3)->columnSpan(2)"),
        $c('group_column_span_full', "Group::make([TextInput::make('a')])->columnSpanFull()"),
        $c('field_label', "TextInput::make('title')->label('Custom label')"),
        $c('field_hidden_label', "TextInput::make('title')->label('Custom label')->hiddenLabel()"),
        $c('group_components_method', "Group::make()->components([TextInput::make('a')])"),
        $c('root_heading_level', "Group::make([Section::make('Inner')->schema([TextInput::make('a')])])->rootHeadingLevel(4)"),
        $c('text_hidden_label_and_type_override', "Text::make('Hello')->label('L')->hiddenLabel()->type('CustomText')"),
        $c('hidden_component_is_omitted', "Text::make('Hidden')->hidden()", ['note' => 'hidden components are dropped from Schema::toSchema(); json is null']),
        $c('visible_on_edit_hidden_on_create', "Text::make('Edit only')->visibleOn('edit')", ['note' => 'operation is create, so it is dropped']),
        $c('hidden_on_create_shown_on_edit', "Text::make('Edit only')->hiddenOn('create')", ['operation' => 'edit']),
        $c('disabled_on_edit', "TextInput::make('title')->disabledOn('edit')", ['operation' => 'edit']),
        $c('closures_against_record', <<<'PHP'
Text::make(fn (?Post $record): string => 'Editing '.$record?->title)
    ->label(fn (string $operation): string => ucfirst($operation).' label')
    ->hidden(fn (?Post $record): bool => $record === null)
    ->extraAttributes(fn (Post $record): array => ['data-id' => $record->getKey()])
PHP, ['record' => $post]),
        $c('expose_context', <<<'PHP'
Text::make('Context')->exposeContext(record: ['title', 'status', 'author.name'], data: fn (?Post $record): array => ['words' => str_word_count((string) $record?->content)])
PHP, ['record' => $post]),
        $c('defer_loading', "Section::make('Lazy')->schema([TextInput::make('a')])->deferLoading()", ['note' => 'outside a deferred-loading render the children are sent normally (deferred placeholders only render during a page render with DeferredLoading active)']),
        $c('defer_loading_placeholder', "Section::make('Lazy')->schema([TextInput::make('a'), Group::make([TextInput::make('b')])->statePath('nested')])->deferLoading()", ['deferred' => true, 'note' => 'rendered inside DeferredLoading::withPlaceholders(): the first page render; children arrive in a follow-up schema request']),
    ]],

    '_Field' => ['class' => 'AlfaSix\\Alfakit\\Forms\\Components\\Field', 'note' => 'Abstract base of every form field; options shown on TextInput.', 'cases' => [
        $c('bare', "TextInput::make('title')"),
        $c('nested_name', "TextInput::make('author.name')"),
        $c('state_path_override', "TextInput::make('title')->statePath('data.title')"),
        $c('all_field_options', <<<'PHP'
TextInput::make('title')->label('Post title')->required()->readOnly()->autofocus()
    ->placeholder('Type a title')->helperText('Shown under the field')
    ->hint('Hint text')->hintIcon('heroicon-o-information-circle')->hintColor('warning')
    ->inlineLabel()->extraInputAttributes(['data-input' => 'x'])->extraFieldWrapperAttributes(['class' => 'wrapper'])
    ->allowHtmlValidationMessages()
PHP),
        $c('live_default', "TextInput::make('title')->live()"),
        $c('live_on_blur', "TextInput::make('title')->live(onBlur: true)"),
        $c('live_debounce', "TextInput::make('title')->live(debounce: 750)"),
        $c('after_state_updated_makes_live', "TextInput::make('title')->afterStateUpdated(fn () => null)"),
        $c('validation_rules_only_server_side', "TextInput::make('title')->rules(['alpha', 'max:10'])->unique()->nullable()->regex('/x/')", ['note' => 'validation rules are not serialised (only `required` is)']),
        $c('required_closure', "TextInput::make('title')->required(fn (string \$operation): bool => \$operation === 'create')"),
        $c('required_not_marked', "TextInput::make('title')->required()->markAsRequired(false)", ['note' => 'markAsRequired() defaults to true; false hides the asterisk but keeps the rule']),
        $c('content_slots', <<<'PHP'
TextInput::make('title')
    ->aboveLabel('Above label')->beforeLabel(Text::make('Before'))->afterLabel([Icon::make('heroicon-o-star'), 'text'], Alignment::End)
    ->belowLabel(new HtmlString('<em>below</em>'))->aboveContent('Above content')->beforeContent('Before content')
    ->afterContent('After content')->belowContent('Below content', 'center')
    ->aboveErrorMessage('Above error')->belowErrorMessage('Below error')
PHP),
        $c('field_actions', <<<'PHP'
TextInput::make('url')
    ->prefixAction(Action::make('open')->icon('heroicon-o-arrow-top-right-on-square'))
    ->suffixActions([Action::make('copy')->icon('heroicon-o-clipboard')->label('Copy')])
    ->hintAction(Action::make('help')->label('Help')->url('https://example.com/help'))
PHP),
        $c('closures_against_record_and_state', <<<'PHP'
TextInput::make('title')
    ->label(fn (?Post $record): string => 'Title of #'.$record?->getKey())
    ->helperText(fn ($state): string => 'Current: '.$state)
    ->placeholder(fn (Get $get): string => 'Slug is '.$get('slug'))
    ->disabled(fn (Post $record): bool => $record->is_published)
    ->hint(fn (string $operation): string => $operation)
PHP, ['record' => $post, 'extra' => "TextInput::make('slug')"]),
        $c('default_value_and_dehydration', "TextInput::make('title')->default('Untitled')->dehydrated(false)->formatStateUsing(fn (\$state) => strtoupper((string) \$state))", ['note' => 'defaults/formatters affect state (see payload.state), not the component JSON']),
    ]],

    // =====================================================================  fields
    'TextInput' => ['cases' => [
        $c('bare', "TextInput::make('title')"),
        $c('all_options', <<<'PHP'
TextInput::make('title')->minLength(3)->maxLength(120)->autocomplete('off')->autocapitalize('words')
    ->prefix('https://')->prefixIcon('heroicon-o-globe-alt')->prefixIconColor('primary')
    ->suffix('.com')->suffixIcon('heroicon-o-check')->suffixIconColor('success')
    ->datalist(['alpha', 'beta'])->mask('99-99')->inputMode('text')
    ->copyable(copyMessage: 'Copied!', copyMessageDuration: 1500)
PHP),
        $c('numeric', "TextInput::make('price')->numeric()->minValue(0)->maxValue(1000.5)->step(0.5)"),
        $c('integer', "TextInput::make('qty')->integer()"),
        $c('email', "TextInput::make('email')->email()"),
        $c('tel', "TextInput::make('phone')->tel()->telRegex('/^[0-9]+$/')"),
        $c('url', "TextInput::make('website')->url()"),
        $c('password_revealable', "TextInput::make('password')->password()->revealable()->autocomplete('new-password')"),
        $c('length', "TextInput::make('code')->length(6)"),
        $c('autocomplete_false', "TextInput::make('x')->autocomplete(false)"),
        $c('masked_numeric', "TextInput::make('amount')->numeric()->mask('9,999.99')"),
        $c('copyable_without_message', "TextInput::make('token')->copyable()"),
        $c('translatable', "TextInput::make('title')->translatable(locales: ['en', 'ar'])->requiredLocales(['en'])"),
        $c('translatable_with_record_state', "TextInput::make('title')->translatable(locales: ['en', 'fr'])", ['state' => ['title' => ['en' => 'Hello', 'fr' => 'Bonjour']]]),
        $c('closures', "TextInput::make('title')->maxLength(fn (?Post \$record): int => \$record ? 50 : 100)->prefix(fn (Get \$get): string => (string) \$get('slug'))", ['record' => $post, 'extra' => "TextInput::make('slug')"]),
        $c('trim_and_strip_characters', "TextInput::make('amount')->trim()->stripCharacters([','])", ['note' => 'server-side state normalisation only']),
    ]],

    'Textarea' => ['cases' => [
        $c('bare', "Textarea::make('content')"),
        $c('all_options', "Textarea::make('content')->rows(6)->cols(40)->minLength(10)->maxLength(500)->autosize()->disableGrammarly()->placeholder('Write...')"),
        $c('length', "Textarea::make('content')->length(20)"),
        $c('translatable', "Textarea::make('content')->translatable(locales: ['en', 'ar'])"),
        $c('with_record', "Textarea::make('content')->rows(fn (?Post \$record): int => \$record ? 10 : 3)", ['record' => $post]),
    ]],

    'Checkbox' => ['cases' => [
        $c('bare', "Checkbox::make('is_published')"),
        $c('inline_accepted', "Checkbox::make('terms')->inline()->accepted()->required()"),
        $c('inline_false', "Checkbox::make('terms')->inline(false)"),
        $c('fix_indistinct_state', "Checkbox::make('is_published')->fixIndistinctState()"),
        $c('with_record', "Checkbox::make('is_published')->label(fn (Post \$record): string => \$record->is_published ? 'Published' : 'Draft')", ['record' => $post]),
    ]],

    'Toggle' => ['cases' => [
        $c('bare', "Toggle::make('is_published')"),
        $c('all_options', "Toggle::make('is_published')->inline(false)->onIcon('heroicon-o-check')->offIcon('heroicon-o-x-mark')->onColor('success')->offColor('danger')->declined()"),
        $c('with_record', "Toggle::make('is_published')->onColor(fn (Post \$record): string => \$record->is_published ? 'success' : 'gray')", ['record' => $post]),
    ]],

    'CheckboxList' => ['cases' => [
        $c('bare', "CheckboxList::make('tags')"),
        $c('options', "CheckboxList::make('tags')->options(['php' => 'PHP', 'rust' => 'Rust', 'go' => 'Go'])"),
        $c('all_options', <<<'PHP'
CheckboxList::make('tags')->options(['php' => 'PHP', 'rust' => 'Rust', 'go' => '<b>Go</b>'])
    ->descriptions(['php' => 'Web', 'rust' => 'Systems'])->disableOptionWhen(fn (string $value): bool => $value === 'go')
    ->searchable()->noSearchResultsMessage('Nothing')->searchPrompt('Search...')->searchDebounce(300)
    ->bulkToggleable()->columns(2)->gridDirection('row')->allowHtml()
PHP),
        $c('inline', "CheckboxList::make('tags')->options(['a' => 'A', 'b' => 'B'])->inline()"),
        $c('grid_columns', "CheckboxList::make('tags')->options(['a' => 'A'])->gridColumns(3)"),
        $c('custom_bulk_actions', <<<'PHP'
CheckboxList::make('tags')->options(['a' => 'A', 'b' => 'B'])->bulkToggleable()
    ->selectAllAction(fn (Action $action): Action => $action->label('Everything'))
    ->deselectAllAction(fn (Action $action): Action => $action->label('Nothing'))
PHP),
        $c('relationship', "CheckboxList::make('tags')->relationship('tags', 'name')->getOptionLabelFromRecordUsing(fn (Tag \$record): string => '#'.\$record->name)->getOptionDescriptionFromRecordUsing(fn (Tag \$record): string => 'Tag '.\$record->id)", ['record' => $post, 'after' => "\$record->tags()->attach(Tag::query()->create(['name' => 'Laravel'])); Tag::query()->create(['name' => 'Rust']);"]),
        $c('enum_like_options_closure', "CheckboxList::make('tags')->options(fn (?Post \$record): array => ['x' => 'For '.\$record?->title])", ['record' => $post]),
        $c('timezones_subset', "CheckboxList::make('tz')->timezones(['Europe/London', 'Asia/Bahrain'])"),
    ]],

    'Radio' => ['cases' => [
        $c('bare', "Radio::make('status')"),
        $c('options_with_descriptions_icons_colors', <<<'PHP'
Radio::make('status')->options(['draft' => 'Draft', 'published' => 'Published', 'archived' => 'Archived'])
    ->descriptions(['draft' => 'Not visible'])->icons(['draft' => 'heroicon-o-pencil'])->colors(['published' => 'success'])
    ->disableOptionWhen(fn (string $value): bool => $value === 'archived')->inline()
PHP),
        $c('boolean', "Radio::make('is_published')->boolean()"),
        $c('boolean_labels', "Radio::make('is_published')->boolean('Yes please', 'No thanks')"),
        $c('with_record', "Radio::make('status')->options(['draft' => 'Draft', 'published' => 'Published'])", ['record' => $post]),
    ]],

    'Select' => ['cases' => [
        $c('bare', "Select::make('status')"),
        $c('options', "Select::make('status')->options(['draft' => 'Draft', 'published' => 'Published'])"),
        $c('grouped_options', "Select::make('status')->options(['Open' => ['draft' => 'Draft', 'review' => 'In review'], 'Closed' => ['published' => 'Published']])"),
        $c('all_options', <<<'PHP'
Select::make('status')->options(['draft' => 'Draft', 'published' => 'Published', 'archived' => 'Archived'])
    ->searchable()->native(false)->selectablePlaceholder(false)->placeholder('Pick one')
    ->searchDebounce(500)->noSearchResultsMessage('No match')->searchPrompt('Type to search')
    ->loadingMessage('Loading...')->noOptionsMessage('Empty')->searchingMessage('Searching...')
    ->allowHtml()->wrapOptionLabels(false)->prefix('Status')->suffixIcon('heroicon-o-flag')
    ->disableOptionWhen(['archived'])->descriptions(['draft' => 'Hidden'])->icons(['draft' => 'heroicon-o-pencil'])->colors(['published' => 'success'])
PHP),
        $c('multiple', "Select::make('tags_list')->multiple()->options(['php' => 'PHP', 'rust' => 'Rust'])->minItems(1)->maxItems(2)->reorderable()"),
        $c('native', "Select::make('status')->native()->options(['a' => 'A'])"),
        $c('boolean', "Select::make('is_published')->boolean()"),
        $c('relationship_preload', "Select::make('category_id')->relationship('category', 'name')->preload()", ['record' => $post, 'setup' => "Category::query()->create(['name' => 'Tech', 'slug' => 'tech']);"]),
        $c('relationship_searchable_remote', "Select::make('author_id')->relationship('author', 'name')->searchable()", ['record' => $post, 'note' => 'searchable relationship without preload: options come from the schema options endpoint; selectedLabels carries the current label']),
        $c('relationship_searchable_preload', "Select::make('category_id')->relationship('category', 'name')->searchable()->preload()->getOptionLabelFromRecordUsing(fn (Category \$record): string => strtoupper(\$record->name))", ['record' => $post]),
        $c('multiple_searchable_labels', "Select::make('tags_list')->multiple()->searchable()->getSearchResultsUsing(fn (string \$search): array => [])->getOptionLabelsUsing(fn (array \$values): array => array_combine(\$values, array_map('strtoupper', \$values)))", ['state' => ['tags_list' => ['php', 'rust']]]),
        $c('relationship_multiple', "Select::make('tags')->relationship('tags', 'name')->multiple()->preload()", ['record' => $post, 'after' => "\$record->tags()->attach(Tag::query()->create(['name' => 'Laravel'])); Tag::query()->create(['name' => 'Rust']);"]),
        $c('get_search_results_using', <<<'PHP'
Select::make('author_id')->searchable()
    ->getSearchResultsUsing(fn (string $search): array => ['1' => 'Result for '.$search])
    ->getOptionLabelUsing(fn ($value): string => 'User #'.$value)
PHP, ['state' => ['author_id' => 7]]),
        $c('create_and_edit_option_forms', <<<'PHP'
Select::make('category_id')->relationship('category', 'name')
    ->createOptionForm([TextInput::make('name')->required(), TextInput::make('slug')])
    ->editOptionForm([TextInput::make('name')])->createOptionModalHeading('New category')->editOptionModalHeading('Edit category')
    ->createOptionAction(fn (Action $action): Action => $action->label('New')->icon('heroicon-o-plus-circle'))
    ->editOptionAction(fn (Action $action): Action => $action->tooltip('Change'))
PHP, ['record' => $post]),
        $c('options_closure_dependent_on_get', "Select::make('sub')->options(fn (Get \$get): array => \$get('kind') === 'a' ? ['a1' => 'A one'] : ['b1' => 'B one'])", ['state' => ['kind' => 'a'], 'extra' => "TextInput::make('kind')->live()"]),
        $c('languages', "Select::make('locale')->languages(['en', 'ar', 'fr'])"),
        $c('currencies', "Select::make('currency')->currencies(['USD', 'EUR', 'BHD'])"),
        $c('options_limit_and_html_sibling', "Select::make('status')->options(['a' => 'A', 'b' => 'B', 'c' => 'C'])->optionsLimit(2)->searchable()", ['note' => 'optionsLimit caps search results on the server only']),
        $c('enum_options', "Select::make('position')->options(Alignment::class)"),
    ]],

    'ModalTableSelect' => ['cases' => [
        $c('bare_relationship', "ModalTableSelect::make('author_id')->relationship('author', 'name')->tableConfiguration(fn (Table \$table): Table => \$table->columns([TextColumn::make('name')]))", ['record' => $post]),
        $c('multiple_all_options', <<<'PHP'
ModalTableSelect::make('post_ids')->multiple()->minItems(1)->maxItems(2)->recordTitleAttribute('title')
    ->modalHeading('Pick posts')->selectActionLabel('Choose posts')
    ->tableConfiguration(fn (Table $table): Table => $table->query(Post::query())->columns([TextColumn::make('title')]))
PHP, ['state' => ['post_ids' => []]]),
        $c('multiple_with_selection', "ModalTableSelect::make('post_ids')->multiple()->recordTitleAttribute('title')->getOptionLabelsUsing(fn (array \$values): array => array_combine(\$values, array_map(fn (\$v): string => 'Post #'.\$v, \$values)))->tableConfiguration(fn (Table \$table): Table => \$table->query(Post::query())->columns([TextColumn::make('title')]))", ['state' => ['post_ids' => [1, 2]]]),
        $c('single_record_title_attribute', "ModalTableSelect::make('post_id')->recordTitleAttribute('title')->tableConfiguration(fn (Table \$table): Table => \$table->query(Post::query())->columns([TextColumn::make('title')]))", ['setup' => "Post::query()->create(['title' => 'First post', 'slug' => 'first']);", 'state' => ['post_id' => 1]]),
        $c('custom_select_action', <<<'PHP'
ModalTableSelect::make('author_id')->relationship('author', 'name')
    ->selectAction(fn (Action $action): Action => $action->label('Browse')->icon('heroicon-o-magnifying-glass'))
    ->tableConfiguration(fn (Table $table): Table => $table->columns([TextColumn::make('name')]))
PHP, ['record' => $post]),
    ]],

    'Hidden' => ['cases' => [
        $c('bare', "Hidden::make('token')"),
        $c('default', "Hidden::make('token')->default('abc')"),
    ]],

    'ColorPicker' => ['cases' => [
        $c('bare', "ColorPicker::make('color')"),
        $c('hsl', "ColorPicker::make('color')->hsl()"),
        $c('rgb', "ColorPicker::make('color')->rgb()"),
        $c('rgba', "ColorPicker::make('color')->rgba()"),
        $c('format_closure', "ColorPicker::make('color')->format(fn (): string => 'rgb')"),
    ]],

    'CodeEditor' => ['cases' => [
        $c('bare', "CodeEditor::make('code')"),
        $c('all_options', "CodeEditor::make('code')->language(Language::JavaScript)->lineNumbers(false)->wrap()->tabSize(2)->minHeight(100)->maxHeight(400)->maxLength(5000)"),
        $c('language_string', "CodeEditor::make('code')->language('php')"),
    ]],

    'DatePicker' => ['cases' => [
        $c('bare', "DatePicker::make('published_at')"),
        $c('all_options', <<<'PHP'
DatePicker::make('published_at')->format('Y-m-d')->displayFormat('d/m/Y')->minDate('2026-01-01')->maxDate(Carbon::parse('2026-12-31'))
    ->disabledDates(['2026-01-05', '2026-01-06'])->native(false)->timezone('Asia/Bahrain')->firstDayOfWeek(6)
    ->defaultFocusedDate('2026-03-01')->closeOnDateSelection()->locale('ar')->datalist(['2026-01-01'])
    ->prefix('On')->suffixIcon('heroicon-o-calendar')
PHP),
        $c('week_starts_on_monday', "DatePicker::make('d')->weekStartsOnMonday()"),
        $c('week_starts_on_sunday', "DatePicker::make('d')->weekStartsOnSunday()"),
        $c('with_record', "DatePicker::make('published_at')->minDate(fn (Post \$record) => \$record->published_at)", ['record' => $post]),
    ]],

    'DateTimePicker' => ['cases' => [
        $c('bare', "DateTimePicker::make('published_at')"),
        $c('seconds_and_steps', "DateTimePicker::make('published_at')->seconds()->hoursStep(2)->minutesStep(15)->secondsStep(10)->native(false)"),
        $c('without_seconds_with_timezone', "DateTimePicker::make('published_at')->seconds(false)->timezone('America/New_York')->displayFormat('M j, Y H:i')"),
        $c('with_record', "DateTimePicker::make('published_at')", ['record' => $post]),
        $c('bounds_and_locale', "DateTimePicker::make('published_at')->minDate('2026-01-01 08:00')->maxDate('2026-12-31 18:00')->disabledDates(['2026-01-05'])->defaultFocusedDate('2026-02-01')->locale('fr')->datalist(['2026-01-01 09:00'])"),
    ]],

    'TimePicker' => ['cases' => [
        $c('bare', "TimePicker::make('starts_at')"),
        $c('seconds', "TimePicker::make('starts_at')->seconds()->minutesStep(5)"),
        $c('format', "TimePicker::make('starts_at')->format('H:i')->seconds(false)"),
        $c('bounds_and_steps', "TimePicker::make('starts_at')->displayFormat('g:i A')->minDate('09:00')->maxDate('17:30')->hoursStep(1)->secondsStep(15)->seconds()->locale('de')->datalist(['09:00', '12:00'])->defaultFocusedDate('10:00')->disabledDates(['2026-01-05'])"),
    ]],

    'FileUpload' => ['cases' => [
        $c('bare', "FileUpload::make('attachment')"),
        $c('image_all_options', <<<'PHP'
FileUpload::make('images')->image()->multiple()->maxFiles(5)->minFiles(1)->maxSize(2048)->minSize(10)
    ->acceptedFileTypes(['image/png', 'image/jpeg'])->downloadable()->openable()->reorderable()->previewable(false)
    ->deletable(false)->pasteable(false)->appendFiles(false)->panelLayout('grid')->panelAspectRatio('16:9')
    ->imagePreviewHeight('200px')->imageCropAspectRatio('1:1')->imageResizeMode('cover')
    ->imageResizeTargetWidth(800)->imageResizeTargetHeight(600)->uploadingMessage('Uploading...')
    ->imageEditor()->imageEditorAspectRatios(['16:9', '4:3', null])->imageDimensions(minWidth: 100, maxWidth: 4000)
    ->maxParallelUploads(2)->removeUploadedFileButtonPosition('right')->uploadProgressIndicatorPosition('left')->uploadButtonPosition('center')
    ->disk('public')->directory('posts')->visibility('public')
PHP),
        $c('avatar', "FileUpload::make('avatar_url')->avatar()"),
        $c('mime_type_map', "FileUpload::make('doc')->acceptedFileTypes(['application/x-custom'])->mimeTypeMap(['cst' => 'application/x-custom'])"),
        $c('with_stored_files', "FileUpload::make('images')->multiple()->disk('public')", ['record' => $post, 'note' => 'stored paths that do not exist on the disk are reported as missing']),
        $c('stored_file_with_name_map', "FileUpload::make('attachment')->disk('public')->storeFileNamesIn('attachment_name')", ['state' => ['attachment' => 'docs/report.pdf', 'attachment_name' => 'Quarterly report.pdf'], 'extra' => "Hidden::make('attachment_name')"]),
        $c('image_editor_options', "FileUpload::make('photo')->image()->imageEditor()->imageEditorMode(2)->imageEditorEmptyFillColor('#000000')->imageEditorViewportWidth(1920)->imageEditorViewportHeight(1080)->circleCropper()->imageEditorAspectRatioOptions(['1:1'])"),
        $c('stored_file_on_disk', "FileUpload::make('attachment')->disk('public')->downloadable()->openable()->getOpenableFileUrlUsing(fn (string \$file): string => 'https://cdn.example.com/open/'.\$file)->getDownloadableFileUrlUsing(fn (string \$file): string => 'https://cdn.example.com/download/'.\$file)", ['setup' => "Storage::disk('public')->put('docs/real.pdf', str_repeat('x', 2048));", 'state' => ['attachment' => 'docs/real.pdf'], 'note' => 'the file exists on the disk: size is read from it; custom open/download URLs differ from url so they are sent']),
        $c('temporary_upload_key', "FileUpload::make('attachment')", ['state' => ['attachment' => 'tmp:01HZZZZZZZZZZZZZZZZZZZZZZZ.pdf'], 'note' => 'a temporary-upload key (tmp: prefix) sent back by a live refresh before saving']),
        $c('positions', "FileUpload::make('attachment')->loadingIndicatorPosition('right')->removeUploadedFileButtonPosition('left')->uploadButtonPosition('center')"),
        $c('stored_file_without_information', "FileUpload::make('attachment')->disk('local')->directory('docs')->visibility('private')->fetchFileInformation(false)", ['setup' => "Storage::disk('local')->put('docs/real.pdf', 'x');", 'state' => ['attachment' => 'docs/real.pdf']]),
        $c('image_aspect_ratio', "FileUpload::make('photo')->image()->imageAspectRatio(['16:9', '4:3'])"),
        $c('automatic_resize', "FileUpload::make('photo')->image()->automaticallyResizeImagesToWidth(1024)->automaticallyResizeImagesToHeight(768)->automaticallyResizeImagesMode('contain')->automaticallyCropImagesToAspectRatio('4:3')"),
    ]],

    'IconPicker' => ['cases' => [
        $c('bare', "IconPicker::make('icon')"),
        $c('all_options', "IconPicker::make('icon')->sets(['heroicons'])->searchable(false)->gridColumns(6)->previewSize('lg')->allowCustomSvg()->perPage(48)->allowedIcons(['heroicon-o-star', 'heroicon-o-heart'])"),
        $c('with_selected_state', "IconPicker::make('icon')", ['state' => ['icon' => 'heroicon-o-star']]),
    ]],

    'KeyValue' => ['cases' => [
        $c('bare', "KeyValue::make('meta')"),
        $c('all_options', <<<'PHP'
KeyValue::make('meta')->keyLabel('Name')->valueLabel('Content')->keyPlaceholder('key')->valuePlaceholder('value')
    ->addActionLabel('Add row')->addable(false)->deletable(false)->reorderable()->editableKeys(false)->editableValues(false)
PHP),
        $c('with_record', "KeyValue::make('meta')", ['record' => $post]),
        $c('custom_item_actions', "KeyValue::make('meta')->addAction(fn (Action \$action): Action => \$action->label('New'))->deleteAction(fn (Action \$action): Action => \$action->icon('heroicon-o-trash'))->reorderable()->reorderAction(fn (Action \$action): Action => \$action->label('Drag'))"),
    ]],

    'MoneyInput' => ['cases' => [
        $c('bare', "MoneyInput::make('price')"),
        $c('all_options', "MoneyInput::make('price')->currency('BHD')->minValue(0)->maxValue(999.999)->minorUnits()->prefixIcon('heroicon-o-banknotes')->suffix('per unit')"),
        $c('zero_decimal_currency', "MoneyInput::make('price')->currency('JPY')"),
        $c('currency_closure', "MoneyInput::make('price')->currency(fn (Get \$get): string => (string) \$get('currency'))", ['state' => ['currency' => 'EUR', 'price' => 12.5], 'extra' => "Select::make('currency')->options(['EUR' => 'EUR'])"]),
    ]],

    'OneTimeCodeInput' => ['cases' => [
        $c('bare', "OneTimeCodeInput::make('code')"),
        $c('length_submit', "OneTimeCodeInput::make('code')->length(4)->submitOnCompletion()"),
    ]],

    'Slider' => ['cases' => [
        $c('bare', "Slider::make('rating')"),
        $c('all_options', <<<'PHP'
Slider::make('rating')->range(0, 10)->step(0.5)->decimalPlaces(1)->tooltips()->fillTrack()
    ->pips(PipsMode::Steps, density: 5)->rangePadding([1, 1])->rtl()->behavior([Behavior::Tap, Behavior::Drag])
    ->vertical(isTopToBottom: true)
PHP),
        $c('multiple_range', "Slider::make('price_range')->multiple()->minValue(0)->maxValue(100)->minDifference(10)->maxDifference(50)->tooltips([true, false])->fillTrack([false, true, false])", ['state' => ['price_range' => [20, 60]]]),
        $c('pips_values', "Slider::make('r')->range(0, 100)->pips(PipsMode::Values)->pipsValues([0, 25, 50, 75, 100])->pipsDensity(4)"),
        $c('pips_count_stepped', "Slider::make('r')->range(0, 100)->step(10)->pips(PipsMode::Count)->pipsValues(5)->steppedPips()"),
        $c('pips_positions_filter', "Slider::make('r')->range(0, 100)->pips(PipsMode::Positions)->pipsValues([0, 50, 100])->pipsFilter(fn (\$value): int => \$value === 50 ? 2 : 1)"),
        $c('non_linear', "Slider::make('r')->range(0, 1000)->nonLinearPoints(['50%' => 100])->behavior(Behavior::Snap)->rtl(false)"),
    ]],

    'TagsInput' => ['cases' => [
        $c('bare', "TagsInput::make('tags_list')"),
        $c('all_options', "TagsInput::make('tags_list')->suggestions(['php', 'rust', 'go'])->splitKeys(['Tab', ','])->color('success')->reorderable()->tagPrefix('#')->tagSuffix('!')->separator(',')->trim()->nestedRecursiveRules(['min:2'])"),
        $c('with_record', "TagsInput::make('tags_list')->suggestions(fn (?Post \$record): array => [\$record?->slug])", ['record' => $post]),
    ]],

    'ToggleButtons' => ['cases' => [
        $c('bare', "ToggleButtons::make('status')"),
        $c('all_options', <<<'PHP'
ToggleButtons::make('status')->options(['draft' => 'Draft', 'published' => 'Published', 'archived' => 'Archived'])
    ->colors(['draft' => 'gray', 'published' => 'success'])->icons(['draft' => 'heroicon-o-pencil', 'published' => 'heroicon-o-check'])
    ->tooltips(['draft' => 'Not visible'])->disableOptionWhen(['archived'])->size(Size::Small)->fullWidth()->hiddenButtonLabels()
PHP),
        $c('grouped', "ToggleButtons::make('status')->options(['a' => 'A', 'b' => 'B'])->grouped()"),
        $c('inline_multiple', "ToggleButtons::make('tags_list')->options(['a' => 'A', 'b' => 'B'])->inline()->multiple()"),
        $c('boolean', "ToggleButtons::make('is_published')->boolean()"),
        $c('boolean_labels_grid', "ToggleButtons::make('is_published')->boolean('On', 'Off')->columns(2)->gridDirection('column')"),
    ]],

    'Repeater' => ['cases' => [
        $c('bare_no_items', "Repeater::make('items')->schema([TextInput::make('name')])"),
        $c('default_items', "Repeater::make('items')->schema([TextInput::make('name')->required(), TextInput::make('qty')->numeric()])->defaultItems(2)"),
        $c('with_state', "Repeater::make('items')->schema([TextInput::make('name')])->itemLabel(fn (array \$state): ?string => \$state['name'] ?? null)", ['state' => ['items' => [['name' => 'First'], ['name' => 'Second']]]]),
        $c('all_options', <<<'PHP'
Repeater::make('items')->schema([TextInput::make('name')])->columns(2)
    ->addActionLabel('Add line')->addable(false)->deletable(false)->reorderable(false)->cloneable()
    ->collapsible()->collapsed()->minItems(1)->maxItems(5)->grid(3)->itemNumbers()
    ->addActionAlignment(Alignment::End)->reorderableWithButtons()->reorderableWithDragAndDrop(false)
PHP, ['state' => ['items' => [['name' => 'One']]]]),
        $c('table_layout', <<<'PHP'
Repeater::make('items')->schema([TextInput::make('name')->required(), TextInput::make('qty')])
    ->table([TableColumn::make('Name')->markAsRequired()->width('60%'), TableColumn::make('Qty')->alignment(Alignment::End)->hiddenHeaderLabel()->wrapHeader()])->compact()
PHP, ['state' => ['items' => [['name' => 'Pen', 'qty' => 2]]]]),
        $c('simple', "Repeater::make('emails')->simple(TextInput::make('email')->email())", ['state' => ['emails' => ['a@example.com']]]),
        $c('custom_item_actions', <<<'PHP'
Repeater::make('items')->schema([TextInput::make('name')])
    ->addAction(fn (Action $action): Action => $action->label('Add another'))
    ->deleteAction(fn (Action $action): Action => $action->requiresConfirmation())
    ->moveUpAction(fn (Action $action): Action => $action->icon('heroicon-o-arrow-up'))
    ->moveDownAction(fn (Action $action): Action => $action->icon('heroicon-o-arrow-down'))
    ->reorderAction(fn (Action $action): Action => $action->label('Drag'))
    ->extraItemActions([Action::make('duplicateName')->icon('heroicon-o-document-duplicate')])
PHP, ['state' => ['items' => [['name' => 'One'], ['name' => 'Two']]]]),
        $c('customised_toggle_actions', <<<'PHP'
Repeater::make('items')->schema([TextInput::make('name')])->cloneable()->collapsible()
    ->cloneAction(fn (Action $action): Action => $action->label('Copy'))->collapseAction(fn (Action $action): Action => $action->label('Fold'))
    ->expandAction(fn (Action $action): Action => $action->label('Unfold'))->collapseAllAction(fn (Action $action): Action => $action->label('Fold all'))
    ->expandAllAction(fn (Action $action): Action => $action->label('Unfold all'))
PHP, ['state' => ['items' => [['name' => 'One']]]]),
        $c('virtualize', "Repeater::make('items')->schema([TextInput::make('name')])->virtualize()->virtualizeThreshold(1)->virtualizeEstimateSize(80)", ['state' => ['items' => [['name' => 'One'], ['name' => 'Two']]]]),
        $c('relationship', "Repeater::make('comments')->relationship()->schema([TextInput::make('author_name'), Textarea::make('body')])->orderColumn('sort')", ['record' => $post, 'after' => "Comment::query()->create(['post_id' => \$record->id, 'author_name' => 'Bob', 'body' => 'Nice', 'sort' => 2]); Comment::query()->create(['post_id' => \$record->id, 'author_name' => 'Ann', 'body' => 'First', 'sort' => 1]);"]),
        $c('defer_loading', "Repeater::make('items')->schema([TextInput::make('name')])->deferLoading()"),
        $c('defer_loading_placeholder', "Repeater::make('items')->schema([TextInput::make('name')])->deferLoading()", ['deferred' => true, 'state' => ['items' => [['name' => 'One']]]]),
    ]],

    'Builder' => ['cases' => [
        $c('bare', "Builder::make('content')->blocks([Block::make('heading')->schema([TextInput::make('text')])])"),
        $c('with_items', <<<'PHP'
Builder::make('content')->blocks([
    Block::make('heading')->label('Heading')->icon('heroicon-o-bars-3')->schema([TextInput::make('text')->required()]),
    Block::make('paragraph')->schema([Textarea::make('body')])->columns(2)->maxItems(3),
])
PHP, ['state' => ['content' => [['type' => 'heading', 'data' => ['text' => 'Hi']], ['type' => 'paragraph', 'data' => ['body' => 'Text']]]]]),
        $c('all_options', <<<'PHP'
Builder::make('content')->blocks([Block::make('heading')->schema([TextInput::make('text')])])
    ->blockNumbers(false)->blockIcons()->blockLabels(false)->blockActionsMenu()->blockPickerColumns(3)->blockPickerWidth(Width::Large)
    ->searchable()->blockSearchDebounce(200)->searchPrompt('Find a block')->noSearchResultsMessage('None')
    ->addActionLabel('Add block')->collapsible()->cloneable()->minItems(1)->maxItems(10)
PHP),
        $c('default_items_and_search', "Builder::make('content')->blocks([Block::make('heading')->schema([TextInput::make('text')])])->defaultItems(1)->searchable()->searchDebounce(400)"),
        $c('customised_item_actions', <<<'PHP'
Builder::make('content')->blocks([Block::make('heading')->schema([TextInput::make('text')])])->cloneable()->collapsible()
    ->cloneAction(fn (Action $action): Action => $action->label('Copy'))->collapseAction(fn (Action $action): Action => $action->label('Fold'))
    ->expandAction(fn (Action $action): Action => $action->label('Unfold'))->collapseAllAction(fn (Action $action): Action => $action->label('Fold all'))
    ->expandAllAction(fn (Action $action): Action => $action->label('Unfold all'))->extraItemActions([Action::make('preview')->icon('heroicon-o-eye')])
PHP, ['state' => ['content' => [['type' => 'heading', 'data' => ['text' => 'Hi']]]]]),
        $c('defer_loading_placeholder', "Builder::make('content')->blocks([Block::make('heading')->schema([TextInput::make('text')])])->deferLoading()", ['deferred' => true]),
        $c('block_previews', <<<'PHP'
Builder::make('content')->blocks([Block::make('heading')->schema([TextInput::make('text')])->previewComponent('HeadingPreview')])->blockPreviews(areInteractive: true)
PHP, ['state' => ['content' => [['type' => 'heading', 'data' => ['text' => 'Hi']]]]]),
    ]],

    'Block' => ['note' => 'A Block only serialises through its Builder (blocks[] and items[]); json is the Builder\'s output.', 'cases' => [
        $c('bare', "Builder::make('content')->blocks([Block::make('heading')])"),
        $c('all_options', <<<'PHP'
Builder::make('content')->blocks([
    Block::make('heading')->label(fn (?array $state): string => $state === null ? 'Heading' : 'Heading: '.($state['text'] ?? ''))
        ->icon('heroicon-o-h1')->description('A section title')->group('Text')->maxItems(2)
        ->summary(fn (array $state): string => (string) ($state['text'] ?? ''))->columns(2)
        ->schema([TextInput::make('text'), Select::make('level')->options(['h2' => 'H2', 'h3' => 'H3'])->default('h2')]),
])
PHP, ['state' => ['content' => [['type' => 'heading', 'data' => ['text' => 'Intro', 'level' => 'h2']]]]]),
        $c('preview_html', "Builder::make('content')->blockPreviews()->blocks([Block::make('heading')->schema([TextInput::make('text')])->preview(fn (array \$data): HtmlString => new HtmlString('<h2>'.e(\$data['text'] ?? '').'</h2>'))])", ['state' => ['content' => [['type' => 'heading', 'data' => ['text' => 'Hello']]]]]),
        $c('preview_component', "Builder::make('content')->blockPreviews()->blocks([Block::make('quote')->schema([TextInput::make('text')])->previewComponent('QuotePreview')])", ['state' => ['content' => [['type' => 'quote', 'data' => ['text' => 'q']]]]]),
    ]],

    'RichEditor' => ['cases' => [
        $c('bare', "RichEditor::make('content')"),
        $c('all_options', <<<'PHP'
RichEditor::make('content')->toolbarButtons([['bold', 'italic'], ['h2', 'h3'], ['textColor', 'link', 'grid']])->disableToolbarButtons(['italic'])
    ->fileAttachmentsDisk('public')->fileAttachmentsDirectory('attachments')->fileAttachmentsAcceptedFileTypes(['image/png'])->fileAttachmentsMaxSize(1024)
    ->textColors(['brand' => '#ff6600'])->customTextColors()->linkProtocols(['https', 'mailto'])->minHeight(200)->maxHeight(600)
    ->stickyToolbar()->floatingToolbars(['paragraph' => ['bold', 'italic']])->resizableImages()
PHP),
        $c('toolbar_button_groups', "RichEditor::make('content')->toolbarButtons([['bold', ToolbarButtonGroup::make('Format', ['h1', 'h2', 'strike'])->icon('heading')->textualButtons()], ['link']])->floatingToolbars(['paragraph' => ['bold', ToolbarButtonGroup::make('Script', ['subscript', 'superscript'])]])"),
        $c('disable_all_toolbar_buttons', "RichEditor::make('content')->disableAllToolbarButtons()"),
        $c('merge_tags', "RichEditor::make('content')->mergeTags(['name', 'email'])->mergeTagLabels(['name' => 'Full name'])->activePanel('mergeTags')"),
        $c('editor_layout', "RichEditor::make('content')->customBlocksGrid()->minimalCustomBlockControls()->searchableCustomBlocks()->stickyPanels()->stickyOffset('4rem')"),
        $c('translatable', "RichEditor::make('content')->translatable(locales: ['en', 'ar'])"),
        $c('custom_blocks_mentions_plugins', "RichEditor::make('content')->toolbarButtons(['bold', 'customBlocks', 'highlightColor', 'shout'])->customBlocks(['Marketing' => [HeroBlock::class]])->mentions([MentionProvider::make('@')->items(['1' => 'Jane', '2' => 'John'])])->plugins([HighlightPlugin::make()])"),
        $c('with_record', "RichEditor::make('content')", ['record' => $post]),
    ]],

    'MarkdownEditor' => ['cases' => [
        $c('bare', "MarkdownEditor::make('content')"),
        $c('with_record_html', "MarkdownEditor::make('content')", ['record' => $post]),
        $c('disabled_buttons_colors_merge_tags', "MarkdownEditor::make('content')->toolbarButtons(['bold', 'italic', 'textColor'])->disableToolbarButtons(['italic'])->textColors(['brand' => '#ff6600'])->mergeTags(['name'])->mergeTagLabels(['name' => 'Full name'])"),
        $c('toolbar', "MarkdownEditor::make('content')->toolbarButtons(['bold', 'link', 'codeBlock', 'textColor'])->minHeight(150)->maxHeight(500)->linkProtocols(['https'])"),
        $c('translatable_with_state', "MarkdownEditor::make('content')->translatable(locales: ['en', 'fr'])", ['state' => ['content' => ['en' => '**Hi**', 'fr' => '']]]),
    ]],

    'MorphToSelect' => ['note' => 'Serialises as a Fieldset (or Group when not contained) holding a type select and a key select; MorphToSelect\\Type is covered here.', 'cases' => [
        $c('bare', "MorphToSelect::make('notable')->types([Type::make(Post::class)->titleAttribute('title'), Type::make(Product::class)->titleAttribute('name')])", ['setup' => 'Tables::create();']),
        $c('all_options_with_record', <<<'PHP'
MorphToSelect::make('notable')->types([
    Type::make(Post::class)->titleAttribute('title')->label('Article'),
    Type::make(Product::class)->getOptionLabelFromRecordUsing(fn (Product $record): string => "#{$record->id} {$record->name}"),
])->searchable()->preload()->native(false)->required()->optionsLimit(20)->label('Attached to')
    ->modifyTypeSelectUsing(fn (Select $select): Select => $select->label('Kind'))->modifyKeySelectUsing(fn (Select $select): Select => $select->placeholder('Pick a record'))
PHP, ['setup' => "Tables::create(); Product::query()->create(['name' => 'Pen']); Post::query()->create(['title' => 'Another', 'slug' => 'another']);", 'record' => "Note::query()->create(['body' => 'n', 'notable_type' => Post::class, 'notable_id' => Post::query()->create(['title' => 'Hello', 'slug' => 'hello'])->id])"]),
        $c('not_contained_toggle_buttons', "MorphToSelect::make('notable')->types([Type::make(Post::class)->titleAttribute('title')])->contained(false)->typeSelectToggleButtons()", ['setup' => 'Tables::create();']),
    ]],

    // =====================================================================  layout
    'Section' => ['cases' => [
        $c('bare', "Section::make('Details')->schema([TextInput::make('title')])"),
        $c('no_heading', "Section::make()->schema([TextInput::make('title')])"),
        $c('all_options', <<<'PHP'
Section::make('Details')->description('About the post')->icon('heroicon-o-document')->iconPosition(IconPosition::After)
    ->collapsible()->collapsed()->persistCollapsed()->compact()->aside()->secondary()->headingLevel(3)
    ->afterHeader([Text::make('Draft')->badge()])->headerActions([Action::make('reset')->label('Reset')])
    ->footerActions([Action::make('save')->label('Save')])->footerActionsAlignment(Alignment::End)->footer('Footer text')
    ->columns(2)->schema([TextInput::make('title'), TextInput::make('slug')])
PHP),
        $c('relationship', "Section::make('Author')->relationship('author')->schema([TextInput::make('name'), TextInput::make('email')])", ['record' => $post]),
        $c('state_path', "Section::make('Meta')->statePath('meta')->schema([TextInput::make('seo')])", ['record' => $post]),
        $c('closures', "Section::make(fn (?Post \$record): string => 'Editing '.\$record?->title)->description(fn (string \$operation): string => \$operation)->collapsed(fn (Post \$record): bool => \$record->is_published)->schema([TextInput::make('title')])", ['record' => $post]),
        $c('defer_loading_placeholder', "Section::make('Lazy')->deferLoading()->schema([TextInput::make('a')])", ['deferred' => true]),
        $c('html_heading', "Section::make(new HtmlString('<b>Bold</b>'))->schema([TextInput::make('title')])"),
    ]],

    'Fieldset' => ['cases' => [
        $c('bare', "Fieldset::make('Address')->schema([TextInput::make('street')])"),
        $c('not_contained_columns', "Fieldset::make('Address')->contained(false)->columns(3)->schema([TextInput::make('street'), TextInput::make('city')])"),
        $c('defer_loading_placeholder', "Fieldset::make('Address')->deferLoading()->schema([TextInput::make('street')])", ['deferred' => true]),
        $c('relationship', "Fieldset::make('Category')->relationship('category')->schema([TextInput::make('name')])", ['record' => $post]),
    ]],

    'Grid' => ['cases' => [
        $c('bare', "Grid::make()->schema([TextInput::make('a'), TextInput::make('b')])"),
        $c('int_columns', "Grid::make(3)->schema([TextInput::make('a')])"),
        $c('responsive_columns', "Grid::make(['default' => 1, 'sm' => 2, 'xl' => 4])->schema([TextInput::make('a')->columnSpan(2)])"),
        $c('defer_loading_placeholder', "Grid::make(2)->deferLoading()->schema([TextInput::make('a')])", ['deferred' => true]),
        $c('dense_no_gap', "Grid::make(2)->dense()->gap(false)->schema([TextInput::make('a')])"),
    ]],

    'Group' => ['cases' => [
        $c('bare', "Group::make([TextInput::make('a')])"),
        $c('relationship', "Group::make([TextInput::make('name')])->relationship('author')", ['record' => $post]),
        $c('state_path', "Group::make([TextInput::make('seo')])->statePath('meta')", ['record' => $post]),
        $c('defer_loading_placeholder', "Group::make([TextInput::make('a')])->deferLoading()", ['deferred' => true]),
        $c('closure_schema', "Group::make(fn (?Post \$record): array => [TextInput::make(\$record ? 'title' : 'slug')])", ['record' => $post]),
    ]],

    'Flex' => ['cases' => [
        $c('bare', "Flex::make([TextInput::make('a'), TextInput::make('b')])"),
        $c('all_options', "Flex::make([Section::make('Main')->schema([TextInput::make('a')]), Section::make('Side')->schema([TextInput::make('b')])->grow(false)])->from('md')->verticallyAlignCenter()->alignBetween()"),
        $c('alignment_enums', "Flex::make([TextInput::make('a')])->alignment(Alignment::End)->verticalAlignment(VerticalAlignment::End)"),
        $c('align_left_right', "Flex::make([TextInput::make('a')])->alignLeft()"),
    ]],

    'Split' => ['cases' => [
        $c('bare', "Split::make([TextInput::make('a'), TextInput::make('b')])"),
        $c('from', "Split::make([TextInput::make('a')])->from('lg')->alignCenter()->verticallyAlignEnd()"),
    ]],

    'FusedGroup' => ['cases' => [
        $c('bare', "FusedGroup::make([Select::make('code')->options(['+973' => '+973']), TextInput::make('number')])"),
        $c('columns_label', "FusedGroup::make([Select::make('code')->options(['+973' => '+973'])->columnSpan(1), TextInput::make('number')->columnSpan(3)])->label('Phone')->columns(4)"),
    ]],

    'Tabs' => ['cases' => [
        $c('bare', "Tabs::make()->tabs([Tab::make('General')->schema([TextInput::make('title')]), Tab::make('SEO')->schema([TextInput::make('slug')])])"),
        $c('all_options', <<<'PHP'
Tabs::make('Settings')->tabs([Tab::make('General')->schema([TextInput::make('title')]), Tab::make('SEO')->schema([TextInput::make('slug')])])
    ->activeTab(2)->contained()->vertical()->scrollable(false)->persistTab(storage: 'session')
PHP),
        $c('query_string', "Tabs::make('Settings')->persistTabInQueryString('settings-tab')->tabs([Tab::make('General')->schema([TextInput::make('title')]), Tab::make('Search engine')->schema([TextInput::make('slug')])])"),
        $c('defer_loading', "Tabs::make()->deferLoading()->tabs([Tab::make('A')->schema([TextInput::make('a')])])"),
        $c('defer_loading_placeholder', "Tabs::make()->deferLoading()->tabs([Tab::make('A')->schema([TextInput::make('a')])])", ['deferred' => true]),
    ]],

    'Tab' => ['note' => 'A Tab serialises inside Tabs; json is the Tabs output.', 'cases' => [
        $c('bare', "Tabs::make()->tabs([Tab::make('General')->schema([TextInput::make('title')])])"),
        $c('all_options', <<<'PHP'
Tabs::make()->persistTabInQueryString()->tabs([
    Tab::make('Comments')->icon('heroicon-o-chat-bubble-left')->iconPosition(IconPosition::After)
        ->badge(5)->badgeColor('danger')->badgeTooltip('Unread')->columns(2)->schema([TextInput::make('a')]),
    Tab::make('Author')->relationship('author')->schema([TextInput::make('name')]),
])
PHP, ['record' => $post]),
        $c('deferred_tab_placeholder', "Tabs::make()->tabs([Tab::make('A')->schema([TextInput::make('a')]), Tab::make('B')->deferLoading()->schema([TextInput::make('b')])])", ['deferred' => true]),
        $c('deferred_badge_placeholder', "Tabs::make()->tabs([Tab::make('Tags')->badge(3)->deferBadge()->schema([TextInput::make('a')])])", ['deferred' => true]),
        $c('badge_closure', "Tabs::make()->tabs([Tab::make('Tags')->badge(fn (Post \$record): int => count(\$record->tags_list ?? []))->schema([TextInput::make('a')])])", ['record' => $post]),
    ]],

    'Wizard' => ['cases' => [
        $c('bare', "Wizard::make([Step::make('Account')->schema([TextInput::make('email')]), Step::make('Profile')->schema([TextInput::make('name')])])"),
        $c('all_options', <<<'PHP'
Wizard::make([Step::make('Account')->schema([TextInput::make('email')]), Step::make('Profile')->schema([TextInput::make('name')])])
    ->startOnStep(2)->skippable()->submitActionLabel('Create account')->nextActionLabel('Continue')->previousActionLabel('Go back')
    ->completedIcon('heroicon-o-check-badge')->persistStepInQueryString('wizard-step')
PHP),
        $c('submit_action_and_navigation_actions', <<<'PHP'
Wizard::make([Step::make('One')->schema([TextInput::make('a')])])
    ->submitAction(Action::make('submit')->label('Finish')->color('success'))
    ->nextAction(fn (Action $action): Action => $action->label('Onward')->icon('heroicon-o-arrow-right'))
    ->previousAction(fn (Action $action): Action => $action->color('gray'))
PHP),
        $c('steps_method_and_deferred', "Wizard::make()->steps([Step::make('One')->schema([TextInput::make('a')])])->deferLoading()", ['deferred' => true]),
        $c('submit_action_html', "Wizard::make([Step::make('One')->schema([TextInput::make('a')])])->submitAction(new HtmlString('<button type=\"submit\">Go</button>'))"),
    ]],

    'Step' => ['note' => 'A Step serialises inside Wizard; json is the Wizard output.', 'cases' => [
        $c('deferred_step_placeholder', "Wizard::make([Step::make('A')->schema([TextInput::make('a')]), Step::make('B')->deferLoading()->schema([TextInput::make('b')])])", ['deferred' => true]),
        $c('bare', "Wizard::make([Step::make('Account')->schema([TextInput::make('email')])])"),
        $c('all_options', "Wizard::make([Step::make('Account')->description('Your login')->icon('heroicon-o-user')->completedIcon('heroicon-o-check')->columns(2)->schema([TextInput::make('email'), TextInput::make('password')]), Step::make('Author')->relationship('author')->schema([TextInput::make('name')])])", ['record' => $post]),
    ]],

    'Callout' => ['cases' => [
        $c('bare', "Callout::make('Heads up')"),
        $c('statuses', "Group::make([Callout::make('Info')->info(), Callout::make('Ok')->success(), Callout::make('Careful')->warning(), Callout::make('Bad')->danger()])", ['note' => 'four callouts inside a Group']),
        $c('all_options', <<<'PHP'
Callout::make('Order locked')->description('Paid orders cannot change.')->icon('heroicon-o-lock-closed')->color('warning')
    ->iconColor('danger')->iconSize(Size::Large)->actions([Action::make('unlock')->label('Unlock')])->footerActionsAlignment(Alignment::End)
    ->controls([Text::make('v2')])->controlActions([Action::make('dismiss')->icon('heroicon-o-x-mark')])->footer('Contact support')
PHP),
        $c('status_string', "Callout::make('Hi')->status('info')"),
        $c('with_record', "Callout::make(fn (Post \$record): string => 'Post '.\$record->title)->description(fn (?Post \$record): ?string => \$record?->status)", ['record' => $post]),
    ]],

    'EmptyState' => ['cases' => [
        $c('bare', "EmptyState::make('No posts')"),
        $c('all_options', "EmptyState::make('No posts')->description('Create the first one.')->icon('heroicon-o-document')->color('primary')->contained(false)->actions([Action::make('create')->label('New post')])->footer('Or import some')"),
    ]],

    'Text' => ['cases' => [
        $c('bare', "Text::make('Hello')"),
        $c('all_options', "Text::make('Hello')->color('danger')->icon('heroicon-o-star')->size('sm')->weight('bold')->badge()->fontFamily('mono')->tooltip('A tip')->copyable(copyMessage: 'Copied', copyMessageDuration: 1000)"),
        $c('copyable_only', "Text::make('abc')->copyable()"),
        $c('with_record', "Text::make(fn (Post \$record): string => \$record->title)->color(fn (Post \$record): string => \$record->is_published ? 'success' : 'gray')", ['record' => $post]),
    ]],

    'Html' => ['cases' => [
        $c('bare', "Html::make('<p>Hello <strong>world</strong></p>')"),
        $c('sanitized_by_default', "Html::make('<p onclick=\"x()\">Hi</p><script>alert(1)</script>')"),
        $c('htmlable_not_sanitized', "Html::make(new HtmlString('<p onclick=\"x()\">Trusted</p>'))"),
        $c('sanitize_false', "Html::make('<p onclick=\"x()\">Raw</p>')->sanitize(false)"),
        $c('htmlable_sanitize_true', "Html::make(new HtmlString('<p onclick=\"x()\">Forced</p>'))->sanitize()"),
    ]],

    'Icon' => ['cases' => [
        $c('bare', "Icon::make('heroicon-o-star')"),
        $c('all_options', "Icon::make('heroicon-o-star')->color('warning')->size(Size::Large)->tooltip('Starred')"),
    ]],

    'Image' => ['cases' => [
        $c('bare', "Image::make('https://example.com/a.png', 'An image')"),
        $c('all_options', "Image::make('https://example.com/a.png', 'Alt')->imageWidth(200)->imageHeight('10rem')->alignCenter()->circular()->tooltip('Hello')"),
        $c('image_size', "Image::make('/logo.svg')->imageSize(48)->alignment(Alignment::End)"),
    ]],

    'Placeholder' => ['cases' => [
        $c('bare', "Placeholder::make('created_at')"),
        $c('all_options', "Placeholder::make('note')->label('Note')->content('Static text')->helperText('Helper')"),
        $c('with_record', "Placeholder::make('created')->content(fn (Post \$record): string => 'Created by '.\$record->author->name)", ['record' => $post]),
        $c('html_content', "Placeholder::make('x')->content(new HtmlString('<b>bold</b>'))"),
    ]],

    'UnorderedList' => ['cases' => [
        $c('bare', "UnorderedList::make([Text::make('One'), Text::make('Two')])"),
        $c('size', "UnorderedList::make([Text::make('One')])->size(Size::Small)"),
    ]],

    'Actions' => ['cases' => [
        $c('bare', "Actions::make([Action::make('publish')])"),
        $c('all_options', "Actions::make([Action::make('publish')->label('Publish')->color('success'), Action::make('archive')->hidden(), Action::make('delete')->color('danger')->requiresConfirmation()])->alignment(Alignment::End)->verticalAlignment(VerticalAlignment::Center)->fullWidth()"),
        $c('align_helpers', "Group::make([Actions::make([Action::make('a')])->alignStart(), Actions::make([Action::make('b')])->alignCenter(), Actions::make([Action::make('c')])->alignBetween(), Actions::make([Action::make('d')])->alignJustify()])"),
        $c('disabled_container', "Actions::make([Action::make('publish')])->disabled()"),
    ]],

    'View' => ['cases' => [
        $c('bare', "View::make('my-widget')"),
        $c('props', "View::make('my-widget')->props(['count' => 3, 'items' => ['a', 'b']])"),
        $c('props_closure', "View::make('my-widget')->props(fn (Post \$record): array => ['title' => \$record->title])", ['record' => $post]),
        $c('with_children', "View::make('my-wrapper')->schema([TextInput::make('a')])"),
    ]],

    'EmbeddedSchema' => ['cases' => [
        $c('bare', "EmbeddedSchema::make()"),
        $c('infolist', "EmbeddedSchema::make('infolist')"),
    ]],

    'EmbeddedTable' => ['cases' => [
        $c('bare', "EmbeddedTable::make()"),
    ]],

    'EmbeddedRelationManagers' => ['cases' => [
        $c('bare', "EmbeddedRelationManagers::make()"),
    ]],
];
