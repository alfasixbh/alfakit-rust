//! The public demo (`DEMO.md`), on when `DEMO_MODE=true`: the shared sign-in shown on the login
//! page, the minutes until the hourly reset in the sidebar, the maintenance page while
//! `demo:reset` rebuilds the database, and the rate limits on writes and uploads.
//!
//! The demo's text is in `lang/demo.json` (English and Arabic, the panel's languages).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alfakit::Visit;
use alfakit::html::escape;
use alfakit::i18n::select_plural;
use laravel::http::middleware::Throttle;
use laravel::http::{IntoResponse, Method, Next, Request, Response, StatusCode, middleware};
use laravel::rate_limit::Limit;
use serde_json::Value;

/// The shared account every visitor signs in with.
pub const EMAIL: &str = "demo@alfakit.dev";
pub const PASSWORD: &str = "password";

/// How long the maintenance page asks browsers to wait before trying again, in seconds.
const RETRY_AFTER: u64 = 5;

/// A maintenance flag older than this is left over from a reset that crashed: ignored.
const STALE_FLAG: Duration = Duration::from_secs(10 * 60);

/// The flag `demo:reset` holds while it rebuilds the database (the cache is in the database,
/// so the flag is a file).
pub fn maintenance_flag() -> PathBuf {
    laravel::config().app.storage_path("framework/demo-reset")
}

/// Whether a reset is running: the flag exists and is recent.
pub fn under_maintenance() -> bool {
    std::fs::metadata(maintenance_flag())
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified.elapsed().map_or(true, |age| age < STALE_FLAG))
}

fn lines() -> &'static HashMap<String, Value> {
    static LINES: OnceLock<HashMap<String, Value>> = OnceLock::new();

    LINES.get_or_init(|| serde_json::from_str(include_str!("../../lang/demo.json")).expect("lang/demo.json is JSON"))
}

/// A line of `lang/demo.json` in the language (`ar`), else in English, with `:name` replaced.
pub fn t(language: &str, key: &str, replace: &[(&str, &str)]) -> String {
    let find = |language: &str| {
        key.split('.')
            .try_fold(lines().get(language)?, |value, part| value.get(part))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let line = find(language).or_else(|| find("en")).unwrap_or_else(|| key.to_owned());

    replace
        .iter()
        .fold(line, |line, (name, value)| line.replace(&format!(":{name}"), value))
}

/// A plural line (`{1} …|[2,*] … :count …`) for `count`.
pub fn choice(language: &str, key: &str, count: i64) -> String {
    let line = t(language, key, &[]);

    select_plural(&line, count, language).replace(":count", &count.to_string())
}

/// Minutes until the next reset, which runs at the start of every hour (server clock).
pub fn minutes_until_reset(now: SystemTime) -> i64 {
    let minute = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| (elapsed.as_secs() / 60) % 60);

    60 - minute as i64
}

fn code(text: &str) -> String {
    format!(
        r#"<code dir="ltr" class="rounded bg-background px-1.5 py-0.5 font-mono text-xs text-foreground">{}</code>"#,
        escape(text)
    )
}

/// The `auth.login.form.before` slot: the demo sign-in, and a button that fills it in.
pub fn login_hint(visit: &Visit) -> Option<String> {
    let language = visit.locale.language();
    let hint = t(
        language,
        "login.hint",
        &[("email", &code(EMAIL)), ("password", &code(PASSWORD))],
    );
    // Sets the inputs through the native setter and fires `input`, so the form's state follows.
    let fill = format!(
        "(function(){{var f=function(n,v){{var i=document.querySelector('input[name=\"'+n+'\"]');if(!i)return;var s=Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype,'value').set;s.call(i,v);i.dispatchEvent(new Event('input',{{bubbles:true}}));i.dispatchEvent(new Event('change',{{bubbles:true}}));}};f('email','{EMAIL}');f('password','{PASSWORD}');}})()"
    );

    Some(format!(
        r#"<div data-demo="login-hint" class="mb-6 rounded-xl border border-primary/30 bg-primary/5 p-4 text-start text-sm"><p class="font-semibold text-foreground">{}</p><p class="mt-1 text-muted-foreground">{hint}</p><button type="button" class="mt-3 inline-flex h-8 items-center rounded-md bg-primary px-3 text-xs font-medium text-primary-foreground shadow-xs hover:bg-primary/90" onclick="{}">{}</button></div>"#,
        escape(&t(language, "login.heading", &[])),
        escape(&fill),
        escape(&t(language, "login.fill", &[])),
    ))
}

/// The `sidebar.footer` slot of signed-in users: the minutes until the data resets.
pub fn reset_note(visit: &Visit) -> Option<String> {
    visit.user.as_ref()?;
    let language = visit.locale.language();
    let minutes = minutes_until_reset(SystemTime::now());

    Some(format!(
        r#"<div data-demo="reset-note" class="mx-2 mb-2 rounded-lg border border-border bg-muted/50 px-3 py-2 text-xs text-muted-foreground"><p class="font-medium text-foreground">{}</p><p class="mt-0.5">{}</p></div>"#,
        escape(&choice(language, "reset.minutes", minutes)),
        escape(&t(language, "reset.note", &[])),
    ))
}

/// The page visitors see while `demo:reset` runs: a `503` that reloads itself.
fn maintenance_page(request: &Request) -> Response {
    let language = if request
        .header("accept-language")
        .is_some_and(|accept| accept.trim_start().starts_with("ar"))
    {
        "ar"
    } else {
        "en"
    };
    let direction = if language == "ar" { "rtl" } else { "ltr" };
    let title = escape(&t(language, "maintenance.title", &[]));
    let body = escape(&t(language, "maintenance.body", &[]));
    let html = format!(
        r#"<!DOCTYPE html><html lang="{language}" dir="{direction}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta http-equiv="refresh" content="{RETRY_AFTER}"><title>{title}</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;font-family:system-ui,sans-serif;background:#f8f7f4;color:#1b2a41}}main{{max-width:28rem;padding:2rem;text-align:center}}h1{{font-size:1.5rem;margin:0 0 .5rem}}p{{margin:0;color:#52606d;line-height:1.5}}</style></head><body><main><h1>{title}</h1><p>{body}</p></main></body></html>"#
    );

    let mut response = (StatusCode::SERVICE_UNAVAILABLE, laravel::view::Html::raw(html)).into_response();
    response
        .headers_mut()
        .insert("retry-after", RETRY_AFTER.to_string().parse().expect("a header value"));

    response
}

/// While `demo:reset` runs, every request but the health check gets the maintenance page.
#[middleware]
pub async fn maintenance(request: Request, next: Next) -> Response {
    if request.path() != "/up" && under_maintenance() {
        return maintenance_page(&request);
    }

    next.run(request).await
}

/// Rate limits for a shared account: per visitor address (every visitor is the same user, so
/// the user's key would share one budget), on writes only, tighter on uploads.
#[middleware]
pub async fn throttle_writes(request: Request, next: Next) -> laravel::Result<Response> {
    if matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(next.run(request).await);
    }

    let visitor = request.ip().to_string();

    if request.path().ends_with("/_alfakit/uploads") {
        return Throttle::per_minute(20)
            .and(Limit::per_hour(100))
            .bucket("demo-uploads")
            .by(visitor)
            .handle(request, next)
            .await;
    }

    Throttle::per_minute(90)
        .and(Limit::per_hour(1500))
        .bucket("demo-writes")
        .by(visitor)
        .handle(request, next)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reset_is_at_the_start_of_each_hour() {
        let at = |seconds: u64| UNIX_EPOCH + Duration::from_secs(seconds);

        assert_eq!(minutes_until_reset(at(0)), 60);
        assert_eq!(minutes_until_reset(at(59)), 60);
        assert_eq!(minutes_until_reset(at(60 * 59 + 30)), 1);
        assert_eq!(minutes_until_reset(at(3600 + 60 * 15)), 45);
    }

    #[test]
    fn lines_fall_back_to_english_and_pick_plural_forms() {
        assert_eq!(choice("en", "reset.minutes", 1), "The demo data resets in 1 minute.");
        assert_eq!(choice("en", "reset.minutes", 45), "The demo data resets in 45 minutes.");
        assert_eq!(t("fr", "maintenance.title", &[]), "Back shortly");
        assert!(t("ar", "login.hint", &[("email", EMAIL)]).contains(EMAIL));
    }
}
