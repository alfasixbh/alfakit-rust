use crate::alfakit::{Column, Field, Resource};

/// The `posts` table, managed at `/admin/posts`.
pub struct PostResource;

impl Resource for PostResource {
    fn slug(&self) -> &'static str {
        "posts"
    }

    fn table(&self) -> &'static str {
        "posts"
    }

    fn model_label(&self) -> &'static str {
        "post"
    }

    fn plural_model_label(&self) -> &'static str {
        "posts"
    }

    fn title_column(&self) -> &'static str {
        "title"
    }

    fn columns(&self) -> Vec<Column> {
        vec![
            Column::text("title", "Title").sortable().searchable(),
            Column::text("status", "Status").sortable(),
            Column::text("updated_at", "Updated at").sortable(),
        ]
    }

    fn fields(&self) -> Vec<Field> {
        vec![
            Field::text_input("title", "Title").required().max_length(120),
            Field::textarea("body", "Body"),
            Field::select("status", "Status", &[("draft", "Draft"), ("review", "Review"), ("published", "Published")]).required(),
            Field::toggle("is_featured", "Is featured"),
        ]
    }
}
