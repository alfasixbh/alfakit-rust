use std::sync::Arc;

use alfakit::prelude::*;

/// Comments, nested under their post: `/admin/posts/{post}/comments`.
pub struct CommentResource;

impl Resource for CommentResource {
    fn slug(&self) -> &str {
        "comments"
    }

    fn model_label(&self) -> &str {
        "comment"
    }

    fn plural_model_label(&self) -> &str {
        "comments"
    }

    fn record_title_attribute(&self) -> Option<&str> {
        Some("body")
    }

    fn parent(&self) -> Option<ParentResource> {
        Some(ParentResource::new("posts", "comments"))
    }

    fn source(&self) -> Arc<dyn DataSource> {
        // Read under the post through this source, so its relationships work when nested.
        Arc::new(TableSource::new("comments").belongs_to("post", "posts", "post_id", "title"))
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new().schema(schema![Textarea::make("body").required().max_length(500)])
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new().columns(columns![
            TextColumn::make("body").searchable(),
            TextColumn::make("post.title").label("Post"),
            TextColumn::make("created_at").sortable()
        ])
    }
}
