//! Layout and prime components against the PHP package's golden JSON
//! (`tests/fixtures/forms/<Class>.json`). Every case of every layout fixture is either built
//! here or listed in `SKIPPED` with the reason.

mod common;

use std::collections::BTreeMap;

use alfakit::actions::Action;
use alfakit::component::{self, Component};
use alfakit::forms::{Select, TextInput};
use alfakit::html::HtmlString;
use alfakit::layout::*;
use alfakit::{Operation, Scope, schema};
use common::{assert_schema, cases, post, scope};
use serde_json::{Value, json};

type Build = fn() -> (Scope, Vec<Box<dyn Component>>);

fn create(components: Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    (scope(Operation::Create), components)
}

fn edit(build: fn(&Scope) -> Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    let scope = scope(Operation::Edit).with_record(post());
    let components = build(&scope);
    (scope, components)
}

fn title(scope: &Scope) -> String {
    scope.record.as_ref().and_then(|record| record.text("title")).unwrap_or_default()
}

/// Cases not built, and why.
const SKIPPED: &[(&str, &str)] = &[
    ("_Component/defer_loading_placeholder", "deferLoading() placeholders (schema/deferred endpoint) are not ported; children are always sent"),
    ("Tabs/defer_loading_placeholder", "deferLoading() placeholders are not ported"),
    ("Tab/deferred_badge_placeholder", "deferBadge() placeholders are not ported; the badge is sent with the page"),
    ("Tab/deferred_tab_placeholder", "deferLoading() placeholders are not ported"),
    ("Section/defer_loading_placeholder", "deferLoading() placeholders are not ported"),
    ("Grid/defer_loading_placeholder", "deferLoading() placeholders are not ported"),
    ("Group/defer_loading_placeholder", "deferLoading() placeholders are not ported"),
    ("Fieldset/defer_loading_placeholder", "deferLoading() placeholders are not ported"),
    ("Step/deferred_step_placeholder", "deferLoading() placeholders are not ported"),
    ("Wizard/steps_method_and_deferred", "rendered with deferLoading() placeholders, not ported (`Wizard::steps()` itself is)"),
];

fn builders() -> BTreeMap<&'static str, Build> {
    let mut cases: BTreeMap<&'static str, Build> = BTreeMap::new();

    // ------------------------------------------------ _Component
    cases.insert("_Component/group_bare", || create(schema![Group::make(schema![TextInput::make("a")])]));
    cases.insert("_Component/group_all_base_options", || {
        create(schema![
            Group::make(schema![TextInput::make("a"), TextInput::make("b")])
                .label("Group label")
                .key("my-group")
                .id("group-id")
                .columns(json!({ "default": 1, "md": 2, "xl": 3 }))
                .column_span(json!({ "default": "full", "lg": 2 }))
                .column_start(json!({ "lg": 2 }))
                .column_order(json!({ "default": 2, "lg": 1 }))
                .grow(false)
                .extra_attributes(json!({ "class": "my-class", "data-x": "1" }))
                .meta(json!({ "foo": "bar" }))
                .dense()
                .gap(false)
                .disabled()
                .inline_label()
        ])
    });
    cases.insert("_Component/group_components_method", || create(schema![Group::make(Vec::new()).components(schema![TextInput::make("a")])]));
    cases.insert("_Component/root_heading_level", || create(schema![Group::make(schema![Section::make("Inner").schema(schema![TextInput::make("a")])]).root_heading_level(4)]));
    cases.insert("_Component/group_columns_int", || create(schema![Group::make(schema![TextInput::make("a")]).columns(3).column_span(2)]));
    cases.insert("_Component/group_column_span_full", || create(schema![Group::make(schema![TextInput::make("a")]).column_span_full()]));
    cases.insert("_Component/text_hidden_label_and_type_override", || create(schema![Text::make("Hello").label("L").hidden_label().type_name("CustomText")]));
    cases.insert("_Component/hidden_component_is_omitted", || create(schema![Text::make("Hidden").hidden()]));
    cases.insert("_Component/visible_on_edit_hidden_on_create", || create(schema![Text::make("Edit only").visible_on([Operation::Edit])]));
    cases.insert("_Component/hidden_on_create_shown_on_edit", || (scope(Operation::Edit), schema![Text::make("Edit only").hidden_on([Operation::Create])]));
    cases.insert("_Component/disabled_on_edit", || (scope(Operation::Edit), schema![TextInput::make("title").disabled_when(|scope| scope.operation == Some(Operation::Edit))]));
    cases.insert("_Component/closures_against_record", || {
        edit(|scope| {
            let label = format!("{} label", alfakit::support::headline(scope.operation.map(Operation::as_str).unwrap_or_default()));

            schema![
                Text::make(format!("Editing {}", title(scope)))
                    .label(label)
                    .hidden_when(|scope| scope.record.is_none())
                    .extra_attributes(json!({ "data-id": scope.record.as_ref().map(|record| record.key.clone()) }))
            ]
        })
    });
    cases.insert("_Component/expose_context", || {
        edit(|scope| {
            let words = scope
                .record
                .as_ref()
                .and_then(|record| record.text("content"))
                .map_or(0, |content| content.split(|character: char| !character.is_alphabetic()).filter(|word| !word.is_empty()).count());

            schema![Text::make("Context").expose_context(&["title", "status", "author.name"], Some(json!({ "words": words })))]
        })
    });
    cases.insert("_Component/defer_loading", || create(schema![Section::make("Lazy").schema(schema![TextInput::make("a")]).defer_loading()]));

    // ------------------------------------------------ Section
    cases.insert("Section/bare", || create(schema![Section::make("Details").schema(schema![TextInput::make("title")])]));
    cases.insert("Section/no_heading", || create(schema![Section::untitled().schema(schema![TextInput::make("title")])]));
    cases.insert("Section/all_options", || {
        create(schema![
            Section::make("Details")
                .description("About the post")
                .icon("heroicon-o-document")
                .collapsible()
                .collapsed()
                .persist_collapsed()
                .compact()
                .aside()
                .secondary()
                .heading_level(3)
                .after_header(Slot::components(schema![Text::make("Draft").badge()]))
                .header_actions(vec![Action::make("reset").label("Reset")])
                .footer_actions(vec![Action::make("save").label("Save")])
                .footer_actions_alignment("end")
                .footer("Footer text")
                .columns(2)
                .schema(schema![TextInput::make("title"), TextInput::make("slug")])
        ])
    });
    cases.insert("Section/relationship", || edit(|_| schema![Section::make("Author").relationship("author").schema(schema![TextInput::make("name"), TextInput::make("email")])]));
    cases.insert("Section/state_path", || edit(|_| schema![Section::make("Meta").state_path("meta").schema(schema![TextInput::make("seo")])]));
    cases.insert("Section/closures", || {
        edit(|scope| {
            let published = scope.record.as_ref().and_then(|record| record.get("is_published")).and_then(Value::as_bool).unwrap_or(false);
            let section = Section::make(format!("Editing {}", title(scope))).description(scope.operation.map(Operation::as_str).unwrap_or_default());
            let section = if published { section.collapsed() } else { section };

            schema![section.schema(schema![TextInput::make("title")])]
        })
    });
    cases.insert("Section/html_heading", || create(schema![Section::make(HtmlString::new("<b>Bold</b>")).schema(schema![TextInput::make("title")])]));

    // ------------------------------------------------ Grid, Group, Fieldset, FusedGroup
    cases.insert("Grid/bare", || create(schema![Grid::make(Value::Null).schema(schema![TextInput::make("a"), TextInput::make("b")])]));
    cases.insert("Grid/int_columns", || create(schema![Grid::make(3).schema(schema![TextInput::make("a")])]));
    cases.insert("Grid/responsive_columns", || create(schema![Grid::make(json!({ "default": 1, "sm": 2, "xl": 4 })).schema(schema![TextInput::make("a").column_span(json!({ "lg": 2 }))])]));
    cases.insert("Grid/dense_no_gap", || create(schema![Grid::make(2).dense().gap(false).schema(schema![TextInput::make("a")])]));
    cases.insert("Group/bare", || create(schema![Group::make(schema![TextInput::make("a")])]));
    cases.insert("Group/relationship", || edit(|_| schema![Group::make(schema![TextInput::make("name")]).relationship("author")]));
    cases.insert("Group/state_path", || edit(|_| schema![Group::make(schema![TextInput::make("seo")]).state_path("meta")]));
    cases.insert("Group/closure_schema", || edit(|scope| schema![Group::make(schema![TextInput::make(if scope.record.is_some() { "title" } else { "slug" })])]));
    cases.insert("Fieldset/bare", || create(schema![Fieldset::make("Address").schema(schema![TextInput::make("street")])]));
    cases.insert("Fieldset/not_contained_columns", || create(schema![Fieldset::make("Address").contained(false).columns(3).schema(schema![TextInput::make("street"), TextInput::make("city")])]));
    cases.insert("Fieldset/relationship", || edit(|_| schema![Fieldset::make("Category").relationship("category").schema(schema![TextInput::make("name")])]));
    cases.insert("FusedGroup/bare", || create(schema![FusedGroup::make(schema![Select::make("code").options([("+973", "+973")]), TextInput::make("number")])]));
    cases.insert("FusedGroup/columns_label", || {
        create(schema![
            FusedGroup::make(schema![Select::make("code").options([("+973", "+973")]).column_span(json!({ "lg": 1 })), TextInput::make("number").column_span(json!({ "lg": 3 }))])
                .label("Phone")
                .columns(4)
        ])
    });

    // ------------------------------------------------ Tabs
    fn two_tabs(second: &str) -> Vec<Tab> {
        vec![Tab::make("General").schema(schema![TextInput::make("title")]), Tab::make(second).schema(schema![TextInput::make("slug")])]
    }

    cases.insert("Tabs/bare", || create(schema![Tabs::untitled().tabs(two_tabs("SEO"))]));
    cases.insert("Tabs/all_options", || create(schema![Tabs::make("Settings").tabs(two_tabs("SEO")).active_tab(2).contained().vertical().scrollable(false).persist_tab("session")]));
    cases.insert("Tabs/query_string", || create(schema![Tabs::make("Settings").persist_tab_in_query_string("settings-tab").tabs(two_tabs("Search engine"))]));
    cases.insert("Tabs/defer_loading", || create(schema![Tabs::untitled().tabs(vec![Tab::make("A").schema(schema![TextInput::make("a")])])]));
    cases.insert("Tab/bare", || create(schema![Tabs::untitled().tabs(vec![Tab::make("General").schema(schema![TextInput::make("title")])])]));
    cases.insert("Tab/all_options", || {
        edit(|_| {
            schema![Tabs::untitled().persist_tab_in_query_string("tab").tabs(vec![
                Tab::make("Comments").icon("heroicon-o-chat-bubble-left").icon_after().badge(5).badge_color("danger").badge_tooltip("Unread").columns(2).schema(schema![TextInput::make("a")]),
                Tab::make("Author").relationship("author").schema(schema![TextInput::make("name")]),
            ])]
        })
    });
    cases.insert("Tab/badge_closure", || {
        edit(|scope| {
            let count = scope.record.as_ref().and_then(|record| record.get("tags_list")).and_then(Value::as_array).map_or(0, Vec::len);

            schema![Tabs::untitled().tabs(vec![Tab::make("Tags").badge(count).schema(schema![TextInput::make("a")])])]
        })
    });

    // ------------------------------------------------ Wizard
    fn two_steps() -> Vec<Step> {
        vec![Step::make("Account").schema(schema![TextInput::make("email")]), Step::make("Profile").schema(schema![TextInput::make("name")])]
    }

    cases.insert("Wizard/bare", || create(schema![Wizard::make(two_steps())]));
    cases.insert("Wizard/all_options", || {
        create(schema![
            Wizard::make(two_steps())
                .start_on_step(2)
                .skippable()
                .submit_action_label("Create account")
                .next_action_label("Continue")
                .previous_action_label("Go back")
                .completed_icon("heroicon-o-check-badge")
                .persist_step_in_query_string("wizard-step")
        ])
    });
    cases.insert("Wizard/submit_action_and_navigation_actions", || {
        create(schema![
            Wizard::make(vec![Step::make("One").schema(schema![TextInput::make("a")])])
                .submit_action(Action::make("submit").label("Finish").color("success"))
                // The action's own icon resolution belongs to the actions port: the Lucide name.
                .next_action(|action| action.label("Onward").icon("arrow-right"))
                .previous_action(|action| action.color("gray"))
        ])
    });
    cases.insert("Wizard/submit_action_html", || {
        create(schema![Wizard::make(vec![Step::make("One").schema(schema![TextInput::make("a")])]).submit_action_html(HtmlString::new(r#"<button type="submit">Go</button>"#))])
    });
    cases.insert("Step/bare", || create(schema![Wizard::make(vec![Step::make("Account").schema(schema![TextInput::make("email")])])]));
    cases.insert("Step/all_options", || {
        edit(|_| {
            schema![Wizard::make(vec![
                Step::make("Account")
                    .description("Your login")
                    .icon("heroicon-o-user")
                    .completed_icon("heroicon-o-check")
                    .columns(2)
                    .schema(schema![TextInput::make("email"), TextInput::make("password")]),
                Step::make("Author").relationship("author").schema(schema![TextInput::make("name")]),
            ])]
        })
    });

    // ------------------------------------------------ Flex, Split
    cases.insert("Flex/bare", || create(schema![Flex::make(schema![TextInput::make("a"), TextInput::make("b")])]));
    cases.insert("Flex/all_options", || {
        create(schema![
            Flex::make(schema![Section::make("Main").schema(schema![TextInput::make("a")]), Section::make("Side").schema(schema![TextInput::make("b")]).grow(false)])
                .from("md")
                .vertically_align_center()
                .align_between()
        ])
    });
    cases.insert("Flex/alignment_enums", || create(schema![Flex::make(schema![TextInput::make("a")]).alignment("end").vertical_alignment("end")]));
    cases.insert("Flex/align_left_right", || create(schema![Flex::make(schema![TextInput::make("a")]).align_left()]));
    cases.insert("Split/bare", || create(schema![Split::make(schema![TextInput::make("a"), TextInput::make("b")])]));
    cases.insert("Split/from", || create(schema![Split::make(schema![TextInput::make("a")]).from("lg").align_center().vertically_align_end()]));

    // ------------------------------------------------ Callout, Text, Html, EmptyState, Image, Icon
    cases.insert("Callout/bare", || create(schema![Callout::make("Heads up")]));
    cases.insert("Callout/statuses", || {
        create(schema![Group::make(schema![Callout::make("Info").info(), Callout::make("Ok").success(), Callout::make("Careful").warning(), Callout::make("Bad").danger()])])
    });
    cases.insert("Callout/all_options", || {
        create(schema![
            Callout::make("Order locked")
                .description("Paid orders cannot change.")
                .icon("heroicon-o-lock-closed")
                .color("warning")
                .icon_color("danger")
                .icon_size("lg")
                .actions(vec![Action::make("unlock").label("Unlock")])
                .footer_actions_alignment("end")
                .controls(Slot::components(schema![Text::make("v2")]))
                .control_actions(vec![Action::make("dismiss").icon("x")])
                .footer("Contact support")
        ])
    });
    cases.insert("Callout/status_string", || create(schema![Callout::make("Hi").status("info")]));
    cases.insert("Callout/with_record", || {
        edit(|scope| {
            let status = scope.record.as_ref().and_then(|record| record.text("status")).unwrap_or_default();

            schema![Callout::make(format!("Post {}", title(scope))).description(status)]
        })
    });
    cases.insert("Text/bare", || create(schema![Text::make("Hello")]));
    cases.insert("Text/all_options", || {
        create(schema![Text::make("Hello").color("danger").icon("heroicon-o-star").size("sm").weight("bold").badge().font_family("mono").tooltip("A tip").copyable(Some("Copied"), Some(1000))])
    });
    cases.insert("Text/copyable_only", || create(schema![Text::make("abc").copyable(None, None)]));
    cases.insert("Text/with_record", || {
        edit(|scope| {
            let published = scope.record.as_ref().and_then(|record| record.get("is_published")).and_then(Value::as_bool).unwrap_or(false);

            schema![Text::make(title(scope)).color(if published { "success" } else { "gray" })]
        })
    });
    cases.insert("Html/bare", || create(schema![Html::make("<p>Hello <strong>world</strong></p>")]));
    cases.insert("Html/sanitized_by_default", || create(schema![Html::make(r#"<p onclick="x()">Hi</p><script>alert(1)</script>"#)]));
    cases.insert("Html/htmlable_not_sanitized", || create(schema![Html::make(HtmlString::new(r#"<p onclick="x()">Trusted</p>"#))]));
    cases.insert("Html/sanitize_false", || create(schema![Html::make(r#"<p onclick="x()">Raw</p>"#).sanitize(false)]));
    cases.insert("Html/htmlable_sanitize_true", || create(schema![Html::make(HtmlString::new(r#"<p onclick="x()">Forced</p>"#)).sanitize(true)]));
    cases.insert("EmptyState/bare", || create(schema![EmptyState::make("No posts")]));
    cases.insert("EmptyState/all_options", || {
        create(schema![
            EmptyState::make("No posts")
                .description("Create the first one.")
                .icon("heroicon-o-document")
                .color("primary")
                .contained(false)
                .actions(vec![Action::make("create").label("New post")])
                .footer("Or import some")
        ])
    });
    cases.insert("Image/bare", || create(schema![Image::make("https://example.com/a.png", "An image")]));
    cases.insert("Image/all_options", || create(schema![Image::make("https://example.com/a.png", "Alt").image_width(200).image_height("10rem").align_center().circular().tooltip("Hello")]));
    cases.insert("Image/image_size", || create(schema![Image::make("/logo.svg", "").image_size(48).alignment("end")]));
    cases.insert("Icon/bare", || create(schema![Icon::make("heroicon-o-star")]));
    cases.insert("Icon/all_options", || create(schema![Icon::make("heroicon-o-star").color("warning").size("lg").tooltip("Starred")]));

    // ------------------------------------------------ UnorderedList, Placeholder, Actions, View, markers
    cases.insert("UnorderedList/bare", || create(schema![UnorderedList::of_texts(["One", "Two"])]));
    cases.insert("UnorderedList/size", || create(schema![UnorderedList::make(schema![Text::make("One")]).size("sm")]));
    cases.insert("Placeholder/bare", || create(schema![Placeholder::make("created_at")]));
    cases.insert("Placeholder/all_options", || create(schema![Placeholder::make("note").label("Note").content("Static text").helper_text("Helper")]));
    cases.insert("Placeholder/with_record", || {
        edit(|scope| {
            let author = scope.record.as_ref().and_then(|record| record.text("author.name")).unwrap_or_default();

            schema![Placeholder::make("created").content(format!("Created by {author}"))]
        })
    });
    cases.insert("Placeholder/html_content", || create(schema![Placeholder::make("x").content(HtmlString::new("<b>bold</b>"))]));
    cases.insert("Actions/bare", || create(schema![Actions::make(vec![Action::make("publish")])]));
    cases.insert("Actions/all_options", || {
        create(schema![
            Actions::make(vec![
                Action::make("publish").label("Publish").color("success"),
                Action::make("archive").visible_when(|_, _| false),
                Action::make("delete").color("danger").requires_confirmation(),
            ])
            .alignment("end")
            .vertical_alignment("center")
            .full_width()
        ])
    });
    cases.insert("Actions/align_helpers", || {
        create(schema![Group::make(schema![
            Actions::make(vec![Action::make("a")]).align_start(),
            Actions::make(vec![Action::make("b")]).align_center(),
            Actions::make(vec![Action::make("c")]).align_between(),
            Actions::make(vec![Action::make("d")]).align_justify(),
        ])])
    });
    cases.insert("Actions/disabled_container", || create(schema![Actions::make(vec![Action::make("publish")]).disabled()]));
    cases.insert("View/bare", || create(schema![View::make("my-widget")]));
    cases.insert("View/props", || create(schema![View::make("my-widget").props(json!({ "count": 3, "items": ["a", "b"] }))]));
    cases.insert("View/props_closure", || edit(|scope| schema![View::make("my-widget").props(json!({ "title": title(scope) }))]));
    cases.insert("View/with_children", || create(schema![View::make("my-wrapper").schema(schema![TextInput::make("a")])]));
    cases.insert("EmbeddedSchema/bare", || create(schema![EmbeddedSchema::make("form")]));
    cases.insert("EmbeddedSchema/infolist", || create(schema![EmbeddedSchema::make("infolist")]));
    cases.insert("EmbeddedTable/bare", || create(schema![EmbeddedTable::make()]));
    cases.insert("EmbeddedRelationManagers/bare", || create(schema![EmbeddedRelationManagers::make()]));

    cases
}

const FIXTURES: &[&str] = &[
    "_Component",
    "Section",
    "Grid",
    "Group",
    "Fieldset",
    "FusedGroup",
    "Tabs",
    "Tab",
    "Wizard",
    "Step",
    "Flex",
    "Split",
    "Callout",
    "Text",
    "Html",
    "EmptyState",
    "Image",
    "Icon",
    "UnorderedList",
    "Placeholder",
    "Actions",
    "View",
    "EmbeddedSchema",
    "EmbeddedTable",
    "EmbeddedRelationManagers",
];

/// `_Component` cases about fields only (their JSON is the forms port's).
const FIELD_ONLY: &[&str] = &["_Component/field_label", "_Component/field_hidden_label"];

#[test]
fn layout_components_match_php() {
    let builders = builders();
    let skipped: BTreeMap<&str, &str> = SKIPPED.iter().copied().collect();
    let mut seen = Vec::new();
    let mut failures = Vec::new();

    for fixture in FIXTURES {
        for (name, case) in cases(&format!("forms/{fixture}.json")) {
            let id = format!("{fixture}/{name}");
            seen.push(id.clone());

            if skipped.contains_key(id.as_str()) || FIELD_ONLY.contains(&id.as_str()) {
                continue;
            }

            let Some(build) = builders.get(id.as_str()) else {
                failures.push(format!("{id}: no Rust case (add one or list it in SKIPPED)"));
                continue;
            };

            let (scope, components) = build();
            let rendered = component::schemas(&components, &scope);
            let actual = rendered.into_iter().next().unwrap_or(Value::Null);

            if let Err(message) = std::panic::catch_unwind(|| assert_schema(&id, &case["json"], &actual)) {
                failures.push(message.downcast_ref::<String>().cloned().unwrap_or_else(|| id.clone()));
            }
        }
    }

    for id in builders.keys().chain(skipped.keys()) {
        if !seen.iter().any(|seen| seen == id) {
            failures.push(format!("{id}: built or skipped but not in the fixtures"));
        }
    }

    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n\n"));
}
