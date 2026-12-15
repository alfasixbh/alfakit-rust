use std::sync::Arc;

use alfakit::prelude::*;

/// The posts again at `/admin/drafts`, with a wizard to create one and tabs to edit it: the
/// layout components in a real form.
pub struct DraftResource;

impl Resource for DraftResource {
    fn slug(&self) -> &str {
        "drafts"
    }

    fn model_label(&self) -> &str {
        "draft"
    }

    fn plural_model_label(&self) -> &str {
        "drafts"
    }

    fn navigation_icon(&self) -> &str {
        "notebook-pen"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("title")
    }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(TableSource::new("posts"))
    }

    /// The create page is a wizard (PHP's `HasWizard`): Create shows on the last step only.
    fn has_wizard(&self, page: &str) -> bool {
        page == "create"
    }

    fn form(&self, scope: &Scope) -> Form {
        let content = || {
            schema![
                TextInput::make("title").required().max_length(120),
                Textarea::make("body")
            ]
        };
        let publishing = || {
            schema![
                Select::make("status")
                    .options([("draft", "Draft"), ("review", "Review"), ("published", "Published")])
                    .required(),
                Toggle::make("is_featured"),
            ]
        };

        if scope.operation == Some(Operation::Create) {
            return Form::new().schema(schema![Wizard::make(vec![
                Step::make("Content")
                    .description("Title and text")
                    .icon("heroicon-o-pencil-square")
                    .schema(content()),
                Step::make("Publishing").description("Status").schema(publishing()),
            ])]);
        }

        Form::new().schema(schema![Tabs::make("Draft").tabs(vec![
            Tab::make("Content").schema(schema![Section::make("Text").schema(content())]),
            Tab::make("Publishing").badge("2").schema(publishing()),
        ])])
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
            .columns(columns![
                TextColumn::make("title").sortable().searchable(),
                TextColumn::make("status")
            ])
            .paginated([10])
    }
}
