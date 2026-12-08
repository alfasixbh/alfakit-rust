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
            TextInput::make("title").required().max_length(120),
            Textarea::make("body"),
            Select::make("status").options([("draft", "Draft"), ("review", "Review"), ("published", "Published")]).required(),
            Toggle::make("is_featured"),
        ])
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
