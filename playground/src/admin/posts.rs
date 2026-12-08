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
        Arc::new(TableSource::new("posts").soft_deletes().belongs_to("author", "users", "author_id", "name").cast("is_featured", Cast::Boolean))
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
        let statuses = [("draft", "Draft"), ("review", "Review"), ("published", "Published")];

        Table::new()
            .columns(columns![
                TextColumn::make("title").sortable().searchable(),
                TextColumn::make("author.name").label("Author").sortable().searchable().placeholder("No author"),
                TextColumn::make("status").badge().sortable().color_using(|cell| match cell.text().as_str() {
                    "published" => Some("success".into()),
                    "review" => Some("warning".into()),
                    _ => Some("gray".into()),
                }),
                ToggleColumn::make("is_featured").label("Featured"),
                TextColumn::make("updated_at").date_time().sortable().toggleable(),
            ])
            .filters(filters![
                SelectFilter::make("status").options(statuses).multiple(),
                SelectFilter::make("author").relationship("author").has_empty_option(),
                TernaryFilter::make("is_featured").label("Featured"),
                TrashedFilter::make(),
            ])
            .bulk_actions(vec![delete_bulk_action().into()])
            .paginated([5, 10, 25])
    }
}
