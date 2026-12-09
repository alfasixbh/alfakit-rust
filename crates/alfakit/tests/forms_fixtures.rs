//! Every case of the PHP form-field fixtures (`tests/fixtures/forms/*.json`) built with the
//! Rust API and compared as parsed JSON: the component's schema, the payload state, the
//! validation rules (Laravel notation) and the dehydrated state.
//!
//! A case must be mapped in `build()` or listed in `SKIPPED` with the reason.

mod support;

use alfakit::forms::*;
use alfakit::prelude::*;
use serde_json::{Value, json};

use support::Case;

/// The fixtures this file covers.
const FIXTURES: &[&str] = &[
    "_Field",
    "TextInput",
    "Textarea",
    "Checkbox",
    "Toggle",
    "Hidden",
    "Select",
    "Radio",
    "CheckboxList",
    "ToggleButtons",
    "DatePicker",
    "DateTimePicker",
    "TimePicker",
    "ColorPicker",
    "OneTimeCodeInput",
    "CodeEditor",
    "MoneyInput",
    "TagsInput",
    "KeyValue",
    "Slider",
    "IconPicker",
    "Repeater",
    "Builder",
    "Block",
    "FileUpload",
    "RichEditor",
    "MarkdownEditor",
];

/// Fixture values that encode behaviour PHP 0.2.15 (and this crate's 0.1.1) fixed: the
/// expected value is replaced until the fixtures are regenerated from PHP. `(case, JSON pointer
/// in the case, fixed value)`.
const FIXED_SINCE_0_1_1: &[(&str, &str, &str)] = &[
    // A string bound is sent in the field's own format (`DatePicker::formatBoundForDisplay()`).
    ("TimePicker/bounds_and_steps", "/json/minDate", "09:00:00"),
    ("TimePicker/bounds_and_steps", "/json/maxDate", "17:30:00"),
];

/// Cases not ported, and why.
const SKIPPED: &[(&str, &str)] = &[
    ("_Field/closures_against_record_and_state", "covered by forms_fields.rs (label/helper text computed from the record per request)"),
    ("_Field/validation_rules_only_server_side", "unique() is not ported (use named_rule with a database rule)"),
    ("_Field/content_slots", "slot items other than text need the layout area's Text/Icon/Html components"),
    ("_Field/field_actions", "action schemas belong to the actions area (Action::schema_for)"),
    ("Select/relationship_multiple", "BelongsToMany relationships are not in DataSource yet"),
    ("Select/create_and_edit_option_forms", "create/edit option modals need the actions area's modal forms"),
    ("Select/enum_options", "PHP enums: Rust uses explicit (value, label) options"),
    ("CheckboxList/relationship", "BelongsToMany relationships are not in DataSource yet"),
    ("CheckboxList/timezones_subset", "timezone offsets need a timezone database"),
    ("Repeater/custom_item_actions", "customised item actions are action schemas (actions area)"),
    ("Repeater/customised_toggle_actions", "customised item actions are action schemas (actions area)"),
    ("Repeater/relationship", "HasMany relationships are not in DataSource yet"),
    ("Repeater/defer_loading_placeholder", "deferLoading() needs the deferred schema endpoint (layout area)"),
    ("Builder/customised_item_actions", "customised item actions are action schemas (actions area)"),
    ("Builder/defer_loading_placeholder", "deferLoading() needs the deferred schema endpoint (layout area)"),
    ("FileUpload/with_stored_files", "stored file URLs and sizes come from the disk (load hook); covered in the browser test"),
    ("FileUpload/stored_file_with_name_map", "storeFileNamesIn() is not ported"),
    ("FileUpload/stored_file_on_disk", "stored file URLs and sizes come from the disk (load hook); covered in the browser test"),
    ("FileUpload/stored_file_without_information", "openable/downloadable URL callbacks are not ported; files load from the disk"),
    ("RichEditor/custom_blocks_mentions_plugins", "custom blocks, mentions and editor plugins are not ported"),
    ("KeyValue/custom_item_actions", "customised item actions are action schemas (actions area)"),
];

fn build(fixture: &str, case: &str) -> Option<Case> {
    let c = Case::new;

    Some(match (fixture, case) {
        // ------------------------------------------------------------ _Field
        ("_Field", "bare") => c(schema![TextInput::make("title")]),
        ("_Field", "nested_name") => c(schema![TextInput::make("author.name")]),
        ("_Field", "state_path_override") => c(schema![TextInput::make("title").state_path("data.title")]),
        ("_Field", "all_field_options") => c(schema![
            TextInput::make("title")
                .label("Post title")
                .required()
                .read_only()
                .autofocus()
                .placeholder("Type a title")
                .helper_text("Shown under the field")
                .hint("Hint text")
                .hint_icon("heroicon-o-information-circle")
                .hint_color("warning")
                .inline_label()
                .extra_input_attributes(json!({"data-input": "x"}))
                .extra_field_wrapper_attributes(json!({"class": "wrapper"}))
                .allow_html_validation_messages()
        ]),
        ("_Field", "live_default") => c(schema![TextInput::make("title").live()]),
        ("_Field", "live_on_blur") => c(schema![TextInput::make("title").live_on_blur()]),
        ("_Field", "live_debounce") => c(schema![TextInput::make("title").live_debounce(750)]),
        ("_Field", "after_state_updated_makes_live") => c(schema![TextInput::make("title").after_state_updated(|_| {})]),
        ("_Field", "required_closure") => c(schema![TextInput::make("title").required_when(|scope| scope.operation == Some(Operation::Create))]),
        ("_Field", "mark_as_required_without_rule") => c(schema![TextInput::make("title")]),
        ("_Field", "required_not_marked") => c(schema![TextInput::make("title").required().mark_as_required(false)]),
        ("_Field", "default_value_and_dehydration") => {
            c(schema![TextInput::make("title").default("Untitled").dehydrated(false).format_state_using(|state| json!(state.as_str().unwrap_or_default().to_uppercase()))])
        }

        // ------------------------------------------------------------ TextInput
        ("TextInput", "bare") => c(schema![TextInput::make("title")]),
        ("TextInput", "all_options") => c(schema![
            TextInput::make("title")
                .min_length(3)
                .max_length(120)
                .autocomplete("off")
                .autocapitalize("words")
                .prefix("https://")
                .prefix_icon("heroicon-o-globe-alt")
                .prefix_icon_color("primary")
                .suffix(".com")
                .suffix_icon("heroicon-o-check")
                .suffix_icon_color("success")
                .datalist(["alpha", "beta"])
                .mask("99-99")
                .input_mode("text")
                .copyable()
                .copy_message("Copied!")
                .copy_message_duration(1500)
        ]),
        ("TextInput", "numeric") => c(schema![TextInput::make("price").numeric().min_value(0).max_value(1000.5).step(0.5)]),
        ("TextInput", "integer") => c(schema![TextInput::make("qty").integer()]),
        ("TextInput", "email") => c(schema![TextInput::make("email").email()]),
        ("TextInput", "tel") => c(schema![TextInput::make("phone").tel().tel_regex("/^[0-9]+$/")]),
        ("TextInput", "url") => c(schema![TextInput::make("website").url()]),
        ("TextInput", "password_revealable") => c(schema![TextInput::make("password").password().revealable().autocomplete("new-password")]),
        ("TextInput", "length") => c(schema![TextInput::make("code").length(6)]),
        ("TextInput", "autocomplete_false") => c(schema![TextInput::make("x").autocomplete_off()]),
        ("TextInput", "masked_numeric") => c(schema![TextInput::make("amount").numeric().mask("9,999.99")]),
        ("TextInput", "copyable_without_message") => c(schema![TextInput::make("token").copyable()]),
        ("TextInput", "translatable") => c(schema![TextInput::make("title").translatable(["en", "ar"]).required_locales(["en"])]),
        ("TextInput", "translatable_with_record_state") => c(schema![TextInput::make("title").translatable(["en", "fr"])]),
        ("TextInput", "closures") => c(schema![TextInput::make("title").max_length(50).prefix("hello-world"), TextInput::make("slug")]),
        ("TextInput", "trim_and_strip_characters") => c(schema![TextInput::make("amount").trim().strip_characters([","])]),

        // ------------------------------------------------------------ Textarea
        ("Textarea", "bare") => c(schema![Textarea::make("content")]),
        ("Textarea", "all_options") => c(schema![Textarea::make("content").rows(6).cols(40).min_length(10).max_length(500).autosize().disable_grammarly().placeholder("Write...")]),
        ("Textarea", "length") => c(schema![Textarea::make("content").length(20)]),
        ("Textarea", "translatable") => c(schema![Textarea::make("content").translatable(["en", "ar"])]),
        ("Textarea", "with_record") => c(schema![Textarea::make("content").rows(10)]),

        // ------------------------------------------------------------ Checkbox / Toggle / Hidden
        ("Checkbox", "bare") => c(schema![Checkbox::make("is_published")]),
        ("Checkbox", "inline_accepted") => c(schema![Checkbox::make("terms").inline(true).accepted().required()]),
        ("Checkbox", "inline_false") => c(schema![Checkbox::make("terms").inline(false)]),
        ("Checkbox", "fix_indistinct_state") => c(schema![Checkbox::make("is_published").fix_indistinct_state()]),
        ("Checkbox", "with_record") => c(schema![Checkbox::make("is_published").label("Published")]),
        ("Toggle", "bare") => c(schema![Toggle::make("is_published")]),
        ("Toggle", "all_options") => {
            c(schema![Toggle::make("is_published").inline(false).on_icon("heroicon-o-check").off_icon("heroicon-o-x-mark").on_color("success").off_color("danger").declined()])
        }
        ("Toggle", "with_record") => c(schema![Toggle::make("is_published").on_color("success")]),
        ("Hidden", "bare") => c(schema![Hidden::make("token")]),
        ("Hidden", "default") => c(schema![Hidden::make("token").default("abc")]),

        // ------------------------------------------------------------ Select
        ("Select", "bare") => c(schema![Select::make("status")]),
        ("Select", "options") => c(schema![Select::make("status").options([("draft", "Draft"), ("published", "Published")])]),
        ("Select", "grouped_options") => c(schema![Select::make("status").option_groups([("Open", vec![("draft", "Draft"), ("review", "In review")]), ("Closed", vec![("published", "Published")]),])]),
        ("Select", "all_options") => c(schema![
            Select::make("status")
                .options([("draft", "Draft"), ("published", "Published"), ("archived", "Archived")])
                .searchable()
                .native(false)
                .selectable_placeholder(false)
                .placeholder("Pick one")
                .search_debounce(500)
                .no_search_results_message("No match")
                .search_prompt("Type to search")
                .loading_message("Loading...")
                .no_options_message("Empty")
                .searching_message("Searching...")
                .allow_html()
                .wrap_option_labels(false)
                .prefix("Status")
                .suffix_icon("heroicon-o-flag")
                .disable_options(["archived"])
                .descriptions([("draft", "Hidden")])
                .icons([("draft", "heroicon-o-pencil")])
                .colors([("published", "success")])
        ]),
        ("Select", "multiple") => c(schema![Select::make("tags_list").multiple().options([("php", "PHP"), ("rust", "Rust")]).min_items(1).max_items(2).reorderable()]),
        ("Select", "native") => c(schema![Select::make("status").native(true).options([("a", "A")])]),
        ("Select", "boolean") => c(schema![Select::make("is_published").boolean()]),
        ("Select", "relationship_preload") => c(schema![Select::make("category_id").relationship("category").preload().with_options(vec![(json!(2), "News".into()), (json!(1), "Tech".into())])])
            .state(json!({"category_id": 2}))
            .ignore_rules(),
        ("Select", "relationship_searchable_remote") => c(schema![Select::make("author_id").relationship("author").searchable().with_options(vec![(json!(1), "Ada Lovelace".into())])]).ignore_rules(),
        ("Select", "relationship_searchable_preload") => {
            c(schema![Select::make("category_id").relationship("category").searchable().preload().with_options(vec![(json!(1), "NEWS".into())])]).ignore_rules()
        }
        ("Select", "multiple_searchable_labels") => {
            c(schema![Select::make("tags_list").multiple().searchable().search_results_using(|_| Vec::new()).option_label_using(|value| value.as_str().map(str::to_uppercase))])
        }
        ("Select", "get_search_results_using") => c(schema![
            Select::make("author_id").searchable().search_results_using(|search| vec![(json!("1"), format!("Result for {search}"))]).option_label_using(|value| Some(format!("User #{value}")))
        ]),
        ("Select", "options_closure_dependent_on_get") => {
            // The options depend on `$get('kind')`: the form is built for the request's state.
            let kind_is_a = true;
            c(schema![Select::make("sub").options(if kind_is_a { [("a1", "A one")] } else { [("b1", "B one")] }), TextInput::make("kind").live()])
        }
        ("Select", "languages") => c(schema![Select::make("locale").languages(["en", "ar", "fr"])]),
        ("Select", "currencies") => c(schema![Select::make("currency").currencies(["USD", "EUR", "BHD"])]),
        ("Select", "options_limit_and_html_sibling") => c(schema![Select::make("status").options([("a", "A"), ("b", "B"), ("c", "C")]).options_limit(2).searchable()]),

        // ------------------------------------------------------------ Radio
        ("Radio", "bare") => c(schema![Radio::make("status")]),
        ("Radio", "options_with_descriptions_icons_colors") => c(schema![
            Radio::make("status")
                .options([("draft", "Draft"), ("published", "Published"), ("archived", "Archived")])
                .descriptions([("draft", "Not visible")])
                .icons([("draft", "heroicon-o-pencil")])
                .colors([("published", "success")])
                .disable_option_when(|value| value == "archived")
                .inline()
        ]),
        ("Radio", "boolean") => c(schema![Radio::make("is_published").boolean()]),
        ("Radio", "boolean_labels") => c(schema![Radio::make("is_published").boolean_labels("Yes please", "No thanks")]),
        ("Radio", "with_record") => c(schema![Radio::make("status").options([("draft", "Draft"), ("published", "Published")])]),

        // ------------------------------------------------------------ CheckboxList
        ("CheckboxList", "bare") => c(schema![CheckboxList::make("tags")]),
        ("CheckboxList", "options") => c(schema![CheckboxList::make("tags").options([("php", "PHP"), ("rust", "Rust"), ("go", "Go")])]),
        ("CheckboxList", "all_options") => c(schema![
            CheckboxList::make("tags")
                .options([("php", "PHP"), ("rust", "Rust"), ("go", "<b>Go</b>")])
                .descriptions([("php", "Web"), ("rust", "Systems")])
                .disable_option_when(|value| value == "go")
                .searchable()
                .no_search_results_message("Nothing")
                .search_prompt("Search...")
                .search_debounce(300)
                .bulk_toggleable()
                .columns(2)
                .grid_direction("row")
                .allow_html()
        ]),
        ("CheckboxList", "inline") => c(schema![CheckboxList::make("tags").options([("a", "A"), ("b", "B")]).inline()]),
        ("CheckboxList", "grid_columns") => c(schema![CheckboxList::make("tags").options([("a", "A")]).grid_columns(3)]),
        ("CheckboxList", "custom_bulk_actions") => {
            c(schema![CheckboxList::make("tags").options([("a", "A"), ("b", "B")]).bulk_toggleable().select_all_label("Everything").deselect_all_label("Nothing")])
        }
        ("CheckboxList", "enum_like_options_closure") => c(schema![CheckboxList::make("tags").options([("x", "For Hello world")])]),

        // ------------------------------------------------------------ ToggleButtons
        ("ToggleButtons", "bare") => c(schema![ToggleButtons::make("status")]),
        ("ToggleButtons", "all_options") => c(schema![
            ToggleButtons::make("status")
                .options([("draft", "Draft"), ("published", "Published"), ("archived", "Archived")])
                .colors([("draft", "gray"), ("published", "success")])
                .icons([("draft", "heroicon-o-pencil"), ("published", "heroicon-o-check")])
                .tooltips([("draft", "Not visible")])
                .disable_options(["archived"])
                .size("sm")
                .full_width()
                .hidden_button_labels()
        ]),
        ("ToggleButtons", "grouped") => c(schema![ToggleButtons::make("status").options([("a", "A"), ("b", "B")]).grouped()]),
        ("ToggleButtons", "inline_multiple") => c(schema![ToggleButtons::make("tags_list").options([("a", "A"), ("b", "B")]).inline().multiple()]),
        ("ToggleButtons", "boolean") => c(schema![ToggleButtons::make("is_published").boolean()]),
        ("ToggleButtons", "boolean_labels_grid") => c(schema![ToggleButtons::make("is_published").boolean_labels("On", "Off").columns(2).grid_direction("column")]),

        // ------------------------------------------------------------ DatePicker family
        ("DatePicker", "bare") => c(schema![DatePicker::make("published_at")]),
        ("DatePicker", "all_options") => c(schema![
            DatePicker::make("published_at")
                .format("Y-m-d")
                .display_format("d/m/Y")
                .min_date("2026-01-01")
                .max_date("2026-12-31")
                .disabled_dates(["2026-01-05", "2026-01-06"])
                .native(false)
                .timezone("Asia/Bahrain")
                .first_day_of_week(6)
                .default_focused_date("2026-03-01")
                .close_on_date_selection(true)
                .locale("ar")
                .datalist(["2026-01-01"])
                .prefix("On")
                .suffix_icon("heroicon-o-calendar")
        ]),
        ("DatePicker", "week_starts_on_monday") => c(schema![DatePicker::make("d").week_starts_on_monday()]),
        ("DatePicker", "week_starts_on_sunday") => c(schema![DatePicker::make("d").week_starts_on_sunday()]),
        ("DatePicker", "with_record") => c(schema![DatePicker::make("published_at").min_date("2026-01-10")]),
        ("DateTimePicker", "bare") => c(schema![DateTimePicker::make("published_at")]),
        ("DateTimePicker", "seconds_and_steps") => c(schema![DateTimePicker::make("published_at").seconds(true).hours_step(2).minutes_step(15).seconds_step(10).native(false)]),
        ("DateTimePicker", "without_seconds_with_timezone") => c(schema![DateTimePicker::make("published_at").seconds(false).timezone("America/New_York").display_format("M j, Y H:i")]),
        ("DateTimePicker", "with_record") => c(schema![DateTimePicker::make("published_at")]),
        ("DateTimePicker", "bounds_and_locale") => c(schema![
            DateTimePicker::make("published_at")
                .min_date("2026-01-01 08:00")
                .max_date("2026-12-31 18:00")
                .disabled_dates(["2026-01-05"])
                .default_focused_date("2026-02-01")
                .locale("fr")
                .datalist(["2026-01-01 09:00"])
        ]),
        ("TimePicker", "bare") => c(schema![TimePicker::make("starts_at")]),
        ("TimePicker", "seconds") => c(schema![TimePicker::make("starts_at").seconds(true).minutes_step(5)]),
        ("TimePicker", "format") => c(schema![TimePicker::make("starts_at").format("H:i").seconds(false)]),
        ("TimePicker", "bounds_and_steps") => c(schema![
            TimePicker::make("starts_at")
                .display_format("g:i A")
                .min_date("09:00")
                .max_date("17:30")
                .hours_step(1)
                .seconds_step(15)
                .seconds(true)
                .locale("de")
                .datalist(["09:00", "12:00"])
                .default_focused_date("10:00")
                .disabled_dates(["2026-01-05"])
        ]),

        // ------------------------------------------------------------ ColorPicker / OneTimeCodeInput / CodeEditor
        ("ColorPicker", "bare") => c(schema![ColorPicker::make("color")]),
        ("ColorPicker", "hsl") => c(schema![ColorPicker::make("color").hsl()]),
        ("ColorPicker", "rgb") => c(schema![ColorPicker::make("color").rgb()]),
        ("ColorPicker", "rgba") => c(schema![ColorPicker::make("color").rgba()]),
        ("ColorPicker", "format_closure") => c(schema![ColorPicker::make("color").format("rgb")]),
        ("OneTimeCodeInput", "bare") => c(schema![OneTimeCodeInput::make("code")]),
        ("OneTimeCodeInput", "length_submit") => c(schema![OneTimeCodeInput::make("code").length(4).submit_on_completion()]),
        ("CodeEditor", "bare") => c(schema![CodeEditor::make("code")]),
        ("CodeEditor", "all_options") => c(schema![CodeEditor::make("code").language("javascript").line_numbers(false).wrap().tab_size(2).min_height(100).max_height(400).max_length(5000)]),
        ("CodeEditor", "language_string") => c(schema![CodeEditor::make("code").language("php")]),

        // ------------------------------------------------------------ MoneyInput
        ("MoneyInput", "bare") => c(schema![MoneyInput::make("price")]),
        ("MoneyInput", "all_options") => c(schema![MoneyInput::make("price").currency("BHD").min_value(0).max_value(999.999).minor_units().prefix_icon("heroicon-o-banknotes").suffix("per unit")]),
        ("MoneyInput", "zero_decimal_currency") => c(schema![MoneyInput::make("price").currency("JPY")]),
        ("MoneyInput", "currency_closure") => c(schema![MoneyInput::make("price").currency("EUR"), Select::make("currency").options([("EUR", "EUR")])]),

        // ------------------------------------------------------------ TagsInput / KeyValue
        ("TagsInput", "bare") => c(schema![TagsInput::make("tags_list")]),
        ("TagsInput", "all_options") => c(schema![
            TagsInput::make("tags_list")
                .suggestions(["php", "rust", "go"])
                .split_keys(["Tab", ","])
                .color("success")
                .reorderable()
                .tag_prefix("#")
                .tag_suffix("!")
                .separator(",")
                .trim()
                .nested_rule("min:2", laravel::validation::Rule::min_length(2))
        ]),
        ("TagsInput", "with_record") => c(schema![TagsInput::make("tags_list").suggestions(["hello-world"])]),
        ("KeyValue", "bare") => c(schema![KeyValue::make("meta")]),
        ("KeyValue", "all_options") => c(schema![
            KeyValue::make("meta")
                .key_label("Name")
                .value_label("Content")
                .key_placeholder("key")
                .value_placeholder("value")
                .add_action_label("Add row")
                .addable(false)
                .deletable(false)
                .reorderable()
                .editable_keys(false)
                .editable_values(false)
        ]),
        ("KeyValue", "with_record") => c(schema![KeyValue::make("meta")]),

        // ------------------------------------------------------------ Slider
        ("Slider", "bare") => c(schema![Slider::make("rating")]),
        ("Slider", "all_options") => c(schema![
            Slider::make("rating")
                .range(0, 10)
                .step(0.5)
                .decimal_places(1)
                .tooltips(true)
                .fill_track(true)
                .pips_mode(PipsMode::Steps)
                .pips_density(5)
                .range_padding(1, 1)
                .rtl(true)
                .behavior(["tap", "drag"])
                .vertical(true)
        ]),
        ("Slider", "multiple_range") => {
            c(schema![Slider::make("price_range").multiple().min_value(0).max_value(100).min_difference(10).max_difference(50).tooltips([true, false]).fill_track([false, true, false])])
        }
        ("Slider", "pips_values") => c(schema![Slider::make("r").range(0, 100).pips_mode(PipsMode::Values).pips_values([0, 25, 50, 75, 100]).pips_density(4)]),
        ("Slider", "pips_count_stepped") => c(schema![Slider::make("r").range(0, 100).step(10).pips_mode(PipsMode::Count).pips_count(5).stepped_pips()]),
        ("Slider", "pips_positions_filter") => {
            c(schema![Slider::make("r").range(0, 100).pips_mode(PipsMode::Positions).pips_values([0, 50, 100]).pips_filter(|value, _| if value == 50.0 { 2 } else { 1 })])
        }
        ("Slider", "non_linear") => c(schema![Slider::make("r").range(0, 1000).non_linear_point(50.0, 100.0, None).behavior(["snap"]).rtl(false)]),

        // ------------------------------------------------------------ IconPicker
        ("IconPicker", "bare") => c(schema![IconPicker::make("icon")]),
        ("IconPicker", "all_options") => c(schema![
            IconPicker::make("icon").sets(["heroicons"]).searchable(false).grid_columns(6).preview_size("lg").allow_custom_svg().per_page(48).allowed_icons(["heroicon-o-star", "heroicon-o-heart"])
        ]),
        ("IconPicker", "with_selected_state") => c(schema![IconPicker::make("icon")]),

        // ------------------------------------------------------------ Repeater
        ("Repeater", "bare_no_items") | ("Repeater", "defer_loading") => c(schema![Repeater::make("items").schema(schema![TextInput::make("name")])]),
        ("Repeater", "default_items") => c(schema![Repeater::make("items").schema(schema![TextInput::make("name").required(), TextInput::make("qty").numeric()]).default_items(2)]),
        ("Repeater", "with_state") => {
            c(schema![Repeater::make("items").schema(schema![TextInput::make("name")]).item_label(|state, _| state.get("name").and_then(|name| name.as_str()).map(str::to_owned))])
        }
        ("Repeater", "all_options") => c(schema![
            Repeater::make("items")
                .schema(schema![TextInput::make("name")])
                .columns(2)
                .add_action_label("Add line")
                .addable(false)
                .deletable(false)
                .reorderable(false)
                .cloneable()
                .collapsible()
                .collapsed()
                .min_items(1)
                .max_items(5)
                .grid(3)
                .item_numbers()
                .add_action_alignment("end")
                .reorderable_with_buttons(true)
                .reorderable_with_drag_and_drop(false)
        ]),
        ("Repeater", "table_layout") => c(schema![
            Repeater::make("items")
                .schema(schema![TextInput::make("name").required(), TextInput::make("qty")])
                .table(vec![TableColumn::make("Name").mark_as_required().width("60%"), TableColumn::make("Qty").alignment("end").hidden_header_label().wrap_header()])
                .compact()
        ]),
        ("Repeater", "simple") => c(schema![Repeater::make("emails").simple(TextInput::make("email").email())]),
        ("Repeater", "virtualize") => c(schema![Repeater::make("items").schema(schema![TextInput::make("name")]).virtualize_threshold(1).virtualize_estimate_size(80)]),

        // ------------------------------------------------------------ Builder / Block
        ("Builder", "bare") => c(schema![Builder::make("content").blocks(vec![Block::make("heading").schema(schema![TextInput::make("text")])])]),
        ("Builder", "with_items") => c(schema![Builder::make("content").blocks(vec![
            Block::make("heading").label("Heading").icon("heroicon-o-bars-3").schema(schema![TextInput::make("text").required()]),
            Block::make("paragraph").schema(schema![Textarea::make("body")]).columns(2).max_items(3),
        ])]),
        ("Builder", "all_options") => c(schema![
            Builder::make("content")
                .blocks(vec![Block::make("heading").schema(schema![TextInput::make("text")])])
                .block_numbers(false)
                .block_icons()
                .block_labels(false)
                .block_actions_menu()
                .block_picker_columns(3)
                .block_picker_width("lg")
                .searchable()
                .search_debounce(200)
                .search_prompt("Find a block")
                .no_search_results_message("None")
                .add_action_label("Add block")
                .collapsible()
                .cloneable()
                .min_items(1)
                .max_items(10)
        ]),
        ("Builder", "default_items_and_search") => c(schema![Builder::make("content").blocks(vec![Block::make("heading").schema(schema![TextInput::make("text")])]).searchable().search_debounce(400)]),
        ("Builder", "block_previews") => {
            c(schema![Builder::make("content").blocks(vec![Block::make("heading").schema(schema![TextInput::make("text")]).preview_component("HeadingPreview")]).block_previews(true)])
        }
        ("Block", "bare") => c(schema![Builder::make("content").blocks(vec![Block::make("heading")])]),
        ("Block", "all_options") => c(schema![Builder::make("content").blocks(vec![
            Block::make("heading")
                .item_label(|state, _| Some(format!("Heading: {}", state.get("text").and_then(|text| text.as_str()).unwrap_or_default())))
                .icon("heroicon-o-h1")
                .description("A section title")
                .group("Text")
                .max_items(2)
                .summary(|state, _| Some(state.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_owned()))
                .columns(2)
                .schema(schema![TextInput::make("text"), Select::make("level").options([("h2", "H2"), ("h3", "H3")]).default("h2")]),
        ])]),
        ("Block", "preview_html") => c(schema![Builder::make("content").block_previews(false).blocks(vec![
            Block::make("heading").schema(schema![TextInput::make("text")]).preview(|data, _| Some(format!("<h2>{}</h2>", data.get("text").and_then(|text| text.as_str()).unwrap_or_default())))
        ])]),
        ("Block", "preview_component") => {
            c(schema![Builder::make("content").block_previews(false).blocks(vec![Block::make("quote").schema(schema![TextInput::make("text")]).preview_component("QuotePreview")])])
        }

        // ------------------------------------------------------------ FileUpload
        ("FileUpload", "bare") => c(schema![FileUpload::make("attachment")]),
        ("FileUpload", "image_all_options") => c(schema![
            FileUpload::make("images")
                .image()
                .multiple()
                .max_files(5)
                .min_files(1)
                .max_size(2048)
                .min_size(10)
                .accepted_file_types(["image/png", "image/jpeg"])
                .downloadable()
                .openable()
                .reorderable()
                .previewable(false)
                .deletable(false)
                .pasteable(false)
                .append_files(false)
                .panel_layout("grid")
                .panel_aspect_ratio("16:9")
                .image_preview_height(200)
                .image_crop_aspect_ratio("1:1")
                .image_resize_mode("cover")
                .image_resize_target_width(800)
                .image_resize_target_height(600)
                .uploading_message("Uploading...")
                .image_editor()
                .image_editor_aspect_ratios(vec![Some("16:9"), Some("4:3"), None])
                .image_dimensions(Some(100), Some(4000), None, None)
                .max_parallel_uploads(2)
                .remove_uploaded_file_button_position("right")
                .upload_progress_indicator_position("left")
                .upload_button_position("center")
                .disk("public")
                .directory("posts")
        ]),
        ("FileUpload", "image_aspect_ratio") => c(schema![FileUpload::make("photo").image().image_aspect_ratio(["16:9", "4:3"])]),
        ("FileUpload", "automatic_resize") => c(schema![
            FileUpload::make("photo")
                .image()
                .automatically_resize_images_to_width(1024)
                .automatically_resize_images_to_height(768)
                .automatically_resize_images_mode("contain")
                .automatically_crop_images_to_aspect_ratio(Some("4:3"))
        ]),
        ("FileUpload", "avatar") => c(schema![FileUpload::make("avatar_url").avatar()]),
        ("FileUpload", "mime_type_map") => c(schema![FileUpload::make("doc").accepted_file_types(["application/x-custom"]).mime_type_map([("cst", "application/x-custom")])]),
        ("FileUpload", "image_editor_options") => c(schema![
            FileUpload::make("photo")
                .image()
                .image_editor()
                .image_editor_mode(2)
                .image_editor_empty_fill_color("#000000")
                .image_editor_viewport(1920, 1080)
                .circle_cropper()
                .image_editor_aspect_ratios(vec![Some("1:1")])
        ]),
        ("FileUpload", "temporary_upload_key") => c(schema![FileUpload::make("attachment")]).ignore_dehydrated(),
        ("FileUpload", "positions") => {
            c(schema![FileUpload::make("attachment").upload_progress_indicator_position("right").remove_uploaded_file_button_position("left").upload_button_position("center")])
        }

        // ------------------------------------------------------------ RichEditor / MarkdownEditor
        ("RichEditor", "bare") | ("RichEditor", "with_record") => c(schema![RichEditor::make("content")]),
        ("RichEditor", "all_options") => c(schema![
            RichEditor::make("content")
                .toolbar_buttons(vec![vec!["bold", "italic"], vec!["h2", "h3"], vec!["textColor", "link", "grid"]])
                .disable_toolbar_buttons(["italic"])
                .file_attachments_disk("public")
                .file_attachments_directory("attachments")
                .file_attachments_accepted_file_types(["image/png"])
                .file_attachments_max_size(1024)
                .text_colors([("brand", "#ff6600")])
                .custom_text_colors()
                .link_protocols(["https", "mailto"])
                .min_height(200)
                .max_height(600)
                .sticky_toolbar()
                .floating_toolbar("paragraph", vec!["bold", "italic"])
                .resizable_images()
        ]),
        ("RichEditor", "toolbar_button_groups") => c(schema![
            RichEditor::make("content")
                .toolbar_buttons(vec![
                    ToolbarItem::from(vec![ToolbarItem::from("bold"), ToolbarButtonGroup::make("Format", ["h1", "h2", "strike"]).icon("heading").textual_buttons().into()]),
                    ToolbarItem::from(vec!["link"]),
                ])
                .floating_toolbar("paragraph", vec![ToolbarItem::from("bold"), ToolbarButtonGroup::make("Script", ["subscript", "superscript"]).into()])
        ]),
        ("RichEditor", "disable_all_toolbar_buttons") => c(schema![RichEditor::make("content").disable_all_toolbar_buttons()]),
        ("RichEditor", "merge_tags") => c(schema![RichEditor::make("content").merge_tags(["name", "email"]).merge_tag_labels([("name", "Full name")]).active_panel("mergeTags")]),
        ("RichEditor", "editor_layout") => {
            c(schema![RichEditor::make("content").custom_blocks_grid().minimal_custom_block_controls().searchable_custom_blocks().sticky_panels().sticky_offset("4rem")])
        }
        ("RichEditor", "translatable") => c(schema![RichEditor::make("content").translatable(["en", "ar"])]),
        ("MarkdownEditor", "bare") | ("MarkdownEditor", "with_record_html") => c(schema![MarkdownEditor::make("content")]),
        ("MarkdownEditor", "disabled_buttons_colors_merge_tags") => c(schema![
            MarkdownEditor::make("content")
                .toolbar_buttons(vec!["bold", "italic", "textColor"])
                .disable_toolbar_buttons(["italic"])
                .text_colors([("brand", "#ff6600")])
                .merge_tags(["name"])
                .merge_tag_labels([("name", "Full name")])
        ]),
        ("MarkdownEditor", "toolbar") => {
            c(schema![MarkdownEditor::make("content").toolbar_buttons(vec!["bold", "link", "codeBlock", "textColor"]).min_height(150).max_height(500).link_protocols(["https"])])
        }
        ("MarkdownEditor", "translatable_with_state") => c(schema![MarkdownEditor::make("content").translatable(["en", "fr"])]),

        _ => return None,
    })
}

#[test]
fn form_fields_match_the_php_fixtures() {
    let mut failures = Vec::new();
    let mut checked = 0;

    for fixture in FIXTURES {
        let path = format!("{}/tests/fixtures/forms/{fixture}.json", env!("CARGO_MANIFEST_DIR"));
        let data: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("fixture")).expect("fixture JSON");

        for case in data["cases"].as_array().expect("cases") {
            let name = case["name"].as_str().expect("case name");
            let id = format!("{fixture}/{name}");

            if SKIPPED.iter().any(|(skipped, _)| *skipped == id) {
                continue;
            }

            let Some(built) = build(fixture, name) else {
                failures.push(format!("{id}: not mapped (add it to build() or SKIPPED)"));
                continue;
            };

            let mut case = case.clone();

            for (_, pointer, fixed) in FIXED_SINCE_0_1_1.iter().filter(|(fixed, ..)| *fixed == id) {
                *case.pointer_mut(pointer).expect("fixed value's pointer") = Value::String((*fixed).to_owned());
            }

            checked += 1;
            failures.extend(support::compare(&id, &case, built));
        }
    }

    assert!(failures.is_empty(), "{} of {checked} cases differ:\n\n{}", failures.len(), failures.join("\n\n"));
}
