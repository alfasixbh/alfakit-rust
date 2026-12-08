//! The panel's Inertia middleware. It replaces the application's for the panel's routes, so
//! the panel renders in its own root view and shares only what the renderers read.

use laravel::inertia::{self, Props, RootPage};
use laravel::view::Html;

pub struct PanelInertia {
    pub root_view: String,
}

impl inertia::Middleware for PanelInertia {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view(self.root_view.as_str()).render()
    }

    async fn share(&self, _request: &laravel::http::Request) -> laravel::Result<Props> {
        Ok(Props::new())
    }
}
