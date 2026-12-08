//! The application's panel at `/admin`, built with the `alfakit` crate.

mod posts;
mod showcase;

use alfakit::prelude::*;
use laravel::routing::Router;

use crate::models::User;

impl HasPanelUser for User {
    fn panel_user(&self) -> PanelUser {
        PanelUser { key: self.id.into(), name: self.name.clone(), email: self.email.clone(), avatar: None }
    }
}

pub fn routes(route: &mut Router) {
    Panel::<User>::new("admin")
        .brand("AlfaKit Rust")
        .login_url("/admin/login")
        .resource(posts::PostResource)
        .resource(showcase::ShowcaseResource)
        .routes(route);
}
