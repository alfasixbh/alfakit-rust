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
                .soft_deletes()
                .belongs_to("author", "users", "author_id", "name")
                .cast("is_featured", Cast::Boolean)
                .has_many("comments", TableSource::new("comments"), "post_id")
                .belongs_to_many("tags", TableSource::new("tags"), "post_tag", "post_id", "tag_id", "name", &["note"]),
        )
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
            .record_actions(vec![
                Action::make("comments")
                    .label("Comments")
                    .icon("message-square")
                    .record_url(|record| record.map(|record| format!("/admin/posts/{}/comments", record.key_string()))),
                Action::make("view").label("View").icon("eye").color("gray").record_url(|record| record.map(|record| format!("/admin/posts/{}", record.key_string()))),
                edit_action(|record| format!("/admin/posts/{}/edit", record.key_string())),
                delete_action(),
            ])
    }

    fn header_widgets(&self) -> Vec<Arc<dyn Widget>> {
        let statuses = StatsOverviewWidget::make("posts-per-status").columns(3).stats(|_| {
            Box::pin(async move {
                let mut stats = Vec::new();

                for (status, label, color) in [("draft", "Drafts", "gray"), ("review", "In review", "warning"), ("published", "Published", "success")] {
                    let count = laravel::db::table("posts").filter(laravel::db::col("status").eq(status)).count().await?;

                    stats.push(Stat::make(label, count).color(color));
                }

                Ok(stats)
            })
        });

        vec![Arc::new(statuses)]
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
