use laravel::prelude::*;

use crate::http::handlers::welcome;

/// `demo`: the public demo (`DEMO_MODE`), whose home page is the panel.
pub fn routes(route: &mut Router, demo: bool) {
    if demo {
        route.get("/", async || Redirect::to("/admin"));
    } else {
        route.get("/", welcome::show);
    }

    crate::admin::routes(route, demo);

    route.fallback(async || laravel::abort(404));
}
