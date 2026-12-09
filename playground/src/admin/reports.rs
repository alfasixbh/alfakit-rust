//! A custom page at `/admin/reports`: a heading, a header action and schema content.

use alfakit::prelude::*;
use serde_json::{Value, json};

pub struct Reports;

impl Page for Reports {
    fn slug(&self) -> &str {
        "reports"
    }

    fn title(&self, _scope: &Scope) -> String {
        "Reports".into()
    }

    fn subheading(&self, _scope: &Scope) -> Option<String> {
        Some("Monthly figures".into())
    }

    fn navigation_icon(&self) -> Option<&str> {
        Some("chart-bar")
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Content")
    }

    fn navigation_sort(&self) -> i32 {
        5
    }

    fn navigation_badge(&self, _scope: &Scope) -> Option<Value> {
        Some(json!(3))
    }

    fn header_actions(&self, _scope: &Scope) -> Vec<Action> {
        vec![
            Action::make("refresh")
                .label("Refresh")
                .icon("refresh-cw")
                .action(|_call| Box::pin(async { Ok(ActionOutcome::notify("Refreshed")) })),
        ]
    }

    fn content(&self, _scope: &Scope) -> BoxFuture<'_, laravel::Result<Vec<Value>>> {
        // A schema block with a section and text (the same JSON as PHP's `Section` and `Text`).
        let block = json!({
            "type": "Schema",
            "key": "content",
            "components": [{
                "type": "Section", "key": "section-0", "label": "Summary", "heading": "Summary", "headingLevel": 2,
                "description": "This month", "columns": { "default": 1, "lg": 2 }, "columnSpan": { "default": "full" },
                "schema": [{ "type": "Text", "key": "section-0.text-0", "content": "Revenue is up 12%." }],
            }],
        });

        Box::pin(async move { Ok(vec![block]) })
    }
}
