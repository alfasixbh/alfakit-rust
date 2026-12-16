use std::sync::Arc;

use alfakit::actions::ActionItem;
use alfakit::prelude::*;
use alfakit::relations;
use serde_json::json;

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

    /// An archived post is read-only: a policy that depends on the record, so its Edit and
    /// Delete actions are hidden on its row and pages.
    fn can(&self, ability: Ability, scope: &Scope) -> alfakit::source::BoxFuture<'_, bool> {
        let archived = scope
            .record
            .as_ref()
            .and_then(|record| record.get("status"))
            .is_some_and(|status| status == "archived");
        let allowed = !(archived && matches!(ability, Ability::Update | Ability::Delete));

        Box::pin(async move { allowed })
    }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(
            TableSource::new("posts")
                .soft_deletes()
                .belongs_to("author", "users", "author_id", "name")
                .cast("is_featured", Cast::Boolean)
                .has_many("comments", TableSource::new("comments"), "post_id")
                .belongs_to_many(
                    "tags",
                    TableSource::new("tags"),
                    "post_tag",
                    "post_id",
                    "tag_id",
                    "name",
                    &["note"],
                ),
        )
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new().schema(schema![
            Section::make("Post")
                .description("What readers see.")
                .icon("heroicon-o-document-text")
                .schema(schema![
                    TextInput::make("title").required().max_length(120),
                    Textarea::make("body"),
                ]),
            Section::make("Publishing").aside().schema(schema![
                Select::make("status")
                    .options([("draft", "Draft"), ("review", "Review"), ("published", "Published")])
                    .required(),
                Toggle::make("is_featured"),
            ]),
        ])
    }

    fn infolist(&self, _scope: &Scope) -> Option<Infolist> {
        let statuses = vec![
            EnumCase::new("draft", "Draft").color("gray").icon("pencil"),
            EnumCase::new("review", "In review").color("warning").icon("eye"),
            EnumCase::new("published", "Published")
                .color("success")
                .icon("circle-check"),
        ];

        let tabs = Tabs::make("Post").tabs(vec![
            Tab::make("Content").schema(schema![Section::make("Post").schema(schema![
                TextEntry::make("title").weight("bold"),
                TextEntry::make("body").column_span_full().placeholder("No body")
            ])]),
            Tab::make("Details")
                .icon("heroicon-o-information-circle")
                .schema(schema![
                    TextEntry::make("status").badge().enum_cases(statuses),
                    IconEntry::make("is_featured").boolean(),
                    TextEntry::make("created_at").date_time(None),
                    TextEntry::make("updated_at").since().date_time_tooltip(None),
                ]),
        ]);

        Some(Infolist::new().schema(schema![tabs]))
    }

    fn header_actions(&self, page: &str, _scope: &Scope) -> Vec<ActionItem> {
        if page != "list" {
            return vec![
                // Asks for the password (remembered for a minute) and runs at most twice a minute.
                Action::make("archive")
                    .label("Archive")
                    .icon("archive")
                    .color("warning")
                    .requires_password_confirmation(Some(1))
                    .rate_limit(2, 60)
                    .success_notification_title("Archived")
                    .action(|call| {
                        Box::pin(async move {
                            let record = call.record.clone().ok_or_else(|| laravel::abort(404))?;
                            let mut values = serde_json::Map::new();
                            values.insert("status".into(), json!("draft"));
                            call.source.update(record.key, values).await?;

                            Ok(ActionOutcome::default())
                        })
                    })
                    .into(),
                DeleteAction::make().into(),
            ];
        }

        vec![
            CreateAction::make().into(),
            // A file: the browser downloads it from a one-time link.
            Action::make("export")
                .label("Export CSV")
                .icon("download")
                .color("gray")
                .action(|call| {
                    Box::pin(async move {
                        let posts = call
                            .source
                            .list(alfakit::source::ListQuery {
                                page: 1,
                                per_page: 1000,
                                ..Default::default()
                            })
                            .await?;
                        let mut csv = String::from("id,title\n");

                        for post in posts.records {
                            csv.push_str(&format!(
                                "{},{}\n",
                                post.key_string(),
                                post.text("title").unwrap_or_default().replace(',', " ")
                            ));
                        }

                        call.download("posts.csv", "text/csv", csv.into_bytes());

                        Ok(ActionOutcome::default())
                    })
                })
                .into(),
            // A modal form: its validated data reaches the handler.
            Action::make("notify")
                .label("Send a notification")
                .icon("bell")
                .color("gray")
                .button()
                .form(schema![
                    TextInput::make("title").required().max_length(80),
                    Textarea::make("message"),
                ])
                .fill_form(json!({ "title": "Hello from the playground" }))
                .modal_description("It goes to your bell, and shows as a toast now.")
                .modal_submit_action_label("Send")
                .action(|call| {
                    Box::pin(async move {
                        let title = call.data["title"].as_str().unwrap_or_default().to_owned();
                        let mut notification = Notification::make().title(title.clone()).success();

                        if let Some(message) = call.data["message"].as_str().filter(|message| !message.is_empty()) {
                            notification = notification.body(message);
                        }

                        notification.send_to_database(call.scope.user.key.clone()).await?;
                        call.notify(Notification::make().title(format!("Sent: {title}")).success());

                        Ok(ActionOutcome::default())
                    })
                })
                .into(),
        ]
    }

    fn table(&self, _scope: &Scope) -> Table {
        let statuses = [
            ("draft", "Draft"),
            ("review", "Review"),
            ("published", "Published"),
            ("archived", "Archived"),
        ];

        Table::new()
            .columns(columns![
                TextColumn::make("title").sortable().searchable(),
                TextColumn::make("author.name")
                    .label("Author")
                    .sortable()
                    .searchable()
                    .placeholder("No author"),
                TextColumn::make("status")
                    .badge()
                    .sortable()
                    .color_using(|cell| match cell.text().as_str() {
                        "published" => Some("success".into()),
                        "review" => Some("warning".into()),
                        _ => Some("gray".into()),
                    }),
                ToggleColumn::make("is_featured").label("Featured"),
                TextColumn::make("updated_at").date_time().sortable().toggleable(),
            ])
            .filters(filters![
                SelectFilter::make("status").options(statuses).multiple(),
                SelectFilter::make("author")
                    .relationship("author")
                    .searchable()
                    .preload()
                    .has_empty_option(),
                TernaryFilter::make("is_featured").label("Featured"),
                TrashedFilter::make(),
            ])
            .paginated([5, 10, 25])
            .record_actions(vec![
                ActionItem::from(
                    Action::make("comments")
                        .label("Comments")
                        .icon("message-square")
                        .record_url(|record| {
                            record.map(|record| format!("/admin/posts/{}/comments", record.key_string()))
                        }),
                ),
                ActionItem::from(ViewAction::make()),
                ActionItem::from(EditAction::make()),
                ActionItem::from(DeleteAction::make()),
                ActionGroup::make([
                    Action::make("feature")
                        .label(|context: &ActionContext| {
                            if context
                                .record
                                .as_ref()
                                .and_then(|record| record.get("is_featured"))
                                .is_some_and(|featured| featured == &json!(1) || featured == &json!(true))
                            {
                                "Unfeature".to_owned()
                            } else {
                                "Feature".to_owned()
                            }
                        })
                        .icon("star")
                        .action(|call| {
                            Box::pin(async move {
                                let record = call.record.clone().ok_or_else(|| laravel::abort(404))?;
                                let featured = record
                                    .get("is_featured")
                                    .is_some_and(|featured| featured == &json!(1) || featured == &json!(true));
                                let mut values = serde_json::Map::new();
                                values.insert("is_featured".into(), json!(!featured));
                                call.source.update(record.key, values).await?;

                                Ok(ActionOutcome::notify(if featured { "Unfeatured" } else { "Featured" }))
                            })
                        }),
                    ReplicateAction::excluding(["is_featured"]),
                ])
                .label("More")
                .into(),
            ])
            .bulk_actions([
                ActionItem::from(DeleteBulkAction::make()),
                BulkActionGroup::make([
                    BulkAction::make("publish")
                        .label("Publish")
                        .icon("send")
                        .requires_confirmation()
                        .modal_description("The selected posts go live.")
                        .action(|call| {
                            Box::pin(async move {
                                for record in &call.records {
                                    let mut values = serde_json::Map::new();
                                    values.insert("status".into(), json!("published"));
                                    call.source.update(record.key.clone(), values).await?;
                                }

                                call.notify(
                                    Notification::make()
                                        .title(format!("Published {} posts", call.records.len()))
                                        .success(),
                                );

                                Ok(ActionOutcome::default())
                            })
                        }),
                    RestoreBulkAction::make(),
                    ForceDeleteBulkAction::make(),
                ])
                .into(),
            ])
    }

    fn header_widgets(&self) -> Vec<Arc<dyn Widget>> {
        let statuses = StatsOverviewWidget::make("posts-per-status").columns(3).stats(|_| {
            Box::pin(async move {
                let mut stats = Vec::new();

                for (status, label, color) in [
                    ("draft", "Drafts", "gray"),
                    ("review", "In review", "warning"),
                    ("published", "Published", "success"),
                ] {
                    let count = laravel::db::table("posts")
                        .filter(laravel::db::col("status").eq(status))
                        .count()
                        .await?;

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
                        .columns(columns![
                            TextColumn::make("body").searchable(),
                            TextColumn::make("created_at").sortable()
                        ])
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
