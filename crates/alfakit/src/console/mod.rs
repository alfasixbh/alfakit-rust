//! AlfaKit's console commands, which an application gets by registering
//! [`AlfakitServiceProvider`] in `src/app.rs`:
//!
//! ```ignore
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(alfakit::AlfakitServiceProvider);
//!     })
//! ```
//!
//! | Command | What it does |
//! | --- | --- |
//! | `alfakit:install` | The frontend (npm packages, entry, stylesheet, root view), a panel and its sign-in page |
//! | `make:alfakit-panel <id>` | Another panel |
//! | `make:alfakit-resource <Name> [--generate]` | A resource, its form and table read from the database with `--generate` |
//! | `make:alfakit-page`, `make:alfakit-widget`, `make:alfakit-relation-manager` | Starting points for APIs still being ported (written, not registered) |
//! | `alfakit:doctor` | Checks the setup |
//!
//! The files they write come from the crate's `stubs/` folder ([`stubs`]); the column to field
//! mapping of `--generate` is in [`columns`].

pub mod columns;
mod doctor;
mod files;
mod install;
mod make;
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
