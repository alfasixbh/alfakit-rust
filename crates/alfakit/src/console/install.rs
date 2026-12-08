//! `alfakit:install` and `make:alfakit-panel`: the frontend entry, stylesheet and root view,
//! the npm packages, a panel module with its sign-in page, and the wiring in `src/lib.rs` and
//! `src/routes/web.rs`.

use std::process::Command;

use laravel::console::{Console, command};
use serde_json::Value;

use super::files::{self, Outcome, add_line_after_last, app_path, edit, read, rust_sources, write};
use super::stubs::{self, render};

/// The panel entry, as the root view and Vite load it.
pub const ENTRY: &str = "resources/js/alfakit/app.tsx";

/// Module names a panel can't take: the application's own modules.
const RESERVED: [&str; 12] = ["app", "config", "console", "events", "http", "listeners", "models", "routes", "seeders", "testing", "crate", "self"];

/// Set up AlfaKit in this application: the frontend, a panel and its sign-in page.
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
    /// Overwrite files that already exist.
    #[arg(long)]
    force: bool,
    /// Don't run `npm install`.
    #[arg(long)]
    no_npm: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    console.info("Installing AlfaKit…");

    if read("package.json").is_none() || read("src/lib.rs").is_none() {
        console.error("Run alfakit:install from a Laravel Rust application (no package.json or src/lib.rs here).");
        return Ok(1);
    }

    console.step("Frontend");
    let packages_changed = frontend(console, force)?;

    if no_npm {
        console.line("  Skipped npm install (--no-npm).");
    } else if packages_changed || !app_path("node_modules/@alfakit/react").exists() {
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

/// Create a panel: `src/<id>/mod.rs` with its sign-in page, wired into the routes.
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

/// Writes the entry, stylesheet, root view and sign-in page, adds the npm packages and the
/// Vite input. Returns whether `package.json` changed.
fn frontend(console: &mut Console, force: bool) -> laravel::Result<bool> {
    let packages = edit(console, "package.json", add_packages)? == Outcome::Updated;

    write(console, ENTRY, stubs::APP_TSX, force)?;
    write(console, "resources/css/alfakit.css", stubs::ALFAKIT_CSS, force)?;
    write(console, "resources/views/alfakit.html", stubs::ROOT_VIEW, force)?;
    write(console, "resources/js/pages/Alfakit/Login.tsx", stubs::LOGIN_TSX, force)?;
    edit(console, "vite.config.ts", add_vite_input)?;

    Ok(packages)
}

fn npm_install(console: &mut Console) {
    console.line("  Running npm install…");

    match Command::new("npm").arg("install").current_dir(files::base_path()).output() {
        Ok(output) if output.status.success() => console.success("Installed the npm packages"),
        Ok(output) => {
            console.warn("npm install failed: run it yourself.");
            console.verbose(String::from_utf8_lossy(&output.stderr).into_owned());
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
    let auth_file = format!("src/{id}/auth.rs");
    let sources = rust_sources();
    let own = |file: &std::path::Path, name: &str| file.ends_with(format!("src/{id}/{name}"));

    // One sign-in page per application: the first panel's, or the application's own.
    let other_login = sources.iter().find(|(file, contents)| !own(file, "auth.rs") && contents.contains("auth::page(login)"));
    let with_auth = read(&auth_file).is_some() || other_login.is_none();
    let login_url = match other_login {
        Some((_, contents)) if !with_auth => login_path(contents).unwrap_or_else(|| "/login".to_owned()),
        _ => format!("/{path}/login"),
    };
    let with_user_impl = !sources.iter().any(|(file, contents)| !own(file, "mod.rs") && contents.contains("impl HasPanelUser for"));

    // The brand goes into Rust string literals.
    let brand = format!("{brand:?}");
    let brand = &brand[1..brand.len() - 1];
    let values = [
        ("id", id),
        ("path", path.as_str()),
        ("brand", brand),
        ("login_url", login_url.as_str()),
        ("auth_mod", if with_auth { "\nmod auth;\n" } else { "" }),
        ("auth_routes", if with_auth { "    auth::routes(route);\n\n" } else { "" }),
        ("user_impl", if with_user_impl { stubs::USER_IMPL } else { "" }),
    ];

    // The panel module collects the resources the generators register: never rewrite it, even
    // with --force, once it holds a panel.
    if read(&module).is_some_and(|source| source.contains("Panel::<")) {
        console.line(format!("  {module}: already has the panel (kept as it is)"));
    } else {
        write(console, &module, &render(stubs::PANEL, &values), force)?;
    }

    if with_auth {
        write(console, &auth_file, &render(stubs::AUTH, &values), force)?;
    } else {
        console.line(format!("  Sign-in: the application's own page ({login_url})."));
    }

    edit(console, "src/lib.rs", |source| Ok(add_line_after_last(source, "pub mod ", &format!("pub mod {id};"))))?;
    edit(console, "src/routes/web.rs", |source| add_route(source, &format!("crate::{id}::routes(route);")))?;

    Ok(0)
}

/// The path of the first `route.get("…login…"` in a file.
fn login_path(source: &str) -> Option<String> {
    let start = source.find("route.get(\"")? + "route.get(\"".len();
    let end = source[start..].find('"')? + start;
    let path = &source[start..end];

    path.contains("login").then(|| path.to_owned())
}

/// Adds the dependencies AlfaKit needs to `package.json`.
fn add_packages(source: &str) -> Result<Option<String>, String> {
    let hint = format!("Add \"@alfakit/react\": \"{}\" and \"tw-animate-css\": \"{}\" to its dependencies.", stubs::ALFAKIT_REACT_VERSION, stubs::TW_ANIMATE_VERSION);
    let mut json: Value = serde_json::from_str(source).map_err(|_| hint.clone())?;
    let object = json.as_object_mut().ok_or_else(|| hint.clone())?;
    let has = |object: &serde_json::Map<String, Value>, name: &str| ["dependencies", "devDependencies"].iter().any(|group| object.get(*group).and_then(|deps| deps.get(name)).is_some());
    let missing: Vec<(&str, &str)> = [("@alfakit/react", stubs::ALFAKIT_REACT_VERSION), ("tw-animate-css", stubs::TW_ANIMATE_VERSION)]
        .into_iter()
        .filter(|(name, _)| !has(object, name))
        .collect();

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

/// Adds the panel entry to the inputs of `laravel-vite-plugin`.
fn add_vite_input(source: &str) -> Result<Option<String>, String> {
    let hint = format!("Add '{ENTRY}' to the `input` of the laravel() plugin.");

    if source.contains(ENTRY) {
        return Ok(None);
    }

    for quote in ['\'', '"'] {
        let single = format!("input: {quote}resources/js/app.tsx{quote}");

        if source.contains(&single) {
            return Ok(Some(source.replacen(&single, &format!("input: [{quote}resources/js/app.tsx{quote}, {quote}{ENTRY}{quote}]"), 1)));
        }
    }

    match source.find("input: [") {
        Some(index) => {
            let at = index + "input: [".len();
            Ok(Some(format!("{}'{ENTRY}', {}", &source[..at], &source[at..])))
        }
        None => Err(hint),
    }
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
        let updated = add_packages(source).unwrap().unwrap();

        assert!(updated.contains("        \"@alfakit/react\": \"^0.2.13\",\n        \"@inertiajs/react\""));
        assert!(updated.contains("\"tw-animate-css\": \"^1.4.0\""));
        assert!(updated.ends_with("}\n"));
        assert_eq!(add_packages(&updated).unwrap(), None);
    }

    #[test]
    fn it_adds_the_vite_input_once() {
        let source = "laravel({\n    input: 'resources/js/app.tsx',\n})";
        let updated = add_vite_input(source).unwrap().unwrap();

        assert!(updated.contains("input: ['resources/js/app.tsx', 'resources/js/alfakit/app.tsx'],"));
        assert_eq!(add_vite_input(&updated).unwrap(), None);
        assert!(add_vite_input("input: ['a.ts']").unwrap().unwrap().contains("input: ['resources/js/alfakit/app.tsx', 'a.ts']"));
        assert!(add_vite_input("export default {}").is_err());
    }

    #[test]
    fn it_registers_the_routes_before_the_fallback() {
        let source = "pub fn routes(route: &mut Router) {\n    route.get(\"/\", welcome::show);\n\n    route\n        .fallback(async || laravel::abort(404))\n        .without_middleware::<PreventRequestForgery>();\n}\n";
        let updated = add_route(source, "crate::admin::routes(route);").unwrap().unwrap();

        assert!(updated.contains("welcome::show);\n\n    crate::admin::routes(route);\n\n    route\n        .fallback"));
        assert_eq!(add_route(&updated, "crate::admin::routes(route);").unwrap(), None);
    }

    #[test]
    fn it_finds_an_existing_login_path() {
        assert_eq!(login_path("route.get(\"/admin/login\", show);").as_deref(), Some("/admin/login"));
        assert_eq!(login_path("route.get(\"/\", show);"), None);
    }
}
