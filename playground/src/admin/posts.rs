use std::sync::Arc;

use alfakit::prelude::*;

/// The `posts` table, managed at `/admin/posts`.
pub struct PostResource;

impl Resource for PostResource {
    fn slug(&self) -> &str {
        "posts"
    }

    fn model_label(&self) -> &str {
        "post"
    }

    fn plural_model_label(&self) -> &str {
        "posts"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("title")
    }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(TableSource::new("posts"))
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new().schema(schema![
            Section::make("Post").description("What readers see.").icon("heroicon-o-document-text").schema(schema![
                TextInput::make("title").required().max_length(120),
                Textarea::make("body"),
            ]),
            Section::make("Publishing").aside().schema(schema![
                Select::make("status").options([("draft", "Draft"), ("review", "Review"), ("published", "Published")]).required(),
                Toggle::make("is_featured"),
            ]),
        ])
    }

    fn infolist(&self, _scope: &Scope) -> Option<Infolist> {
        let statuses = vec![
            EnumCase::new("draft", "Draft").color("gray").icon("pencil"),
            EnumCase::new("review", "In review").color("warning").icon("eye"),
            EnumCase::new("published", "Published").color("success").icon("circle-check"),
        ];

        Some(Infolist::new().schema(schema![
            Tabs::make("Post").tabs(vec![
                Tab::make("Content").schema(schema![
                    Section::make("Post").schema(schema![TextEntry::make("title").weight("bold"), TextEntry::make("body").column_span_full().placeholder("No body")]),
                ]),
                Tab::make("Details").icon("heroicon-o-information-circle").schema(schema![
                    TextEntry::make("status").badge().enum_cases(statuses),
                    IconEntry::make("is_featured").boolean(),
                    TextEntry::make("created_at").date_time(None),
                    TextEntry::make("updated_at").since().date_time_tooltip(None),
                ]),
            ]),
        ]))
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
            .columns(columns![
                TextColumn::make("title").sortable().searchable(),
                TextColumn::make("status").sortable(),
                TextColumn::make("updated_at").sortable(),
            ])
            .paginated([10])
    }
}
