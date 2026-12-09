//! AlfaKit's console commands, which an application gets by registering
//! [`AlfakitServiceProvider`] in `src/app.rs`:
//!
//! ```no_run
//! # fn configure() -> laravel::foundation::ApplicationBuilder {
//! laravel::Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(alfakit::AlfakitServiceProvider);
//!     })
//! # }
//! ```
//!
//! | Command | What it does |
//! | --- | --- |
//! | `alfakit:install [--renderer=react\|vue\|svelte]` | The frontend (npm packages, entry, stylesheet, root view, Vite plugin) for the chosen [`renderer`] and a panel with AlfaKit's own sign-in page |
//! | `make:alfakit-panel <id>` | Another panel |
//! | `make:alfakit-resource <Name> [--generate]` | A resource, its form and table read from the database with `--generate` |
//! | `make:alfakit-page <Name>` | A custom page, registered on the panel |
//! | `make:alfakit-widget <Name>`, `make:alfakit-relation-manager <Resource> <relationship>` | A stats widget or a relation manager, written next to the panel; the command says where to register it |
//! | `alfakit:doctor` | Checks the setup |
//!
//! The files they write come from the crate's `stubs/` folder ([`stubs`]); the column to field
//! mapping of `--generate` is in [`columns`].

pub mod columns;
mod doctor;
mod files;
mod install;
mod make;
pub mod renderer;
pub mod stubs;

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

/// Registers AlfaKit's console commands (and anything else the crate discovers).
pub struct AlfakitServiceProvider;

impl ServiceProvider for AlfakitServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
