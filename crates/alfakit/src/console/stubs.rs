//! Every file the generators write, in one place: the templates live in the crate's `stubs/`
//! folder and are filled in with [`render`]. When an API the templates use changes (a new
//! field type, the widgets or pages API landing), this module, `stubs/` and the column mapping
//! in [`super::columns`] are the only places to update.

/// The React panel entry: `resources/js/alfakit/app.tsx`.
pub const APP_TSX: &str = include_str!("../../stubs/app.tsx.stub");
/// The Vue panel entry: `resources/js/alfakit/app.ts`.
pub const APP_VUE: &str = include_str!("../../stubs/app-vue.ts.stub");
/// The Svelte panel entry: `resources/js/alfakit/app.ts`.
pub const APP_SVELTE: &str = include_str!("../../stubs/app-svelte.ts.stub");
/// The React panel's error page: `resources/js/alfakit/Error.tsx`.
pub const ERROR_TSX: &str = include_str!("../../stubs/error.tsx.stub");
/// The Vue panel's error page: `resources/js/alfakit/Error.vue`.
pub const ERROR_VUE: &str = include_str!("../../stubs/error-vue.vue.stub");
/// The Svelte panel's error page: `resources/js/alfakit/Error.svelte`.
pub const ERROR_SVELTE: &str = include_str!("../../stubs/error-svelte.svelte.stub");
/// The `.vue` module declaration TypeScript reads the Vue entry's imports with.
pub const ENV_VUE: &str = include_str!("../../stubs/env-vue.d.ts.stub");
/// The `.svelte` module declaration TypeScript reads the Svelte entry's imports with.
pub const ENV_SVELTE: &str = include_str!("../../stubs/env-svelte.d.ts.stub");
/// `svelte.config.js`, written for the Svelte renderer when the application has none.
pub const SVELTE_CONFIG: &str = include_str!("../../stubs/svelte.config.js.stub");
/// The panel stylesheet: `resources/css/alfakit.css` (`{{ renderer }}`: react, vue or svelte).
pub const ALFAKIT_CSS: &str = include_str!("../../stubs/alfakit.css.stub");
/// The panel's root view: `resources/views/alfakit.html` (`{{ entry }}` and React's `{{ refresh }}`).
pub const ROOT_VIEW: &str = include_str!("../../stubs/alfakit.html.stub");
/// A panel module: `src/<panel>/mod.rs`.
pub const PANEL: &str = include_str!("../../stubs/panel.rs.stub");
/// The `HasPanelUser` and mail `Address` implementations the first panel carries.
pub const USER_IMPL: &str = include_str!("../../stubs/user-impl.rs.stub");
/// A resource: `src/<panel>/<name>.rs`.
pub const RESOURCE: &str = include_str!("../../stubs/resource.rs.stub");
/// A custom page (needs the pages API).
pub const PAGE: &str = include_str!("../../stubs/page.rs.stub");
/// A stats widget (needs the widgets API).
pub const WIDGET: &str = include_str!("../../stubs/widget.rs.stub");
/// A relation manager (needs the relation managers API).
pub const RELATION_MANAGER: &str = include_str!("../../stubs/relation-manager.rs.stub");

/// The `@alfakit/react`, `@alfakit/vue` or `@alfakit/svelte` version the installer adds to
/// `package.json`.
pub const ALFAKIT_VERSION: &str = "^0.2.14";
/// The `@inertiajs/vue3` or `@inertiajs/svelte` version (the starter's `@inertiajs/react` is 3.8).
pub const INERTIA_VERSION: &str = "^3.8.0";
/// The `vue` version the Vue renderer needs.
pub const VUE_VERSION: &str = "^3.5.0";
/// The `@vitejs/plugin-vue` version.
pub const VUE_PLUGIN_VERSION: &str = "^6.1.1";
/// The `svelte` version (`@sveltejs/vite-plugin-svelte` 7 needs 5.46).
pub const SVELTE_VERSION: &str = "^5.46.4";
/// The `@sveltejs/vite-plugin-svelte` version (Vite 8, which the starter's Vite+ is).
pub const SVELTE_PLUGIN_VERSION: &str = "^7.3.3";
/// The `tw-animate-css` version the installer adds (AlfaKit's styles import it).
pub const TW_ANIMATE_VERSION: &str = "^1.4.0";

/// Replaces each `{{ key }}` of a template with its value.
pub fn render(template: &str, values: &[(&str, &str)]) -> String {
    let mut output = template.to_owned();

    for (key, value) in values {
        output = output.replace(&format!("{{{{ {key} }}}}"), value);
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fills_in_placeholders() {
        assert_eq!(render("a {{ x }} b {{ x }} {{ y }}", &[("x", "1"), ("y", "2")]), "a 1 b 1 2");
    }

    #[test]
    fn a_resource_without_filters_has_no_filters_call() {
        let without = render(RESOURCE, &[("columns", "                TextColumn::make(\"name\"),"), ("filters", &super::super::columns::filters_call(""))]);
        assert!(!without.contains(".filters("));
        assert!(without.contains("                TextColumn::make(\"name\"),\n            ])\n            .bulk_actions("));

        let with = render(RESOURCE, &[("filters", &super::super::columns::filters_call("                TrashedFilter::make(),"))]);
        assert!(with.contains("            ])\n            .filters(filters![\n                TrashedFilter::make(),\n            ])\n            .bulk_actions("));
    }

    #[test]
    fn the_root_view_keeps_its_template_tags() {
        assert!(ROOT_VIEW.contains("{{ vite(\"{{ entry }}\") }}"));
        assert!(ROOT_VIEW.contains("{{ inertia }}"));
    }
}
