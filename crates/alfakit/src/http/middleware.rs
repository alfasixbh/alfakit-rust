//! The panel's own middleware: who and in which language ([`PanelVisit`]), the sign-in check
//! of pages for users ([`PanelAuthenticate`]), which sends guests to this panel's login, and the
//! CSRF check with the status the renderers expect for an expired page ([`PanelForgery`]).

use std::sync::Arc;

use laravel::http::Next;
use laravel::http::middleware::{PreventRequestForgery, TokenMismatch};
use laravel::http::{IntoResponse, Json, Redirect, Request, Response, StatusCode};
use serde_json::json;

use crate::localization::SESSION_KEY;
use crate::panel::{HasPanelUser, Panel, Visit};

/// The session key Laravel Rust's `Redirect::intended` reads.
pub(crate) const INTENDED: &str = "url.intended";

/// Finds the signed-in user and the request's language, and adds a [`Visit`] to the request.
pub struct PanelVisit<U: HasPanelUser> {
    pub panel: Arc<Panel<U>>,
}

impl<U: HasPanelUser> laravel::http::Middleware for PanelVisit<U> {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let user = request.user::<U>().await?.map(|user| user.panel_user());
        let session = request.session().ok().cloned();
        let picked = session.as_ref().and_then(|session| session.get::<String>(SESSION_KEY));
        let locale = self.panel.localization.resolve(picked.as_deref(), request.header("accept-language"));
        let visit = Visit {
            user,
            locale,
            path: request.path().to_owned(),
            csrf: session.map(|session| session.token()).unwrap_or_default(),
        };

        request.extensions_mut().insert(visit);

        Ok(next.run(request).await)
    }
}

/// Lets signed-in users through. A guest is sent to the panel's sign-in page (a `GET` is
/// remembered for after signing in); a JSON request gets a `401`, and a panel without a
/// sign-in page a `403`.
pub struct PanelAuthenticate {
    pub login: Option<String>,
}

impl laravel::http::Middleware for PanelAuthenticate {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if request.extension::<Visit>().is_some_and(|visit| visit.user.is_some()) {
            return Ok(next.run(request).await);
        }

        if request.header("x-inertia").is_none() && request.wants_json() {
            return Ok((StatusCode::UNAUTHORIZED, Json(json!({ "message": "Unauthenticated." }))).into_response());
        }

        let Some(login) = &self.login else {
            return Err(laravel::abort(403));
        };

        if request.method() == laravel::http::Method::GET
            && let Ok(session) = request.session()
        {
            session.put(INTENDED, request.full_url());
        }

        Ok(Redirect::to(login.as_str()).into_response())
    }
}

/// The status the renderers reload an expired page on (`PAGE_EXPIRED_STATUS` in
/// `@alfakit/core`), as Laravel answers a CSRF token mismatch.
const PAGE_EXPIRED: u16 = 419;

/// Laravel Rust's CSRF check ([`PreventRequestForgery`]) for the panel's routes, answering a
/// token mismatch with `419` like Laravel instead of Laravel Rust's `403`: the renderers reload
/// the page on a `419` (a fresh token), while a `403` would show "not allowed". The panel's
/// routes opt out of the `web` group's own check and run this one in its place.
pub struct PanelForgery;

impl laravel::http::Middleware for PanelForgery {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        match PreventRequestForgery::new().handle(request, next).await {
            Err(error) if error.is::<TokenMismatch>() => {
                let status = StatusCode::from_u16(PAGE_EXPIRED).unwrap_or(StatusCode::FORBIDDEN);

                Ok((status, [("x-csrf-error", "token-mismatch")], Json(json!({ "message": "CSRF token mismatch." }))).into_response())
            }
            other => other,
        }
    }
}

