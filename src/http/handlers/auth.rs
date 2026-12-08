//! Signing in to the panel. The page is a React component of the app's own
//! (`resources/js/pages/Auth/Login.tsx`); AlfaKit renders everything after it.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;

#[laravel::auth::page(login)]
pub async fn show() -> Page {
    inertia::render("Auth/Login", props! { brand => "AlfaKit Rust" })
}

#[laravel::input]
#[validate(anyone)]
pub struct Credentials {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: String,
    remember: Option<bool>,
}

pub async fn store(auth: Auth<User>, Valid(credentials): Valid<Credentials>) -> laravel::Result<Redirect> {
    let password = Password::from(credentials.password);

    auth.attempt(&credentials.email, &password).remember(credentials.remember.unwrap_or(false)).await?;

    Ok(Redirect::to("/admin"))
}
