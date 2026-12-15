//! `alfakit:install` and `make:alfakit-panel`: the frontend entry, stylesheet and root view,
//! the npm packages, a panel module with AlfaKit's own sign-in, password reset and profile
//! pages, and the wiring in `src/lib.rs` and `src/routes/web.rs`.

use std::process::Command;

use laravel::console::{Console, command};
use serde_json::Value;

use super::files::{self, Outcome, add_line_after_last, app_path, edit, read, rust_sources, write};
use super::renderer::{Renderer, installed_inertia_core, quotes};
use super::stubs::{self, render};

/// Module names a panel can't take: the application's own modules.
const RESERVED: [&str; 12] = ["app", "config", "console", "events", "http", "listeners", "models", "routes", "seeders", "testing", "crate", "self"];

/// Set up AlfaKit in this application: the frontend and a panel with its sign-in page.
#[command("alfakit:install")]
pub async fn install(
    /// The panel id, also its module (`src/<id>/mod.rs`).
    #[arg(long, default_value = "admin")]
    panel: String,
    /// The panel's URL path (default: the id).
    #[arg(long)]
    path: Option<String>,
    /// The name in the panel's sidebar (default: APP_NAME).
    #[arg(long)]
    brand: Option<String>,
    /// The renderer: react, vue or svelte (default: read from package.json, else react).
    #[arg(long)]
    renderer: Option<String>,
    /// Overwrite files that already exist.
    #[arg(long)]
    force: bool,
    /// Don't run `npm install`.
    #[arg(long)]
    no_npm: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(package) = read("package.json").filter(|_| read("src/lib.rs").is_some()) else {
        console.error("Run alfakit:install from a Laravel Rust application (no package.json or src/lib.rs here).");
        return Ok(1);
    };

    let renderer = match renderer.as_deref() {
        None => Renderer::detect(&package),
        Some(name) => match Renderer::parse(name) {
            Some(renderer) => renderer,
            None => {
                console.error(format!("`{name}` is not a renderer: use react, vue or svelte."));
                return Ok(1);
            }
        },
    };

    console.info(format!("Installing AlfaKit for {}…", renderer.name()));

    console.step("Frontend");
    let packages_changed = frontend(console, renderer, force)?;

    if no_npm {
        console.line("  Skipped npm install (--no-npm).");
    } else if packages_changed || !app_path(&format!("node_modules/{}/package.json", renderer.package())).exists() {
        npm_install(console);
    }

    console.step("Panel");
    let brand = brand.unwrap_or_else(|| laravel::config().app.name.clone());

    if make_panel(console, &panel, path.as_deref(), &brand, force)? != 0 {
        return Ok(1);
    }

    let path = path.unwrap_or_else(|| panel.clone());
    console.new_line();
    console.note(
        "Next steps",
        format!(
            "1. laravel migrate                                  (the users and sessions tables)\n\
             2. laravel make:alfakit-resource Post --generate   (a resource from the posts table)\n\
             3. npm run build                                    (or npm run dev while you work)\n\
             4. laravel serve, then open /{path}/login and sign in with a user of the users table\n\
             5. laravel alfakit:doctor                           (checks the setup)"
        ),
    );

    Ok(0)
}

/// Create a panel: `src/<id>/mod.rs` with its own sign-in page, wired into the routes.
#[command("make:alfakit-panel")]
pub async fn make_panel_command(
    /// The panel id, also its module (`src/<id>/mod.rs`).
    id: String,
    /// The panel's URL path (default: the id).
    #[arg(long)]
    path: Option<String>,
    /// The name in the panel's sidebar (default: APP_NAME).
    #[arg(long)]
    brand: Option<String>,
    /// Overwrite files that already exist.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let brand = brand.unwrap_or_else(|| laravel::config().app.name.clone());

    make_panel(console, &id, path.as_deref(), &brand, force)
}

/// Writes the entry, stylesheet and root view, adds the npm packages, the Vite plugin and the
/// Vite input. Returns whether `package.json` changed.
fn frontend(console: &mut Console, renderer: Renderer, force: bool) -> laravel::Result<bool> {
    let core = installed_inertia_core(read("node_modules/@inertiajs/core/package.json").as_deref(), read("package-lock.json").as_deref());
    let packages = edit(console, "package.json", |source| add_packages(source, renderer, core.as_deref()))? == Outcome::Updated;

    // Set up for another renderer before: say what keeps loading it.
    let stale: Vec<&str> = [("resources/css/alfakit.css", format!("{}/", renderer.package())), ("resources/views/alfakit.html", format!("\"{}\"", renderer.entry()))]
        .into_iter()
        .filter(|(file, wanted)| read(file).is_some_and(|contents| !contents.contains(wanted.as_str())))
        .map(|(file, _)| file)
        .collect();

    if !stale.is_empty() && !force {
        console.warn(format!("{} set up another renderer: run again with --force to rewrite them for {}.", stale.join(" and "), renderer.package()));
    }

    write(console, renderer.entry(), renderer.entry_stub(), force)?;
    let (error_page, error_stub) = renderer.error_page();
    write(console, error_page, error_stub, force)?;

    if let Some((declaration, stub)) = renderer.module_declaration() {
        write(console, declaration, stub, force)?;
    }

    write(console, "resources/css/alfakit.css", &renderer.stylesheet(), force)?;
    write(console, "resources/views/alfakit.html", &renderer.root_view(), force)?;

    let vite = if read("vite.config.js").is_some() && read("vite.config.ts").is_none() { "vite.config.js" } else { "vite.config.ts" };
    // One edit, so the file is reported once; a step that can't be done is reported after the
    // other is written.
    let mut partial = None;
    edit(console, vite, |source| {
        let (updated, hint) = update_vite_config(source, renderer);
        match (updated, hint) {
            (None, Some(hint)) => Err(hint),
            (updated, hint) => {
                partial = hint;
                Ok(updated)
            }
        }
    })?;
    if let Some(hint) = partial {
        console.warn(format!("Could not finish updating {vite} automatically. {hint}"));
    }

    // Svelte reads TypeScript in components through `vitePreprocess`, as its starter kits do.
    if renderer == Renderer::Svelte && !["svelte.config.js", "svelte.config.mjs", "svelte.config.ts"].iter().any(|file| read(file).is_some()) {
        write(console, "svelte.config.js", stubs::SVELTE_CONFIG, false)?;
    }

    Ok(packages)
}

fn npm_install(console: &mut Console) {
    console.line("  Running npm install…");

    match Command::new("npm").arg("install").current_dir(files::base_path()).output() {
        Ok(output) if output.status.success() => console.success("Installed the npm packages"),
        Ok(output) => {
            console.warn("npm install failed: run it yourself.");
            console.verbose(String::from_utf8_lossy(&output.stderr));
        }
        Err(error) => console.warn(format!("Could not run npm ({error}): run npm install yourself.")),
    }
}

/// Writes a panel module and wires it. Returns the exit code.
pub fn make_panel(console: &mut Console, id: &str, path: Option<&str>, brand: &str, force: bool) -> laravel::Result<u8> {
    if id.is_empty() || !id.starts_with(|c: char| c.is_ascii_lowercase()) || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') || RESERVED.contains(&id) {
        console.error(format!("`{id}` can't be a panel id: use lower-case letters, digits and underscores, and not one of the app's own modules."));
        return Ok(1);
    }

    if read(&format!("src/{id}.rs")).is_some() {
        console.error(format!("src/{id}.rs already exists: pick another panel id."));
        return Ok(1);
    }

    if read("src/models/user.rs").is_none() {
        console.warn("No src/models/user.rs: the panel signs in `crate::models::User`; change it in the generated module if your user model lives elsewhere.");
    }

    let path = path.unwrap_or(id).trim_matches('/').to_owned();
    let module = format!("src/{id}/mod.rs");
    let sources = rust_sources();
    let own = |file: &std::path::Path| file.ends_with(format!("src/{id}/mod.rs"));
    // One `HasPanelUser` implementation per application: the first panel carries it.
    let with_user_impl = !sources.iter().any(|(file, contents)| !own(file) && contents.contains("impl HasPanelUser for"));

    // The brand goes into Rust string literals.
    let brand = format!("{brand:?}");
    let brand = &brand[1..brand.len() - 1];
    let values = [("id", id), ("path", path.as_str()), ("brand", brand), ("user_impl", if with_user_impl { stubs::USER_IMPL } else { "" })];

    // The panel module collects the resources the generators register: never rewrite it, even
    // with --force, once it holds a panel.
    if read(&module).is_some_and(|source| source.contains("Panel::<")) {
        console.line(format!("  {module}: already has the panel (kept as it is)"));
    } else {
        write(console, &module, &render(stubs::PANEL, &values), force)?;
    }

    console.line(format!("  Sign-in: the panel's own page (/{path}/login)."));

    edit(console, "src/lib.rs", |source| Ok(add_line_after_last(source, "pub mod ", &format!("pub mod {id};"))))?;
    edit(console, "src/routes/web.rs", |source| add_route(source, &format!("crate::{id}::routes(route);")))?;

    Ok(0)
}

/// Adds the dependencies the renderer needs to `package.json`. With `core`, the installed
/// `@inertiajs/core` version, the Vue or Svelte Inertia adapter is pinned to it (see
/// [`installed_inertia_core`]).
fn add_packages(source: &str, renderer: Renderer, core: Option<&str>) -> Result<Option<String>, String> {
    let wanted: Vec<(&str, &str)> = renderer.packages().into_iter().map(|(name, version)| if name.starts_with("@inertiajs/") { (name, core.unwrap_or(version)) } else { (name, version) }).collect();
    let hint = format!("Add {} to its dependencies.", wanted.iter().map(|(name, version)| format!("\"{name}\": \"{version}\"")).collect::<Vec<_>>().join(", "));
    let mut json: Value = serde_json::from_str(source).map_err(|_| hint.clone())?;
    let object = json.as_object_mut().ok_or_else(|| hint.clone())?;
    let has = |object: &serde_json::Map<String, Value>, name: &str| ["dependencies", "devDependencies"].iter().any(|group| object.get(*group).and_then(|deps| deps.get(name)).is_some());
    let missing: Vec<(&str, &str)> = wanted.into_iter().filter(|(name, _)| !has(object, name)).collect();

    if missing.is_empty() {
        return Ok(None);
    }

    let dependencies = object.entry("dependencies").or_insert_with(|| Value::Object(serde_json::Map::new())).as_object_mut().ok_or(hint)?;

    for (name, version) in missing {
        dependencies.insert(name.to_owned(), Value::String(version.to_owned()));
    }

    // Keep the file's sorted order and indentation.
    let mut sorted: Vec<(String, Value)> = std::mem::take(dependencies).into_iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    dependencies.extend(sorted);

    let indent = source.lines().nth(1).map_or(4, |line| line.len() - line.trim_start().len()).max(1);
    let indent = " ".repeat(indent);
    let mut output = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
    let mut serializer = serde_json::Serializer::with_formatter(&mut output, formatter);
    serde::Serialize::serialize(&json, &mut serializer).map_err(|error| error.to_string())?;
    let mut output = String::from_utf8(output).map_err(|error| error.to_string())?;
    output.push('\n');

    Ok(Some(output))
}

/// Adds the renderer's Vite plugin and the panel entry to a Vite config: the new contents
/// (`None` when it has both) and the hint for a change that couldn't be made.
fn update_vite_config(source: &str, renderer: Renderer) -> (Option<String>, Option<String>) {
    let mut current: Option<String> = None;
    let mut hints = Vec::new();

    for step in [add_vite_plugin as fn(&str, Renderer) -> Result<Option<String>, String>, |source: &str, renderer: Renderer| add_vite_input(source, renderer.entry())] {
        match step(current.as_deref().unwrap_or(source), renderer) {
            Ok(Some(updated)) => current = Some(updated),
            Ok(None) => {}
            Err(hint) => hints.push(hint),
        }
    }

    (current, (!hints.is_empty()).then(|| hints.join(" ")))
}

/// Adds the panel entry to the inputs of `laravel-vite-plugin`.
fn add_vite_input(source: &str, entry: &str) -> Result<Option<String>, String> {
    let hint = format!("Add '{entry}' to the `input` of the laravel() plugin.");

    if quotes(source, entry) {
        return Ok(None);
    }

    for quote in ['\'', '"'] {
        let single = format!("input: {quote}resources/js/app.tsx{quote}");

        if source.contains(&single) {
            return Ok(Some(source.replacen(&single, &format!("input: [{quote}resources/js/app.tsx{quote}, {quote}{entry}{quote}]"), 1)));
        }
    }

    match source.find("input: [") {
        Some(index) => {
            let at = index + "input: [".len();
            Ok(Some(format!("{}'{entry}', {}", &source[..at], &source[at..])))
        }
        None => Err(hint),
    }
}

/// Adds the framework's Vite plugin (Vue's or Svelte's; a Laravel Rust starter has React's):
/// its import after the last import, its call after `react()` or first in `plugins`.
fn add_vite_plugin(source: &str, renderer: Renderer) -> Result<Option<String>, String> {
    let (package, import, call) = renderer.vite_plugin();
    let hint = format!("Add `{import}` and `{call}` to its `plugins`.");

    if source.contains(package) {
        return Ok(None);
    }

    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let (index, indent) = if let Some(index) = lines.iter().position(|line| line.trim() == "react(),") {
        (index + 1, lines[index].chars().take_while(|c| c.is_whitespace()).collect::<String>())
    } else if let Some(index) = lines.iter().position(|line| line.trim_start().starts_with("plugins:") && line.trim_end().ends_with('[')) {
        // The indentation of the first plugin.
        let indent = |line: &str| line.chars().take_while(|c| c.is_whitespace()).collect::<String>();
        let first = lines.get(index + 1).map(|line| indent(line)).filter(|first| first.len() > indent(&lines[index]).len());
        (index + 1, first.unwrap_or_else(|| format!("{}    ", indent(&lines[index]))))
    } else {
        return Err(hint);
    };
    lines.insert(index, format!("{indent}{call},"));

    // Without semicolons when the file's imports have none.
    let last_import = lines.iter().rposition(|line| line.starts_with("import ")).ok_or(hint)?;
    let import = if lines[last_import].trim_end().ends_with(';') { import.to_owned() } else { import.trim_end_matches(';').to_owned() };
    lines.insert(last_import + 1, import);

    let mut text = lines.join("\n");
    if source.ends_with('\n') {
        text.push('\n');
    }

    Ok(Some(text))
}

/// Calls the panel's routes from `src/routes/web.rs`, before the fallback route.
fn add_route(source: &str, call: &str) -> Result<Option<String>, String> {
    let hint = format!("Call `{call}` in the web routes.");

    if source.contains(call) {
        return Ok(None);
    }

    let lines: Vec<&str> = source.lines().collect();
    // Before the statement that registers the fallback (`route\n    .fallback(…)`).
    let fallback = lines.iter().position(|line| line.contains(".fallback(")).map(|index| {
        let mut start = index;
        while start > 0 && lines[start].trim_start().starts_with('.') {
            start -= 1;
        }
        start
    });
    let (index, blank_after) = match fallback {
        Some(index) => (index, true),
        None => match lines.iter().position(|line| line.contains("pub fn routes(")) {
            Some(index) => (index + 1, false),
            None => return Err(hint),
        },
    };

    let mut output: Vec<String> = lines[..index].iter().map(|line| (*line).to_owned()).collect();
    output.push(format!("    {call}"));
    if blank_after {
        output.push(String::new());
    }
    output.extend(lines[index..].iter().map(|line| (*line).to_owned()));

    let mut text = output.join("\n");
    if source.ends_with('\n') {
        text.push('\n');
    }

    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_adds_the_npm_packages_once() {
        let source = "{\n    \"private\": true,\n    \"dependencies\": {\n        \"react\": \"^19.3.0\",\n        \"@inertiajs/react\": \"^3.8.0\"\n    }\n}\n";
        let updated = add_packages(source, Renderer::React, None).unwrap().unwrap();

        assert!(updated.contains("        \"@alfakit/react\": \"^0.2.14\",\n        \"@inertiajs/react\""));
        assert!(updated.contains("\"tw-animate-css\": \"^1.4.0\""));
        assert!(!updated.contains("vue") && !updated.contains("svelte"));
        assert!(updated.ends_with("}\n"));
        assert_eq!(add_packages(&updated, Renderer::React, None).unwrap(), None);
    }

    #[test]
    fn it_adds_the_vue_packages_once() {
        let source = "{\n    \"dependencies\": {\n        \"@inertiajs/react\": \"^3.8.0\"\n    },\n    \"devDependencies\": {\n        \"vue\": \"^3.4.0\"\n    }\n}\n";
        let updated = add_packages(source, Renderer::Vue, None).unwrap().unwrap();
        let json: Value = serde_json::from_str(&updated).unwrap();

        for (name, version) in [("@alfakit/vue", "^0.2.14"), ("@inertiajs/vue3", "^3.8.0"), ("@vitejs/plugin-vue", "^6.1.1"), ("tw-animate-css", "^1.4.0")] {
            assert_eq!(json["dependencies"][name], version, "{name}");
        }
        // Kept where it was, at its version.
        assert_eq!(json["devDependencies"]["vue"], "^3.4.0");
        assert!(json["dependencies"].get("vue").is_none());
        assert!(updated.contains("        \"@alfakit/vue\": \"^0.2.14\",\n        \"@inertiajs/react\""));
        assert_eq!(add_packages(&updated, Renderer::Vue, None).unwrap(), None);
    }

    #[test]
    fn it_adds_the_svelte_packages_once() {
        let source = "{\n    \"dependencies\": {\n        \"@inertiajs/react\": \"^3.8.0\"\n    }\n}\n";
        let updated = add_packages(source, Renderer::Svelte, Some("3.8.0")).unwrap().unwrap();
        let json: Value = serde_json::from_str(&updated).unwrap();

        for name in ["@alfakit/svelte", "@inertiajs/svelte", "@sveltejs/vite-plugin-svelte", "svelte", "tw-animate-css"] {
            assert!(json["dependencies"].get(name).is_some(), "{name}");
        }
        assert!(json["dependencies"].get("@alfakit/react").is_none());
        // The adapter shares the starter's installed @inertiajs/core.
        assert_eq!(json["dependencies"]["@inertiajs/svelte"], "3.8.0");
        assert_eq!(add_packages(&updated, Renderer::Svelte, Some("3.8.0")).unwrap(), None);
    }

    #[test]
    fn it_adds_the_vite_input_once() {
        let source = "laravel({\n    input: 'resources/js/app.tsx',\n})";
        let entry = Renderer::React.entry();
        let updated = add_vite_input(source, entry).unwrap().unwrap();

        assert!(updated.contains("input: ['resources/js/app.tsx', 'resources/js/alfakit/app.tsx'],"));
        assert_eq!(add_vite_input(&updated, entry).unwrap(), None);
        assert!(add_vite_input("input: ['a.ts']", entry).unwrap().unwrap().contains("input: ['resources/js/alfakit/app.tsx', 'a.ts']"));
        assert!(add_vite_input("export default {}", entry).is_err());
    }

    #[test]
    fn it_adds_the_vue_and_svelte_entry_once() {
        let source = "laravel({\n    input: 'resources/js/app.tsx',\n})";
        let entry = Renderer::Vue.entry();
        let updated = add_vite_input(source, entry).unwrap().unwrap();

        assert!(updated.contains("input: ['resources/js/app.tsx', 'resources/js/alfakit/app.ts'],"));
        assert_eq!(add_vite_input(&updated, Renderer::Svelte.entry()).unwrap(), None);
        // The React entry `app.tsx` is not the Vue entry `app.ts`.
        let react = add_vite_input(source, Renderer::React.entry()).unwrap().unwrap();
        assert!(add_vite_input(&react, entry).unwrap().unwrap().contains("'resources/js/alfakit/app.ts', 'resources/js/app.tsx', 'resources/js/alfakit/app.tsx'"));
    }

    /// The Laravel Rust 0.3 starter's `vite.config.ts`, cut down.
    const STARTER_VITE: &str = "import inertia from '@inertiajs/vite';\nimport tailwindcss from '@tailwindcss/vite';\nimport react from '@vitejs/plugin-react';\nimport laravel from 'laravel-vite-plugin';\nimport { defineConfig, lazyPlugins } from 'vite-plus';\n\nexport default defineConfig({\n    plugins: lazyPlugins(() => [\n        laravel({\n            input: 'resources/js/app.tsx',\n        }),\n        inertia(),\n        react(),\n        tailwindcss(),\n    ]),\n});\n";

    #[test]
    fn it_updates_the_vite_config_in_one_edit() {
        // React: the starter has the plugin, so only the entry is added.
        let (react, hint) = update_vite_config(STARTER_VITE, Renderer::React);
        let react = react.unwrap();
        assert!(hint.is_none() && react.contains("input: ['resources/js/app.tsx', 'resources/js/alfakit/app.tsx']") && !react.contains("vue"));
        assert_eq!(update_vite_config(&react, Renderer::React), (None, None));

        // Vue: the plugin and the entry at once.
        let (vue, hint) = update_vite_config(STARTER_VITE, Renderer::Vue);
        let vue = vue.unwrap();
        assert!(hint.is_none() && vue.contains("        vue(),\n") && vue.contains("'resources/js/alfakit/app.ts']"));
        assert_eq!(update_vite_config(&vue, Renderer::Vue), (None, None));

        // A file without plugins or inputs (or none at all): the hints, nothing written.
        let (none, hint) = update_vite_config("", Renderer::Vue);
        assert!(none.is_none() && hint.unwrap().contains("vue()"));

        // Only the entry can be added: written, with the plugin's hint.
        let (entry, hint) = update_vite_config("export default {\n  build: { input: ['a.ts'] },\n}\n", Renderer::Vue);
        assert!(entry.unwrap().contains("input: ['resources/js/alfakit/app.ts', 'a.ts']") && hint.unwrap().contains("vue()"));
    }

    #[test]
    fn it_adds_the_vue_plugin_once() {
        let updated = add_vite_plugin(STARTER_VITE, Renderer::Vue).unwrap().unwrap();

        assert!(updated.contains("import { defineConfig, lazyPlugins } from 'vite-plus';\nimport vue from '@vitejs/plugin-vue';\n\nexport default"));
        assert!(updated.contains("        react(),\n        vue(),\n        tailwindcss(),"));
        assert_eq!(add_vite_plugin(&updated, Renderer::Vue).unwrap(), None);
        assert_eq!(add_vite_plugin(STARTER_VITE, Renderer::React).unwrap(), None);
    }

    #[test]
    fn it_adds_the_svelte_plugin_once() {
        let updated = add_vite_plugin(STARTER_VITE, Renderer::Svelte).unwrap().unwrap();

        assert!(updated.contains("\nimport { svelte } from '@sveltejs/vite-plugin-svelte';\n\nexport default"));
        assert!(updated.contains("        react(),\n        svelte(),\n"));
        assert_eq!(add_vite_plugin(&updated, Renderer::Svelte).unwrap(), None);
    }

    #[test]
    fn it_adds_a_plugin_to_a_config_without_react() {
        let source = "import laravel from 'laravel-vite-plugin'\n\nexport default {\n  plugins: [\n    laravel({ input: ['a.ts'] }),\n  ],\n}\n";
        let updated = add_vite_plugin(source, Renderer::Svelte).unwrap().unwrap();

        assert_eq!(
            updated,
            "import laravel from 'laravel-vite-plugin'\nimport { svelte } from '@sveltejs/vite-plugin-svelte'\n\nexport default {\n  plugins: [\n    svelte(),\n    laravel({ input: ['a.ts'] }),\n  ],\n}\n"
        );
        assert!(add_vite_plugin("export default {}", Renderer::Vue).is_err());
    }

    #[test]
    fn it_registers_the_routes_before_the_fallback() {
        let source = "pub fn routes(route: &mut Router) {\n    route.get(\"/\", welcome::show);\n\n    route\n        .fallback(async || laravel::abort(404))\n        .without_middleware::<PreventRequestForgery>();\n}\n";
        let updated = add_route(source, "crate::admin::routes(route);").unwrap().unwrap();

        assert!(updated.contains("welcome::show);\n\n    crate::admin::routes(route);\n\n    route\n        .fallback"));
        assert_eq!(add_route(&updated, "crate::admin::routes(route);").unwrap(), None);
    }

    #[test]
    fn it_registers_the_routes_before_a_one_line_fallback() {
        // The Laravel Rust 0.3 starter's `src/routes/web.rs`.
        let source = "pub fn routes(route: &mut Router) {\n    route.get(\"/\", welcome::show);\n\n    route.fallback(async || laravel::abort(404));\n}\n";
        let updated = add_route(source, "crate::admin::routes(route);").unwrap().unwrap();

        assert_eq!(updated, "pub fn routes(route: &mut Router) {\n    route.get(\"/\", welcome::show);\n\n    crate::admin::routes(route);\n\n    route.fallback(async || laravel::abort(404));\n}\n");
    }
}
