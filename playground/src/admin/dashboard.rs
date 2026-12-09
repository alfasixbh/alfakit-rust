//! The panel's dashboard: post stats, a chart of posts per status with a filter, and the latest
//! posts, filtered by status from a form above the widgets.

use std::sync::Arc;

use alfakit::prelude::*;
use laravel::db::{self, col};
use serde_json::json;

const STATUSES: [(&str, &str); 3] = [("draft", "Draft"), ("review", "Review"), ("published", "Published")];

/// Posts, optionally of the dashboard's status filter.
fn posts(ctx: &WidgetContext) -> db::Builder {
    let query = db::table("posts");

    match ctx.page_filter("status") {
        Some(status) => query.filter(col("status").eq(status)),
        None => query,
    }
}

pub fn dashboard() -> Dashboard {
    let stats = StatsOverviewWidget::make("post-stats")
        .heading("Posts")
        .polling_interval("30s")
        .columns(3)
        .stats(|ctx| {
            Box::pin(async move {
                let total = posts(&ctx).count().await?;
                let featured = posts(&ctx).filter(col("is_featured").eq(true)).count().await?;
                let comments = db::table("comments").count().await?;

                Ok(vec![
                    Stat::make("Posts", total)
                        .description("All time")
                        .description_icon("file-text")
                        .color("primary")
                        .chart([3, 5, 2, 8, 6]),
                    Stat::make("Featured", featured)
                        .description("On the front page")
                        .color("success")
                        .icon("star"),
                    Stat::make("Comments", comments)
                        .description("Across all posts")
                        .icon("message-square"),
                ])
            })
        });

    let chart = ChartWidget::make("posts-by-status", "bar")
        .heading("Posts per status")
        .description("Of the selected period")
        .filters([("all", "All time"), ("featured", "Featured only")])
        .data(|ctx| {
            Box::pin(async move {
                let mut counts = Vec::new();

                for (status, _) in STATUSES {
                    let mut query = db::table("posts").filter(col("status").eq(status));

                    if ctx.filter.as_deref() == Some("featured") {
                        query = query.filter(col("is_featured").eq(true));
                    }

                    counts.push(query.count().await?);
                }

                Ok(json!({ "datasets": [{ "label": "Posts", "data": counts }], "labels": STATUSES.map(|(_, label)| label) }))
            })
        });

    let latest = TableWidget::make("latest-posts")
        .heading("Latest posts")
        .model_labels("post", "posts")
        .column_span(1)
        .source(Arc::new(TableSource::new("posts")))
        .table(|_| {
            Table::new()
                .columns(columns![
                    TextColumn::make("title").searchable().sortable(),
                    TextColumn::make("status").badge()
                ])
                .default_sort("id", "desc")
                .paginated([5])
        });

    Dashboard::new()
        .columns(2)
        .widgets(vec![Arc::new(stats), Arc::new(chart), Arc::new(latest)])
        .filters_form(|_| Form::new().schema(schema![Select::make("status").options(STATUSES)]))
}
