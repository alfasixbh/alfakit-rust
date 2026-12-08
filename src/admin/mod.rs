//! The application's panel, built with the AlfaKit proof of concept in `src/alfakit`.

mod posts;

use crate::alfakit::{self, Panel};

/// Registers the `/admin` panel (call once, before the routes are built).
pub fn register() {
    alfakit::register(Panel::new("admin").path("admin").brand("AlfaKit Rust").resource(posts::PostResource));
}
