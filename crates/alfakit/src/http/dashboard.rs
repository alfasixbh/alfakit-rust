//! The dashboard page, its filters (form or slide-over, kept in the session or the URL), and
//! the widgets above and below a resource's list.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::axum::http::HeaderMap;
use laravel::http::{IntoResponse, Json, Redirect, Response};
use laravel::inertia::{Inertia, Prop};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::ActionOutcome;
use crate::forms::Form;
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::scope::{Operation, Scope};
use crate::token::Context;
use crate::widgets::dashboard::{applied, text};
use crate::widgets::{self, Dashboard, FiltersLayout, LAZY_PROP, POLL_PROP, Render, Widget, WidgetContext};

/// The page name in the dashboard's context token.
pub(super) const PAGE: &str = "dashboard";

type Extra = Vec<(&'static str, Prop)>;

/// Whether a partial reload asks for `prop` (a full visit asks for everything).
pub(super) fn wants(headers: &HeaderMap, prop: &str) -> bool {
    match headers.get("x-inertia-partial-data").and_then(|value| value.to_str().ok()) {
        Some(only) => only.split(',').any(|name| name.trim() == prop),
        None => true,
    }
}

/// The deferred `alfakitLazy` prop (when a widget is lazy) and the optional
/// `alfakitPoll` prop of a page's widget lists.
fn widget_props(lists: Vec<Vec<Arc<dyn Widget>>>, ctx: &WidgetContext, headers: &HeaderMap) -> Extra {
    let mut extra = Extra::new();
    let lists = Arc::new(lists);
    let borrowed: Vec<&[Arc<dyn Widget>]> = lists.iter().map(Vec::as_slice).collect();

    // Also on partial reloads: the one that loads the lazy widgets asks for this prop (a
    // deferred prop is only resolved when asked for).
    if widgets::has_lazy(&borrowed, &ctx.scope) {
        let (lists, ctx) = (lists.clone(), ctx.clone());

        extra.push((
            LAZY_PROP,
            laravel::inertia::try_lazy(move || async move {
                let borrowed: Vec<&[Arc<dyn Widget>]> = lists.iter().map(Vec::as_slice).collect();

                widgets::lazy_components(&borrowed, &ctx).await
            })
            .group(LAZY_PROP),
        ));
    }

    let targets = widgets::poll_targets(headers);

    if !targets.is_empty() {
        let ctx = ctx.clone();

        extra.push((
            POLL_PROP,
            laravel::inertia::try_lazy(move || async move {
                let borrowed: Vec<&[Arc<dyn Widget>]> = lists.iter().map(Vec::as_slice).collect();

                widgets::poll_components(&borrowed, &targets, &ctx).await
            })
            .optional(),
        ));
    }

    extra
}

/// The filters the dashboard's widgets read: the session's, or the URL's.
fn current_filters(panel_id: &str, board: &Dashboard, form: &Form, scope: &Scope, session: &Session, query: &HashMap<String, String>) -> Map<String, Value> {
    if board.filters_in_session {
        return session.get::<Map<String, Value>>(&Dashboard::session_key(panel_id)).unwrap_or_default();
    }

    let fields: Vec<String> = form.default_state(scope).keys().cloned().collect();

    Dashboard::query_filters(query, &fields)
}

/// `GET /admin`: the dashboard.
pub(super) async fn show<U: HasPanelUser>(
    panel: &Arc<Panel<U>>,
    board: &Arc<Dashboard>,
    session: Session,
    visit: &Visit,
    headers: &HeaderMap,
    query: HashMap<String, String>,
) -> laravel::Result<Response> {
    let scope = super::scope_for(panel, visit);
    let form_scope = scope.clone().with_operation(Operation::Create);
    let filters = board.filters_form_for(&form_scope);
    let stored = filters.as_ref().map(|(_, form)| current_filters(&panel.id, board, form, &form_scope, &session, &query)).unwrap_or_default();
    let ctx = WidgetContext::new(scope.clone()).with_query(query.clone()).with_page_filters(stored.clone());
    let render = Render::for_request(headers);
    let mut content = Vec::new();
    let mut header_actions = Vec::new();

    if wants(headers, "page") {
        match &filters {
            Some((FiltersLayout::Form, form)) => {
                let mut state = form.default_state(&form_scope);

                for (key, value) in &stored {
                    if state.contains_key(key) {
                        state.insert(key.clone(), value.clone());
                    }
                }

                let mut actions = vec![
                    json!({ "type": "Action", "name": "applyFilters", "label": scope.t(text::APPLY), "icon": "filter", "iconPosition": "before", "color": "primary", "variant": "button", "hasModal": true, "hasAction": true }),
                ];

                if !stored.is_empty() {
                    actions.push(json!({ "type": "Action", "name": "resetFilters", "label": scope.t(text::RESET), "color": "gray", "variant": "ghost", "hasAction": true }));
                }

                content.push(form.block(&form_scope, "create", state, actions));
            }
            Some((FiltersLayout::Action, _)) => {
                let mut action = json!({ "type": "Action", "name": "filter", "label": scope.t(text::FILTER), "icon": "filter", "iconPosition": "before", "color": "gray", "variant": "button" });
                let count = applied(&stored).len();

                if count > 0 {
                    action["badge"] = json!(count);
                }

                action["hasModal"] = json!(true);
                action["hasAction"] = json!(true);
                header_actions.push(action);
            }
            None => {}
        }

        for (key, list, columns) in
            [("headerWidgets", &board.header_widgets, &board.header_columns), ("widgets", &board.widgets, &board.columns), ("footerWidgets", &board.footer_widgets, &board.footer_columns)]
        {
            if let Some(grid) = widgets::grid(key, columns, list, &ctx, render).await? {
                content.push(grid);
            }
        }
    }

    // The dashboard's own content blocks come first, then the widgets.
    if wants(headers, "page")
        && let Some(blocks) = &board.content
    {
        let mut blocks = blocks(scope.clone()).await?;
        blocks.append(&mut content);
        content = blocks;
    }

    let title = board.title_for(&scope);
    let mut page = json!({ "class": PAGE, "layout": "app", "title": title, "heading": title });

    if !header_actions.is_empty() {
        page["headerActions"] = Value::Array(header_actions);
    }

    page["content"] = Value::Array(content);
    page["token"] = json!(Context::new(&panel.id, None, PAGE, None, super::user_key(visit)).seal()?);

    let lists = board.lists().iter().map(|list| list.to_vec()).collect();
    let extra = widget_props(lists, &ctx, headers);

    super::render_with(panel, &session, visit, page, extra).await
}

/// The list page's content with its header and footer widgets, and their props.
pub(super) async fn list_widgets(
    scope: &Scope,
    headers: &HeaderMap,
    query: HashMap<String, String>,
    header: Vec<Arc<dyn Widget>>,
    footer: Vec<Arc<dyn Widget>>,
    table: Value,
) -> laravel::Result<(Vec<Value>, Extra)> {
    if header.is_empty() && footer.is_empty() {
        return Ok((vec![table], Extra::new()));
    }

    let ctx = WidgetContext::new(scope.clone()).with_query(query);
    let render = Render::for_request(headers);
    let columns = json!(2);
    let mut content = Vec::new();
    // The lazy load and polls do not ask for the page: its widgets are not rendered for them.
    let rendered = wants(headers, "page");

    if rendered && let Some(grid) = widgets::grid("headerWidgets", &columns, &header, &ctx, render).await? {
        content.push(grid);
    }

    content.push(table);

    if rendered && let Some(grid) = widgets::grid("footerWidgets", &columns, &footer, &ctx, render).await? {
        content.push(grid);
    }

    Ok((content, widget_props(vec![header, footer], &ctx, headers)))
}

/// `POST _alfakit/actions` on the dashboard: apply or reset its filters.
pub(super) async fn action<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: Session, inertia: Inertia, headers: HeaderMap, body: Value) -> laravel::Result<Response> {
    let board = panel.dashboard.clone().or_abort(404)?;
    let scope = super::scope_for(panel, visit).with_operation(Operation::Create);
    let (layout, form) = board.filters_form_for(&scope).or_abort(404)?;
    let name = body["action"].as_str().unwrap_or_default().to_owned();
    let key = Dashboard::session_key(&panel.id);
    let referer = headers.get("referer").and_then(|value| value.to_str().ok()).map(str::to_owned).unwrap_or_else(|| panel.url(""));

    let values = match (layout, name.as_str()) {
        (FiltersLayout::Form, "applyFilters") | (FiltersLayout::Action, "filter") => {
            let data = body["data"].as_object().cloned().unwrap_or_default();
            let scope = scope.with_state(data.clone());

            match form.validated(&data, &scope).await? {
                Ok(values) => Some(values),
                Err(errors) => return Ok(super::actions::back_with_errors(&session, &inertia, errors)),
            }
        }
        (FiltersLayout::Form, "resetFilters") | (FiltersLayout::Action, "resetFilters" | "filter>resetFilters") => None,
        _ => return Err(laravel::abort(404)),
    };

    super::notify(&inertia, &name, &ActionOutcome::default());

    if board.filters_in_session {
        match values {
            Some(values) => session.put(&key, Value::Object(values)),
            None => session.forget(&key),
        }

        return Ok(inertia.back().into_response());
    }

    // Filters kept in the URL: back to the dashboard with the new ones.
    Ok(Redirect::to(url_with_filters(&referer, &values.map(|values| applied(&values)).unwrap_or_default())).into_response())
}

/// The URL with its `filters[…]` replaced.
fn url_with_filters(url: &str, filters: &Map<String, Value>) -> String {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let mut pairs: Vec<String> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or_default();

            !(key.starts_with("filters[") || key.starts_with("filters%5B") || key.starts_with("filters%5b") || key == "filters")
        })
        .map(str::to_owned)
        .collect();

    for (field, value) in filters {
        let value = match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };

        pairs.push(format!("{}={}", super::encode(&format!("filters[{field}]")), super::encode(&value)));
    }

    if pairs.is_empty() { path.to_owned() } else { format!("{path}?{}", pairs.join("&")) }
}

/// `?a=1&filters%5Bstatus%5D=paid` → its pairs, decoded.
fn parse_query(text: &str) -> HashMap<String, String> {
    text.trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));

            (decode(key), decode(value))
        })
        .collect()
}

/// Percent-decoding (and `+` as a space) of a query-string part.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let escaped = (bytes[index] == b'%').then(|| bytes.get(index + 1..index + 3)).flatten().and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());

        match (bytes[index], escaped) {
            (_, Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (b'+', None) => {
                decoded.push(b' ');
                index += 1;
            }
            (byte, None) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

/// `GET _alfakit/actions/modal` on the dashboard: the filters slide-over.
pub(super) fn modal<U: HasPanelUser>(panel: &Arc<Panel<U>>, visit: &Visit, session: &Session, query: &HashMap<String, String>) -> laravel::Result<Response> {
    let board = panel.dashboard.clone().or_abort(404)?;
    let scope = super::scope_for(panel, visit).with_operation(Operation::Create);
    let (layout, form) = board.filters_form_for(&scope).or_abort(404)?;

    if layout != FiltersLayout::Action || query.get("action").map(String::as_str) != Some("filter") {
        return Err(laravel::abort(404));
    }

    // Filters kept in the URL: the client sends the page's query string as `tableQuery`.
    let page_query = query.get("tableQuery").map(|text| parse_query(text)).unwrap_or_default();
    let stored = current_filters(&panel.id, &board, &form, &scope, session, &page_query);
    let mut state = form.default_state(&scope);

    for (key, value) in &stored {
        if state.contains_key(key) {
            state.insert(key.clone(), value.clone());
        }
    }

    let block = form.block(&scope, "create", state, Vec::new());
    let mut modal = json!({
        "name": "filter",
        "heading": scope.t(text::FILTER),
        "iconColor": "gray",
        "width": "md",
        "slideOver": true,
        "autofocus": true,
        "closeByClickingAway": true,
        "closeByEscaping": true,
        "closeButton": true,
        "submitLabel": scope.t(text::APPLY),
        "cancelLabel": scope.t(text::CANCEL),
        "submitColor": "gray",
        "form": { "components": block["components"], "state": block["state"], "columns": block["columns"] },
    });

    if !applied(&stored).is_empty() {
        modal["extraFooterActions"] =
            json!([{ "type": "Action", "name": "resetFilters", "label": scope.t(text::RESET), "color": "gray", "variant": "link", "hasAction": true, "cancelParentActions": true }]);
    }

    Ok(Json(modal).into_response())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::url_with_filters;

    #[test]
    fn filters_replace_those_of_the_url() {
        let filters = json!({ "status": "open", "from": "2026-01-01" }).as_object().cloned().unwrap();

        assert_eq!(url_with_filters("http://localhost/admin?tab=x&filters%5Bstatus%5D=paid", &filters), "http://localhost/admin?tab=x&filters%5Bstatus%5D=open&filters%5Bfrom%5D=2026-01-01");
        assert_eq!(url_with_filters("http://localhost/admin?tab=x&filters[status]=paid", &serde_json::Map::new()), "http://localhost/admin?tab=x");
        assert_eq!(url_with_filters("http://localhost/admin", &serde_json::Map::new()), "http://localhost/admin");
    }

    #[test]
    fn page_queries_are_decoded() {
        let query = super::parse_query("?tab=x&filters%5Bstatus%5D=paid+now&bad=%zz&end=%4");

        assert_eq!(query.get("filters[status]").map(String::as_str), Some("paid now"));
        assert_eq!(query.get("bad").map(String::as_str), Some("%zz"));
        assert_eq!(query.get("end").map(String::as_str), Some("%4"));
    }
}
