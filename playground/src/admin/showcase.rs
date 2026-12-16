use std::sync::Arc;

use alfakit::forms::*;
use alfakit::prelude::*;
use serde_json::json;

/// One of each form field, at `/admin/showcase-items`.
pub struct ShowcaseResource;

impl Resource for ShowcaseResource {
    fn slug(&self) -> &str {
        "showcase-items"
    }

    fn model_label(&self) -> &str {
        "showcase item"
    }

    fn plural_model_label(&self) -> &str {
        "showcase items"
    }

    fn navigation_icon(&self) -> &str {
        "layout-grid"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("title")
    }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(TableSource::new("showcase_items").belongs_to("category", "categories", "category_id", "name"))
    }

    fn form(&self, scope: &Scope) -> Form {
        let published = scope.get("status") == Some(&json!("published"));

        Form::new().schema(schema![
            Section::make("Text").columns(2).schema(schema![
                TextInput::make("title")
                    .required()
                    .max_length(120)
                    .live_on_blur()
                    .after_state_updated(|update| {
                        let slug: String = update
                            .value()
                            .as_str()
                            .unwrap_or_default()
                            .to_lowercase()
                            .split(|character: char| !character.is_alphanumeric())
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join("-");
                        update.set("slug", slug);
                    }),
                TextInput::make("slug")
                    .prefix("/items/")
                    .helper_text("Filled from the title."),
                TextInput::make("email").email().suffix_icon("heroicon-o-envelope"),
                TextInput::make("quantity").numeric().min_value(0).max_value(1000),
                Textarea::make("summary").rows(3).autosize().column_span_full(),
                Hidden::make("token").default("showcase"),
            ]),
            Section::make("Choices").columns(2).schema(schema![
                Select::make("category_id")
                    .label("Category")
                    .relationship("category")
                    .searchable()
                    .preload(),
                Select::make("status")
                    .options([("draft", "Draft"), ("review", "In review"), ("published", "Published")])
                    .live(),
                // Shown and typed in Bahrain's time (UTC+3), stored in UTC.
                DateTimePicker::make("published_at")
                    .timezone("Asia/Bahrain")
                    .visible_when(move |_| published)
                    .required_when(move |_| published),
                CheckboxList::make("tags")
                    .options([("php", "PHP"), ("rust", "Rust"), ("go", "Go")])
                    .columns(3),
                Radio::make("kind")
                    .options([("article", "Article"), ("video", "Video")])
                    .inline(),
                ToggleButtons::make("priority")
                    .options([("low", "Low"), ("high", "High")])
                    .colors([("low", "gray"), ("high", "danger")])
                    .inline(),
                Toggle::make("is_active"),
                Checkbox::make("accepted").label("Terms accepted"),
            ]),
            Section::make("Dates and numbers").columns(2).schema(schema![
                DatePicker::make("published_on"),
                TimePicker::make("starts_at"),
                ColorPicker::make("color"),
                OneTimeCodeInput::make("code").length(4),
                MoneyInput::make("amount").currency("EUR"),
                MoneyInput::make("amount_cents")
                    .label("Amount (cents)")
                    .currency("USD")
                    .minor_units(),
                Slider::make("rating").range(0, 100).step(10).tooltips(true),
                IconPicker::make("icon"),
            ]),
            Section::make("Structured").columns(2).schema(schema![
                TagsInput::make("keywords").suggestions(["alpha", "beta", "gamma"]),
                KeyValue::make("meta"),
                CodeEditor::make("snippet").language("json").column_span_full(),
                TextInput::make("translations")
                    .label("Title translations")
                    .translatable(["en", "ar"]),
            ]),
            Section::make("Editors").schema(schema![
                RichEditor::make("body_html")
                    .label("Rich text")
                    .file_attachments_directory("editor")
                    .file_attachments_max_size(2048),
                MarkdownEditor::make("body_markdown")
                    .label("Markdown")
                    .file_attachments_directory("editor")
                    .file_attachments_max_size(2048),
            ]),
            Section::make("Files").columns(2).schema(schema![
                FileUpload::make("cover")
                    .image()
                    .disk("public")
                    .directory("covers")
                    .max_size(4096),
                FileUpload::make("attachments")
                    .multiple()
                    .directory("attachments")
                    .max_files(3)
                    .max_size(4096)
                    .accepted_file_types(["application/pdf", "text/plain"]),
            ]),
            Section::make("Lists").schema(schema![
                Repeater::make("items")
                    .schema(schema![
                        TextInput::make("name").required(),
                        TextInput::make("qty").integer()
                    ])
                    .default_items(0)
                    .item_label(|state, _| state.get("name").and_then(|name| name.as_str()).map(str::to_owned)),
                Builder::make("blocks").blocks(vec![
                    Block::make("heading")
                        .icon("heroicon-o-h1")
                        .schema(schema![TextInput::make("text").required()]),
                    Block::make("paragraph").schema(schema![Textarea::make("body")]),
                ]),
            ]),
        ])
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
            .columns(columns![
                TextColumn::make("title").sortable().searchable(),
                TextColumn::make("status"),
                TextColumn::make("published_at")
                    .label("Published at (UTC)")
                    .date_format("Y-m-d H:i"),
                TextColumn::make("updated_at").sortable()
            ])
            .paginated([10])
    }
}
