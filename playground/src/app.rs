use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::LimitUploads;
use laravel::{Application, inertia, model};

use crate::config::demo::Demo;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::{demo, routes};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        // AlfaKit's commands (`alfakit:install`, `alfakit:doctor`, the generators).
        .with_providers(|providers| {
            providers.add(alfakit::AlfakitServiceProvider);
        })
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            let demo = config.section::<Demo>().enabled;

            routing
                .web(move |route| routes::web::routes(route, demo))
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let settings = config.section::<Demo>();

            if !settings.trusted_proxies.is_empty() {
                middleware.trust_proxies(&settings.trusted_proxies);
            }

            if settings.enabled {
                // Before everything else, so a reset in progress answers without the database.
                middleware.prepend(demo::maintenance);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);

                if settings.enabled {
                    web.append(demo::throttle_writes).append(LimitUploads::megabytes(5));
                }
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
