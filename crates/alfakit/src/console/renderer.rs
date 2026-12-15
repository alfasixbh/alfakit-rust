//! The frontend renderer a panel is drawn by: `@alfakit/react`, `@alfakit/vue` or
//! `@alfakit/svelte`. They all draw the same JSON; what differs is the entry file, the npm
//! packages and the Vite plugin, which `alfakit:install` sets up and `alfakit:doctor` checks.

use serde_json::Value;

use super::stubs;

/// One of AlfaKit's renderers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    /// `@alfakit/react` (the Laravel Rust starter's own frontend).
    React,
    /// `@alfakit/vue`, with `@inertiajs/vue3`.
    Vue,
    /// `@alfakit/svelte`, with `@inertiajs/svelte`.
    Svelte,
}

impl Renderer {
    /// Every renderer, in the order `--renderer` lists them.
    pub const ALL: [Renderer; 3] = [Renderer::React, Renderer::Vue, Renderer::Svelte];

    /// Parses `react`, `vue` or `svelte`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|renderer| renderer.name() == name.trim().to_ascii_lowercase())
    }

    /// The renderer an application uses, read from its `package.json`: an AlfaKit renderer it
    /// already requires, else its Inertia adapter, else React. Vue and Svelte come before React
    /// each time: every Laravel Rust starter has React, so Vue or Svelte was added on purpose.
    pub fn detect(package_json: &str) -> Self {
        const ORDER: [Renderer; 3] = [Renderer::Vue, Renderer::Svelte, Renderer::React];
        let json: Value = serde_json::from_str(package_json).unwrap_or(Value::Null);
        let requires = |name: &str| ["dependencies", "devDependencies"].iter().any(|group| json.get(*group).and_then(|deps| deps.get(name)).is_some());

        ORDER.into_iter().find(|renderer| requires(renderer.package())).or_else(|| ORDER.into_iter().find(|renderer| requires(renderer.inertia_package()))).unwrap_or(Self::React)
    }

    /// `react`, `vue` or `svelte`.
    pub fn name(self) -> &'static str {
        match self {
            Self::React => "react",
            Self::Vue => "vue",
            Self::Svelte => "svelte",
        }
    }

    /// The renderer's npm package.
    pub fn package(self) -> &'static str {
        match self {
            Self::React => "@alfakit/react",
            Self::Vue => "@alfakit/vue",
            Self::Svelte => "@alfakit/svelte",
        }
    }

    /// The Inertia adapter the renderer runs on.
    pub fn inertia_package(self) -> &'static str {
        match self {
            Self::React => "@inertiajs/react",
            Self::Vue => "@inertiajs/vue3",
            Self::Svelte => "@inertiajs/svelte",
        }
    }

    /// The panel entry, as the root view and Vite load it.
    pub fn entry(self) -> &'static str {
        match self {
            Self::React => "resources/js/alfakit/app.tsx",
            Self::Vue | Self::Svelte => "resources/js/alfakit/app.ts",
        }
    }

    /// The template of the panel entry.
    pub fn entry_stub(self) -> &'static str {
        match self {
            Self::React => stubs::APP_TSX,
            Self::Vue => stubs::APP_VUE,
            Self::Svelte => stubs::APP_SVELTE,
        }
    }

    /// The panel's own error page (registered as `Error` by the entry) and its template.
    pub fn error_page(self) -> (&'static str, &'static str) {
        match self {
            Self::React => ("resources/js/alfakit/Error.tsx", stubs::ERROR_TSX),
            Self::Vue => ("resources/js/alfakit/Error.vue", stubs::ERROR_VUE),
            Self::Svelte => ("resources/js/alfakit/Error.svelte", stubs::ERROR_SVELTE),
        }
    }

    /// The module declaration TypeScript needs for the entry's component imports (Vue's and
    /// Svelte's; the starter's TypeScript reads `.tsx` itself).
    pub fn module_declaration(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::React => None,
            Self::Vue => Some(("resources/js/alfakit/env.d.ts", stubs::ENV_VUE)),
            Self::Svelte => Some(("resources/js/alfakit/env.d.ts", stubs::ENV_SVELTE)),
        }
    }

    /// The npm packages the panel needs, with the versions the installer adds: the renderer,
    /// `tw-animate-css` (its styles import it) and, for Vue and Svelte, the framework, its
    /// Inertia adapter and its Vite plugin (a Laravel Rust starter only has React's).
    pub fn packages(self) -> Vec<(&'static str, &'static str)> {
        let mut packages = vec![(self.package(), stubs::ALFAKIT_VERSION), ("tw-animate-css", stubs::TW_ANIMATE_VERSION)];

        packages.extend_from_slice(match self {
            Self::React => &[],
            Self::Vue => &[("@inertiajs/vue3", stubs::INERTIA_VERSION), ("vue", stubs::VUE_VERSION), ("@vitejs/plugin-vue", stubs::VUE_PLUGIN_VERSION)],
            Self::Svelte => &[("@inertiajs/svelte", stubs::INERTIA_VERSION), ("svelte", stubs::SVELTE_VERSION), ("@sveltejs/vite-plugin-svelte", stubs::SVELTE_PLUGIN_VERSION)],
        });

        packages
    }

    /// The framework's Vite plugin: its package, the import and the call in `plugins`.
    pub fn vite_plugin(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::React => ("@vitejs/plugin-react", "import react from '@vitejs/plugin-react';", "react()"),
            Self::Vue => ("@vitejs/plugin-vue", "import vue from '@vitejs/plugin-vue';", "vue()"),
            Self::Svelte => ("@sveltejs/vite-plugin-svelte", "import { svelte } from '@sveltejs/vite-plugin-svelte';", "svelte()"),
        }
    }

    /// The panel stylesheet, `resources/css/alfakit.css`.
    pub fn stylesheet(self) -> String {
        stubs::render(stubs::ALFAKIT_CSS, &[("renderer", self.name())])
    }

    /// The panel's root view, `resources/views/alfakit.html`.
    pub fn root_view(self) -> String {
        // React's Fast Refresh preamble must load before the entry while `npm run dev` runs.
        let refresh = if self == Self::React { "        {{ vite_react_refresh() }}\n" } else { "" };

        stubs::render(stubs::ROOT_VIEW, &[("refresh", refresh), ("entry", self.entry())])
    }
}

/// The version of `@inertiajs/core` the application has installed (`node_modules`, else
/// `package-lock.json`). Each Inertia adapter pins one exact core version, and AlfaKit's
/// router calls use the hoisted copy: the Vue or Svelte adapter added next to the starter's
/// React one must be the same version, or it initialises a second core that AlfaKit never sees.
pub fn installed_inertia_core(node_modules_package: Option<&str>, package_lock: Option<&str>) -> Option<String> {
    let version = |json: &Value| json.get("version").and_then(Value::as_str).map(str::to_owned);

    node_modules_package.and_then(|source| serde_json::from_str::<Value>(source).ok()).and_then(|json| version(&json)).or_else(|| {
        package_lock
            .and_then(|source| serde_json::from_str::<Value>(source).ok())
            .and_then(|json| json.get("packages").and_then(|packages| packages.get("node_modules/@inertiajs/core")).and_then(version))
    })
}

/// Whether `source` names `path` as a quoted string (so `app.ts` is not found in `app.tsx`).
pub fn quotes(source: &str, path: &str) -> bool {
    ['\'', '"', '`'].iter().any(|quote| source.contains(&format!("{quote}{path}{quote}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_parses_the_option() {
        assert_eq!(Renderer::parse("vue"), Some(Renderer::Vue));
        assert_eq!(Renderer::parse(" Svelte "), Some(Renderer::Svelte));
        assert_eq!(Renderer::parse("react"), Some(Renderer::React));
        assert_eq!(Renderer::parse("angular"), None);
    }

    #[test]
    fn it_detects_the_renderer_from_package_json() {
        let starter = r#"{"dependencies": {"@inertiajs/react": "^3.8.0", "react": "^19.3.0"}}"#;
        assert_eq!(Renderer::detect(starter), Renderer::React);
        assert_eq!(Renderer::detect(r#"{"dependencies": {"@inertiajs/vue3": "^3.0.0"}}"#), Renderer::Vue);
        assert_eq!(Renderer::detect(r#"{"devDependencies": {"@inertiajs/svelte": "^3.0.0"}}"#), Renderer::Svelte);
        // A React starter that added Vue for the panel.
        assert_eq!(Renderer::detect(r#"{"dependencies": {"@inertiajs/react": "^3.8.0", "@inertiajs/vue3": "^3.8.0"}}"#), Renderer::Vue);
        // The installed renderer wins, so running the installer again keeps it.
        assert_eq!(Renderer::detect(r#"{"dependencies": {"@alfakit/svelte": "^0.2.14", "@inertiajs/react": "^3.8.0", "@inertiajs/vue3": "^3.8.0"}}"#), Renderer::Svelte);
        // A React panel moved to Vue keeps @alfakit/react for the application's own pages.
        assert_eq!(Renderer::detect(r#"{"dependencies": {"@alfakit/react": "^0.2.14", "@alfakit/vue": "^0.2.14"}}"#), Renderer::Vue);
        assert_eq!(Renderer::detect(r#"{"dependencies": {"@alfakit/react": "^0.2.14", "@inertiajs/react": "^3.8.0", "@inertiajs/svelte": "^3.8.0"}}"#), Renderer::React);
        assert_eq!(Renderer::detect("{}"), Renderer::React);
        assert_eq!(Renderer::detect("not json"), Renderer::React);
    }

    #[test]
    fn each_renderer_has_its_own_entry_and_packages() {
        assert_eq!(Renderer::React.entry(), "resources/js/alfakit/app.tsx");
        assert!(Renderer::React.entry_stub().contains("from '@alfakit/react'") && Renderer::React.entry_stub().contains("/**/*.tsx"));
        assert!(Renderer::Vue.entry_stub().contains("from '@alfakit/vue'") && Renderer::Vue.entry_stub().contains("/**/*.vue"));
        assert!(Renderer::Svelte.entry_stub().contains("from '@alfakit/svelte'") && Renderer::Svelte.entry_stub().contains("/**/*.svelte"));

        for renderer in Renderer::ALL {
            let names: Vec<&str> = renderer.packages().iter().map(|(name, _)| *name).collect();
            assert!(names.contains(&renderer.package()) && names.contains(&"tw-animate-css"));
            assert!(renderer.entry_stub().contains("import '../../css/alfakit.css';"));
            assert!(renderer == Renderer::React || (names.contains(&renderer.inertia_package()) && names.contains(&renderer.vite_plugin().0)));
        }
    }

    #[test]
    fn the_stylesheet_imports_the_renderers_styles() {
        let css = Renderer::Svelte.stylesheet();

        assert!(css.contains("@import '@alfakit/svelte/styles.css';"));
        assert!(css.contains("@source '../../node_modules/@alfakit/svelte/dist';"));
        assert!(!css.contains("{{"));
    }

    #[test]
    fn the_root_view_loads_the_renderers_entry() {
        let react = Renderer::React.root_view();
        assert!(react.contains("        {{ vite_react_refresh() }}\n        {{ vite(\"resources/js/alfakit/app.tsx\") }}\n"));

        for renderer in [Renderer::Vue, Renderer::Svelte] {
            let view = renderer.root_view();
            assert!(view.contains("\n        {{ vite(\"resources/js/alfakit/app.ts\") }}\n"));
            assert!(!view.contains("vite_react_refresh"));
            assert!(view.contains("{{ inertia }}") && view.contains("{{ inertia_head }}") && view.contains("{{ csrf_token() }}"));
            assert!(view.contains("dir=\"{{ page.props.alfakit.localization.direction }}\""));
        }
    }

    #[test]
    fn it_reads_the_installed_inertia_core() {
        let lock = r#"{"packages": {"": {}, "node_modules/@inertiajs/core": {"version": "3.8.0"}}}"#;

        assert_eq!(installed_inertia_core(Some(r#"{"name": "@inertiajs/core", "version": "3.9.1"}"#), Some(lock)).as_deref(), Some("3.9.1"));
        assert_eq!(installed_inertia_core(None, Some(lock)).as_deref(), Some("3.8.0"));
        assert_eq!(installed_inertia_core(None, Some("{}")), None);
        assert_eq!(installed_inertia_core(None, None), None);
    }

    #[test]
    fn it_finds_quoted_paths_only() {
        assert!(quotes("input: ['resources/js/alfakit/app.ts']", "resources/js/alfakit/app.ts"));
        assert!(!quotes("input: ['resources/js/alfakit/app.tsx']", "resources/js/alfakit/app.ts"));
        assert!(quotes("{{ vite(\"resources/js/alfakit/app.tsx\") }}", "resources/js/alfakit/app.tsx"));
    }
}
