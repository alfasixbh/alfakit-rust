//! Authentication pages as AlfaKit pages (`Alfakit/Page` with the `auth` layout), so an
//! application needs no sign-in page of its own: login, registration, password reset and the
//! profile page, as in PHP's `AlfaSix\Alfakit\Auth\Pages`. Their forms post to the panel's
//! action endpoint with a guest context token, like every other AlfaKit form.
//!
//! ```
//! # use alfakit::prelude::*;
//! # use alfakit::source::BoxFuture;
//! fn panel<User>(
//!     register: fn(Registration) -> BoxFuture<'static, laravel::Result<User>>,
//!     rename: fn(User, ProfileUpdate) -> BoxFuture<'static, laravel::Result<()>>,
//! ) -> Panel<User>
//! where
//!     User: HasPanelUser,
//!     for<'a> &'a User: Into<laravel::mail::Address>,
//! {
//!     Panel::<User>::new("admin")
//!         .login()
//!         .registration(register)
//!         .password_reset()
//!         .profile(rename)
//! }
//! ```
//!
//! Multi-factor authentication and email verification pages are not ported yet.

use std::sync::Arc;

use laravel::auth::{Passwords, ResetPasswordEmail};
use laravel::hash::Password;
use laravel::mail::Address;
use serde_json::{Map, Value, json};

use crate::i18n::Translator;
use crate::panel::{HasPanelUser, Panel};
use crate::source::BoxFuture;

/// The data of a new account, from the registration form (validated).
#[derive(Debug)]
pub struct Registration {
    pub name: String,
    pub email: String,
    /// The plain password: hash it when storing the user.
    pub password: Password,
}

/// A user's new name and email, from the profile form (validated).
#[derive(Debug, Clone)]
pub struct ProfileUpdate {
    pub name: String,
    pub email: String,
}

pub(crate) type Register<U> = Arc<dyn Fn(Registration) -> BoxFuture<'static, laravel::Result<U>> + Send + Sync>;
pub(crate) type UpdateProfile<U> = Arc<dyn Fn(U, ProfileUpdate) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;
/// Sends a reset link: the password broker, the email, and the reset page's URL (`?token=…&email=…` is appended).
pub(crate) type SendResetLink<U> = Arc<dyn Fn(Passwords<U>, String, String) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

/// The panel's authentication pages.
pub struct AuthOptions<U: HasPanelUser> {
    pub(crate) login: bool,
    pub(crate) login_slug: String,
    pub(crate) registration: Option<Register<U>>,
    pub(crate) password_reset: Option<SendResetLink<U>>,
    pub(crate) profile: Option<UpdateProfile<U>>,
    pub(crate) revealable_passwords: bool,
    pub(crate) users_table: String,
}

impl<U: HasPanelUser> Default for AuthOptions<U> {
    fn default() -> Self {
        Self {
            login: false,
            login_slug: "login".into(),
            registration: None,
            password_reset: None,
            profile: None,
            revealable_passwords: true,
            users_table: "users".into(),
        }
    }
}

impl<U: HasPanelUser> Panel<U> {
    /// The panel's own sign-in page at `/{panel}/login` (an AlfaKit page).
    #[must_use]
    pub fn login(mut self) -> Self {
        self.auth.login = true;
        self.login_url = None;
        self
    }

    /// The sign-in page's URL segment (`sign-in`).
    #[must_use]
    pub fn login_route_slug(mut self, slug: impl Into<String>) -> Self {
        self.auth.login_slug = slug.into().trim_matches('/').to_owned();
        self
    }

    /// Where guests sign in, for an application with a sign-in page of its own.
    #[must_use]
    pub fn login_url(mut self, url: impl Into<String>) -> Self {
        self.login_url = Some(url.into());
        self.auth.login = false;
        self
    }

    /// A registration page at `/{panel}/register`; `create` stores the new user, who is then
    /// signed in. The email must be unique in the users table ([`Panel::users_table`]).
    #[must_use]
    pub fn registration(mut self, create: impl Fn(Registration) -> BoxFuture<'static, laravel::Result<U>> + Send + Sync + 'static) -> Self {
        self.auth.registration = Some(Arc::new(create));
        self
    }

    /// The table registration and the profile page check email uniqueness in (`users`).
    #[must_use]
    pub fn users_table(mut self, table: impl Into<String>) -> Self {
        self.auth.users_table = table.into();
        self
    }

    /// "Forgot your password?" pages at `/{panel}/password-reset/request` and `/reset`,
    /// with Laravel Rust's password broker. The link email is queued (`mail::to(&user)`).
    #[must_use]
    pub fn password_reset(mut self) -> Self
    where
        for<'a> &'a U: Into<Address>,
    {
        self.auth.password_reset = Some(Arc::new(|passwords: Passwords<U>, email: String, reset_url: String| {
            Box::pin(async move {
                passwords
                    .send_reset_link_with(&email, async |user, token| {
                        let url = format!("{reset_url}?token={}&email={}", encode(&token), encode(&email));

                        laravel::mail::to(&user).queue(ResetPasswordEmail { url, token }).await
                    })
                    .await
            })
        }));
        self
    }

    /// The password reset pages with a sender of your own: it gets the password broker, the
    /// email typed in, and the reset page's URL (append `?token=…&email=…`), and usually calls
    /// `passwords.send_reset_link_with(…)`.
    #[must_use]
    pub fn password_reset_with(mut self, send: impl Fn(Passwords<U>, String, String) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync + 'static) -> Self {
        self.auth.password_reset = Some(Arc::new(send));
        self
    }

    /// A profile page at `/{panel}/profile` (name, email, password); `update` stores the
    /// new name and email. Password changes go through Laravel Rust's `Auth`.
    #[must_use]
    pub fn profile(mut self, update: impl Fn(U, ProfileUpdate) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync + 'static) -> Self {
        self.auth.profile = Some(Arc::new(update));
        self
    }

    /// `false`: password fields have no show/hide button.
    #[must_use]
    pub fn revealable_passwords(mut self, condition: bool) -> Self {
        self.auth.revealable_passwords = condition;
        self
    }
}

/// The context token's `page` of each auth page.
pub(crate) const LOGIN: &str = "AlfaSix\\Alfakit\\Auth\\Pages\\Login";
pub(crate) const REGISTER: &str = "AlfaSix\\Alfakit\\Auth\\Pages\\Register";
pub(crate) const REQUEST_PASSWORD_RESET: &str = "AlfaSix\\Alfakit\\Auth\\Pages\\RequestPasswordReset";
pub(crate) const RESET_PASSWORD: &str = "AlfaSix\\Alfakit\\Auth\\Pages\\ResetPassword";
pub(crate) const PROFILE: &str = "AlfaSix\\Alfakit\\Auth\\Pages\\EditProfile";

/// Whether a context token's page is a guest auth page (its actions need no user).
pub(crate) fn is_guest_page(page: &str) -> bool {
    [LOGIN, REGISTER, REQUEST_PASSWORD_RESET, RESET_PASSWORD].contains(&page)
}

fn text_input(key: &str, label: String, input_type: &str) -> Map<String, Value> {
    let mut input = Map::new();
    input.insert("type".into(), json!("TextInput"));
    input.insert("key".into(), json!(key));
    input.insert("label".into(), json!(label));
    input.insert("inputType".into(), json!(input_type));
    input
}

fn finish(mut input: Map<String, Value>, key: &str, extra: &[(&str, Value)]) -> Value {
    input.insert("name".into(), json!(key));
    input.insert("statePath".into(), json!(key));

    for (name, value) in extra {
        input.insert((*name).into(), value.clone());
    }

    Value::Object(input)
}

fn password(key: &str, label: String, revealable: bool) -> Map<String, Value> {
    let mut input = text_input(key, label, "password");

    if revealable {
        input.insert("revealable".into(), json!(true));
    }

    input
}

fn submit(name: &str, label: String) -> Value {
    json!({ "type": "Action", "name": name, "label": label, "color": "primary", "variant": "button", "hasModal": true, "hasAction": true, "extraAttributes": { "class": "w-full" } })
}

fn form(components: Vec<Value>, state: Value, actions: Vec<Value>, operation: &str) -> Value {
    json!({
        "type": "Form", "key": "form", "component": "form",
        "components": components, "state": state,
        "columns": { "default": 1, "lg": 1 },
        "actions": actions, "operation": operation,
    })
}

fn links(links: Vec<(String, String)>) -> Value {
    json!({ "type": "Links", "key": "links", "links": links.into_iter().map(|(label, url)| json!({ "label": label, "url": url })).collect::<Vec<_>>() })
}

fn page(class: &str, title: String, heading: String, subheading: Option<String>, content: Vec<Value>) -> Value {
    let mut page = json!({ "class": class, "layout": "auth", "title": title, "heading": heading });

    if let Some(subheading) = subheading {
        page["subheading"] = json!(subheading);
    }

    page["content"] = Value::Array(content);
    page
}

impl<U: HasPanelUser> Panel<U> {
    /// The sign-in page's `page` prop (without its context token).
    pub fn login_page(&self, t: &Translator) -> Value {
        let revealable = self.auth.revealable_passwords;
        let email = finish(text_input("email", t.t("auth.login.email", &[]), "email"), "email", &[
            ("autocomplete", json!("email")),
            ("required", json!(true)),
            ("autofocus", json!(true)),
            ("extraInputAttributes", json!({ "tabindex": 1 })),
        ]);

        let mut password_input = password("password", t.t("auth.login.password", &[]), false);
        if self.auth.password_reset.is_some() {
            password_input.insert("meta".into(), json!({ "hintUrl": self.url("password-reset/request") }));
        }
        password_input.insert("inputType".into(), json!("password"));
        if revealable {
            password_input.insert("revealable".into(), json!(true));
        }
        let mut extra = vec![("autocomplete", json!("current-password")), ("required", json!(true))];
        if self.auth.password_reset.is_some() {
            extra.push(("hint", json!(t.t("auth.login.forgot_password", &[]))));
        }
        extra.push(("extraInputAttributes", json!({ "tabindex": 2 })));
        let password_field = finish(password_input, "password", &extra);

        let remember = json!({ "type": "Checkbox", "key": "remember", "label": t.t("auth.login.remember", &[]), "inline": true, "name": "remember", "statePath": "remember" });

        let mut content = vec![form(
            vec![email, password_field, remember],
            json!({ "email": null, "password": null, "remember": false }),
            vec![submit("authenticate", t.t("auth.login.submit", &[]))],
            "create",
        )];

        if self.auth.registration.is_some() {
            content.push(links(vec![(t.t("auth.login.register", &[]), self.url("register"))]));
        }

        page(LOGIN, t.t("auth.login.title", &[]), t.t("auth.login.heading", &[]), None, content)
    }

    /// The registration page's `page` prop (without its context token).
    pub fn register_page(&self, t: &Translator) -> Value {
        let revealable = self.auth.revealable_passwords;
        let components = vec![
            finish(text_input("name", t.t("auth.register.name", &[]), "text"), "name", &[("maxLength", json!(255)), ("required", json!(true)), ("autofocus", json!(true))]),
            finish(text_input("email", t.t("auth.register.email", &[]), "email"), "email", &[("maxLength", json!(255)), ("required", json!(true))]),
            finish(password("password", t.t("auth.register.password", &[]), revealable), "password", &[("required", json!(true))]),
            finish(password("password_confirmation", t.t("auth.register.password_confirmation", &[]), revealable), "password_confirmation", &[("required", json!(true))]),
        ];
        let content = vec![
            form(components, json!({ "name": null, "email": null, "password": null, "password_confirmation": null }), vec![submit("register", t.t("auth.register.submit", &[]))], "create"),
            links(vec![(t.t("auth.register.login", &[]), self.login_page_url().unwrap_or_else(|| self.url("login")))]),
        ];

        page(REGISTER, t.t("auth.register.title", &[]), t.t("auth.register.heading", &[]), None, content)
    }

    /// The "forgot your password" page's `page` prop (without its context token).
    pub fn request_password_reset_page(&self, t: &Translator) -> Value {
        let email = finish(text_input("email", t.t("auth.password_reset.request.email", &[]), "email"), "email", &[
            ("autocomplete", json!("email")),
            ("required", json!(true)),
            ("autofocus", json!(true)),
        ]);
        let content = vec![
            form(vec![email], json!({ "email": null }), vec![submit("request", t.t("auth.password_reset.request.submit", &[]))], "create"),
            links(vec![(t.t("auth.password_reset.request.back", &[]), self.login_page_url().unwrap_or_else(|| self.url("login")))]),
        ];

        page(
            REQUEST_PASSWORD_RESET,
            t.t("auth.password_reset.request.title", &[]),
            t.t("auth.password_reset.request.heading", &[]),
            Some(t.t("auth.password_reset.request.description", &[])),
            content,
        )
    }

    /// The new password page's `page` prop for a reset link's token and email.
    pub fn reset_password_page(&self, t: &Translator, token: Option<&str>, email: Option<&str>) -> Value {
        let revealable = self.auth.revealable_passwords;
        let mut email_extra = vec![("required", json!(true))];
        if email.is_some() {
            email_extra.push(("readOnly", json!(true)));
        }
        let components = vec![
            json!({ "type": "Hidden", "key": "token", "name": "token", "statePath": "token" }),
            finish(text_input("email", t.t("auth.password_reset.reset.email", &[]), "email"), "email", &email_extra),
            finish(password("password", t.t("auth.password_reset.reset.password", &[]), revealable), "password", &[("required", json!(true)), ("autofocus", json!(true))]),
            finish(password("password_confirmation", t.t("auth.password_reset.reset.password_confirmation", &[]), revealable), "password_confirmation", &[("required", json!(true))]),
        ];
        let state = json!({ "token": token, "email": email, "password": null, "password_confirmation": null });

        page(
            RESET_PASSWORD,
            t.t("auth.password_reset.reset.title", &[]),
            t.t("auth.password_reset.reset.heading", &[]),
            None,
            vec![form(components, state, vec![submit("reset", t.t("auth.password_reset.reset.submit", &[]))], "create")],
        )
    }

    /// The profile page's `page` prop for the signed-in user (without its context token).
    pub fn profile_page(&self, t: &Translator, user: &crate::scope::PanelUser) -> Value {
        let revealable = self.auth.revealable_passwords;
        let components = vec![
            finish(text_input("name", t.t("auth.profile.name", &[]), "text"), "name", &[("maxLength", json!(255)), ("required", json!(true))]),
            finish(text_input("email", t.t("auth.profile.email", &[]), "email"), "email", &[("maxLength", json!(255)), ("required", json!(true))]),
            finish(password("password", t.t("auth.profile.password", &[]), revealable), "password", &[("helperText", json!(t.t("auth.profile.password_hint", &[])))]),
            finish(password("password_confirmation", t.t("auth.profile.password_confirmation", &[]), revealable), "password_confirmation", &[]),
            finish(password("current_password", t.t("auth.profile.current_password", &[]), revealable), "current_password", &[(
                "helperText",
                json!(t.t("auth.profile.current_password_hint", &[])),
            )]),
        ];
        let actions = vec![
            json!({ "type": "Action", "name": "save", "label": t.t("auth.profile.save", &[]), "color": "primary", "variant": "button", "hasModal": true, "hasAction": true, "keyBindings": ["mod+s"], "record": user.key }),
            json!({ "type": "Action", "name": "back", "label": t.t("auth.profile.back", &[]), "color": "gray", "variant": "button", "url": self.url(""), "record": user.key }),
        ];
        let state = json!({ "name": user.name, "email": user.email, "current_password": null });
        let title = t.t("auth.profile.title", &[]);
        let mut page = page(PROFILE, title.clone(), title, None, vec![form(components, state, actions, "edit")]);
        page["record"] = user.key.clone();

        page
    }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
