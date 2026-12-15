//! `alfakit:doctor`: checks an application's AlfaKit setup and says how to fix what's missing.

use laravel::console::{Console, command};
use laravel::db;

use super::files::{app_path, read, rust_sources};
use super::renderer::{Renderer, installed_inertia_core, quotes};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Ok,
    Warning,
    Error,
}

struct Report {
    checks: Vec<(Status, String, String)>,
}

impl Report {
    fn check(&mut self, passed: bool, failure: Status, name: impl Into<String>, fix: impl Into<String>) {
        let status = if passed { Status::Ok } else { failure };
        self.checks.push((status, name.into(), if passed { String::new() } else { fix.into() }));
    }
}

/// Check the AlfaKit setup: frontend packages, stylesheet, root view, panels, sign-in, database.
#[command("alfakit:doctor")]
pub async fn doctor(
    /// Fail on warnings too.
    #[arg(long)]
    strict: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mut report = Report { checks: Vec::new() };

    frontend(&mut report);
    let tables = panels(&mut report);
    database(&mut report, tables).await;

    let mut failed = false;

    for (status, name, fix) in &report.checks {
        match status {
            Status::Ok => console.success(name.as_str()),
            Status::Warning => console.warn(format!("{name}: {fix}")),
            Status::Error => console.error(format!("{name}: {fix}")),
        }

        failed |= *status == Status::Error || (strict && *status == Status::Warning);
    }

    let errors = report.checks.iter().filter(|(status, ..)| *status == Status::Error).count();
    let warnings = report.checks.iter().filter(|(status, ..)| *status == Status::Warning).count();

    console.new_line();
    console.line(format!("{} checks, {errors} errors, {warnings} warnings.", report.checks.len()));

    Ok(u8::from(failed))
}

fn frontend(report: &mut Report) {
    let package = read("package.json").unwrap_or_default();
    let renderer = Renderer::detect(&package);
    let (name, entry) = (renderer.package(), renderer.entry());

    report.check(true, Status::Ok, format!("The panel is drawn by {name} (read from package.json)"), "");

    for (dependency, _) in renderer.packages() {
        report.check(
            package.contains(&format!("\"{dependency}\"")),
            Status::Error,
            format!("package.json requires {dependency}"),
            format!("run `laravel alfakit:install --renderer={}`", renderer.name()),
        );
    }

    report.check(app_path(&format!("node_modules/{name}/package.json")).exists(), Status::Error, format!("{name} is installed"), "run `npm install`");

    // An adapter with its own nested @inertiajs/core is a second router AlfaKit doesn't use.
    let adapter = renderer.inertia_package();
    let nested = read(&format!("node_modules/{adapter}/node_modules/@inertiajs/core/package.json"));
    let core = installed_inertia_core(read("node_modules/@inertiajs/core/package.json").as_deref(), None);
    report.check(
        nested.is_none(),
        Status::Error,
        format!("{adapter} and AlfaKit share one @inertiajs/core"),
        format!("{adapter} brought its own @inertiajs/core: install the version of the one installed (`npm install {adapter}@{}`)", core.as_deref().unwrap_or("<version>")),
    );

    let css = read("resources/css/alfakit.css").unwrap_or_default();
    report.check(
        css.contains(&format!("{name}/styles.css")) && css.contains("tw-animate-css") && css.contains(&format!("node_modules/{name}/dist")),
        Status::Error,
        "resources/css/alfakit.css imports AlfaKit's styles",
        format!("it needs `@import 'tw-animate-css';`, `@import '{name}/styles.css';` and `@source '../../node_modules/{name}/dist';` (`laravel alfakit:install` writes it)"),
    );

    let source = read(entry).unwrap_or_default();
    report.check(
        source.contains("createAlfakit(") && quotes(&source, name),
        Status::Error,
        format!("{entry} calls createAlfakit() from {name}"),
        format!("run `laravel alfakit:install --renderer={}`", renderer.name()),
    );
    report.check(source.contains("alfakit.css"), Status::Error, format!("{entry} imports resources/css/alfakit.css"), "add `import '../../css/alfakit.css';`");
    // A page of the application imported into the panel entry leaves the application's own
    // entry (Vite moves it into this one): its manifest loses it and its error pages break.
    report.check(
        !imports_application_pages(&source),
        Status::Warning,
        format!("{entry} keeps the application's pages out of the panel"),
        "it imports a file of resources/js/pages: register a page of the panel's own instead (`laravel alfakit:install --force` writes resources/js/alfakit/Error.*)",
    );
    report.check(
        source.contains("Error:") || source.contains("'Error'") || source.contains("\"Error\""),
        Status::Warning,
        format!("{entry} registers an `Error` page"),
        "errors on visits inside the panel (403, 404, 500) answer with the `Error` page: register one under `pages` (`laravel alfakit:install --force` writes resources/js/alfakit/Error.*)",
    );

    let view = read("resources/views/alfakit.html").unwrap_or_default();
    report.check(
        quotes(&view, entry) && view.contains("{{ inertia }}"),
        Status::Error,
        "resources/views/alfakit.html loads the panel entry",
        format!("the root view must call `vite(\"{entry}\")` and render `{{{{ inertia }}}}`"),
    );

    let vite = read("vite.config.ts").or_else(|| read("vite.config.js")).unwrap_or_default();
    report.check(quotes(&vite, entry), Status::Error, "Vite builds the panel entry", format!("add '{entry}' to the laravel() plugin's `input`"));

    let (plugin, import, call) = renderer.vite_plugin();
    report.check(vite.contains(plugin), Status::Error, format!("Vite compiles {} components", renderer.name()), format!("add `{import}` and `{call}` to the `plugins` of vite.config.ts"));

    let manifest = read("public/build/manifest.json");
    report.check(
        manifest.as_deref().is_some_and(|manifest| quotes(manifest, entry)) || app_path("public/hot").exists(),
        Status::Warning,
        "The frontend is built",
        "run `npm run build` (or `npm run dev` while you work)",
    );
}

/// Whether a panel entry imports a file of the application's `resources/js/pages`, statically
/// (`import Error from '../pages/Error'`): a lazy `import()` keeps the page in its own chunk.
fn imports_application_pages(source: &str) -> bool {
    source.lines().map(str::trim_start).filter(|line| line.starts_with("import ")).any(|line| ["'../pages/", "\"../pages/", "'@/pages/", "\"@/pages/"].iter().any(|path| line.contains(path)))
}

/// Checks each panel module; returns the tables their resources read.
fn panels(report: &mut Report) -> Vec<String> {
    let sources = rust_sources();
    let lib = read("src/lib.rs").unwrap_or_default();
    let routes: String = sources.iter().filter(|(path, _)| path.components().any(|part| part.as_os_str() == "routes")).map(|(_, contents)| contents.as_str()).collect();
    let mut tables = Vec::new();
    let mut found = false;

    for (path, contents) in &sources {
        if !contents.contains("Panel::<") || !path.ends_with("mod.rs") {
            continue;
        }

        let Some(id) = path.parent().and_then(|parent| parent.file_name()).and_then(|name| name.to_str()) else { continue };
        found = true;

        report.check(lib.contains(&format!("mod {id};")), Status::Error, format!("src/lib.rs declares the `{id}` panel"), format!("add `pub mod {id};` to src/lib.rs"));
        report.check(
            routes.contains(&format!("{id}::routes(")),
            Status::Error,
            format!("The `{id}` panel's routes are registered"),
            format!("call `crate::{id}::routes(route);` in src/routes/web.rs"),
        );
        report.check(
            contents.contains(".resource("),
            Status::Warning,
            format!("The `{id}` panel has a resource"),
            "its home page redirects to the first resource: add one with `laravel make:alfakit-resource <Name> --generate`",
        );

        report.check(
            contents.contains(".login()") || contents.contains(".login_url("),
            Status::Error,
            format!("The `{id}` panel has a sign-in page"),
            "add `.login()` to the panel (AlfaKit's own sign-in page), or `.login_url(\"/login\")` for the application's own",
        );

        if contents.contains(".root_view(\"alfakit\")") {
            report.check(read("resources/views/alfakit.html").is_some(), Status::Error, format!("The `{id}` panel's root view exists"), "run `laravel alfakit:install`");
        }

        // The tables of the resources the panel declares (`mod post;`), not of files it doesn't.
        let directory = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        let declared: Vec<std::path::PathBuf> =
            contents.lines().filter_map(|line| line.trim().strip_prefix("mod ").and_then(|rest| rest.strip_suffix(';'))).map(|module| directory.join(format!("{module}.rs"))).collect();

        for (file, resource) in &sources {
            if !declared.contains(file) {
                continue;
            }

            for line in resource.lines().filter(|line| !line.trim_start().starts_with("//")) {
                let mut rest = line;

                while let Some(start) = rest.find("TableSource::new(\"") {
                    rest = &rest[start + "TableSource::new(\"".len()..];

                    if let Some(end) = rest.find('"') {
                        tables.push(rest[..end].to_owned());
                    }
                }
            }
        }
    }

    report.check(found, Status::Error, "A panel exists", "run `laravel alfakit:install`");
    report.check(sources.iter().any(|(_, contents)| contents.contains("impl HasPanelUser for")), Status::Error, "The user model implements HasPanelUser", "run `laravel alfakit:install`");

    tables.sort();
    tables.dedup();
    tables
}

async fn database(report: &mut Report, mut tables: Vec<String>) {
    let connection = match db::default_connection() {
        Ok(connection) => connection,
        Err(error) => {
            report.check(false, Status::Error, "The database is reachable", error.to_string());
            return;
        }
    };

    tables.insert(0, "users".to_owned());

    if std::env::var("SESSION_DRIVER").is_ok_and(|driver| driver == "database") {
        tables.insert(1, "sessions".to_owned());
    }

    for table in tables {
        let exists = connection.schema().has_table(table.as_str()).await;
        let fix = match &exists {
            Err(error) => error.to_string(),
            Ok(_) => "run `laravel migrate`".to_owned(),
        };

        report.check(exists.unwrap_or(false), Status::Error, format!("The `{table}` table exists"), fix);
    }
}

#[cfg(test)]
mod tests {
    use super::imports_application_pages;

    #[test]
    fn it_spots_static_imports_of_the_applications_pages() {
        assert!(imports_application_pages("import ErrorPage from '../pages/Error';"));
        assert!(imports_application_pages("import ErrorPage from \"@/pages/Error.vue\";"));
        assert!(!imports_application_pages("import ErrorPage from './Error';"));
        assert!(!imports_application_pages("    Error: () => import('../pages/Error'),"));
    }
}
