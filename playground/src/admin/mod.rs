//! The application's panels, built with the `alfakit` crate: `/admin` (posts, English and
//! Arabic, every authentication page) and `/team` (a second panel with its own routes, tokens,
//! navigation and sign-in page).

mod comments;
mod dashboard;
mod drafts;
mod posts;
mod reports;
mod showcase;

use alfakit::prelude::*;
use laravel::db::{self, Values, col};
use laravel::mail::Address;
use laravel::model::create;
use laravel::routing::Router;

use crate::models::User;

impl HasPanelUser for User {
    fn panel_user(&self) -> PanelUser {
        PanelUser {
            key: self.id.into(),
            name: self.name.clone(),
            email: self.email.clone(),
            avatar: None,
        }
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email)
    }
}

/// Stores a new account from the registration page.
fn register(data: Registration) -> BoxFuture<'static, laravel::Result<User>> {
    Box::pin(async move {
        let hash = laravel::hash::make(&data.password).await?;

        create!(User {
            name: data.name,
            email: data.email,
            password: hash
        })
        .await
    })
}

/// Saves a new name and email from the profile page.
fn update_profile(user: User, update: ProfileUpdate) -> BoxFuture<'static, laravel::Result<()>> {
    Box::pin(async move {
        db::table("users")
            .filter(col("id").eq(user.id as i64))
            .update(
                Values::new()
                    .set("name", update.name)
                    .set("email", update.email)
                    .set("updated_at", laravel::now()),
            )
            .await?;

        Ok(())
    })
}

/// `demo`: the public demo (`DEMO.md`). One account is shared by every visitor, so there is no
/// registration, password reset or profile page (a visitor could change its email or password
/// and lock everyone else out); the login page shows the sign-in, and the sidebar the minutes
/// until the hourly reset.
pub fn routes(route: &mut Router, demo: bool) {
    let mut admin = Panel::<User>::new("admin").brand("AlfaKit Rust").login();

    admin = if demo {
        admin
            .slot("auth.login.form.before", crate::demo::login_hint)
            .slot("sidebar.footer", crate::demo::reset_note)
    } else {
        admin.registration(register).password_reset().profile(update_profile)
    };

    admin
        .locales(["en", "ar"])
        .navigation_groups(["Content"])
        .user_menu_items([MenuItem::make("Team panel").icon("users").url("/team")])
        .dashboard(dashboard::dashboard())
        .database_notifications()
        .page(reports::Reports)
        .resource(posts::PostResource)
        .resource(comments::CommentResource)
        .resource(drafts::DraftResource)
        .resource(showcase::ShowcaseResource)
        .routes(route);

    let mut team = Panel::<User>::new("team")
        .brand("Team")
        .theme("alfakit")
        .login()
        .colors([("primary", "#0f766e")]);

    if demo {
        team = team
            .slot("auth.login.form.before", crate::demo::login_hint)
            .slot("sidebar.footer", crate::demo::reset_note);
    }

    team.resource(posts::PostResource).routes(route);
}
