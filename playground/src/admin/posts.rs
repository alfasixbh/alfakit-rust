use std::sync::Arc;

use alfakit::prelude::*;
use alfakit::relations;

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
        Arc::new(
            TableSource::new("posts")
                .has_many("comments", TableSource::new("comments"), "post_id")
                .belongs_to_many("tags", TableSource::new("tags"), "post_tag", "post_id", "tag_id", "name", &["note"]),
        )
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

    fn relations(&self) -> Vec<RelationManager> {
        vec![
            RelationManager::make("comments")
                .model_labels("comment", "comments")
                .record_title_attribute("body")
                .form(|_| Form::new().schema(schema![Textarea::make("body").required().max_length(500)]))
                .table(|_| {
                    Table::new()
                        .columns(columns![TextColumn::make("body").searchable(), TextColumn::make("created_at").sortable()])
                        .header_actions(vec![relations::create_action("comment")])
                        .record_actions(vec![relations::edit_action(), relations::delete_action()])
                        .paginated([5, 10])
                }),
            RelationManager::make("tags")
                .model_labels("tag", "tags")
                .record_title_attribute("name")
                .form(|_| Form::new().schema(schema![TextInput::make("name").required().max_length(40)]))
                .table(|_| {
                    Table::new()
                        .columns(columns![TextColumn::make("name"), TextColumn::make("note")])
                        .header_actions(vec![relations::attach_action(), relations::create_action("tag")])
                        .record_actions(vec![relations::detach_action()])
                }),
        ]
    }
}
