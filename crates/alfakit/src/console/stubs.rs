//! Every file the generators write, in one place: the templates live in the crate's `stubs/`
//! folder and are filled in with [`render`]. When an API the templates use changes (a new
//! field type, the widgets or pages API landing), this module, `stubs/` and the column mapping
//! in [`super::columns`] are the only places to update.

/// The panel entry: `resources/js/alfakit/app.tsx`.
pub const APP_TSX: &str = include_str!("../../stubs/app.tsx.stub");
/// The panel stylesheet: `resources/css/alfakit.css`.
pub const ALFAKIT_CSS: &str = include_str!("../../stubs/alfakit.css.stub");
/// The panel's root view: `resources/views/alfakit.html`.
pub const ROOT_VIEW: &str = include_str!("../../stubs/alfakit.html.stub");
/// The sign-in page: `resources/js/pages/Alfakit/Login.tsx`.
pub const LOGIN_TSX: &str = include_str!("../../stubs/Login.tsx.stub");
/// A panel module: `src/<panel>/mod.rs`.
pub const PANEL: &str = include_str!("../../stubs/panel.rs.stub");
/// The `HasPanelUser` implementation the first panel carries.
pub const USER_IMPL: &str = include_str!("../../stubs/user-impl.rs.stub");
/// The sign-in routes: `src/<panel>/auth.rs`.
pub const AUTH: &str = include_str!("../../stubs/auth.rs.stub");
/// A resource: `src/<panel>/<name>.rs`.
pub const RESOURCE: &str = include_str!("../../stubs/resource.rs.stub");
/// A custom page (needs the pages API).
pub const PAGE: &str = include_str!("../../stubs/page.rs.stub");
/// A stats widget (needs the widgets API).
pub const WIDGET: &str = include_str!("../../stubs/widget.rs.stub");
/// A relation manager (needs the relation managers API).
pub const RELATION_MANAGER: &str = include_str!("../../stubs/relation-manager.rs.stub");

/// The `@alfakit/react` version the installer adds to `package.json`.
pub const ALFAKIT_REACT_VERSION: &str = "^0.2.13";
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
    fn the_root_view_keeps_its_template_tags() {
        assert!(ROOT_VIEW.contains("{{ vite(\"resources/js/alfakit/app.tsx\") }}"));
        assert!(ROOT_VIEW.contains("{{ inertia }}"));
    }
}
