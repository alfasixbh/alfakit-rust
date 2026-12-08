use std::sync::Arc;

use alfakit::actions::ActionItem;
use alfakit::prelude::*;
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
                        let posts = call.source.list(alfakit::source::ListQuery { page: 1, per_page: 1000, ..Default::default() }).await?;
                        let mut csv = String::from("id,title\n");

                        for post in posts.records {
                            csv.push_str(&format!("{},{}\n", post.key_string(), post.text("title").unwrap_or_default().replace(',', " ")));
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
        Table::new()
            .record_actions(vec![
                ActionItem::from(EditAction::make()),
                ActionItem::from(DeleteAction::make()),
                ActionGroup::make([
                Action::make("feature")
                    .label(|context: &ActionContext| {
                        if context.record.as_ref().and_then(|record| record.get("is_featured")).is_some_and(|featured| featured == &json!(1) || featured == &json!(true)) {
                            "Unfeature".to_owned()
                        } else {
                            "Feature".to_owned()
                        }
                    })
                    .icon("star")
                    .action(|call| {
                        Box::pin(async move {
                            let record = call.record.clone().ok_or_else(|| laravel::abort(404))?;
                            let featured = record.get("is_featured").is_some_and(|featured| featured == &json!(1) || featured == &json!(true));
                            let mut values = serde_json::Map::new();
                            values.insert("is_featured".into(), json!(!featured));
                            call.source.update(record.key, values).await?;

                            Ok(ActionOutcome::notify(if featured { "Unfeatured" } else { "Featured" }))
                        })
                    })
                    ,
                ReplicateAction::excluding(["is_featured"]),
            ])
            .label("More")
            .into(),
            ])
            .bulk_actions([BulkActionGroup::make([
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

                            call.notify(Notification::make().title(format!("Published {} posts", call.records.len())).success());

                            Ok(ActionOutcome::default())
                        })
                    }),
                DeleteBulkAction::make(),
            ])])
            .columns(columns![
                TextColumn::make("title").sortable().searchable(),
                TextColumn::make("status").sortable(),
                TextColumn::make("updated_at").sortable(),
            ])
            .paginated([10])
    }
}
