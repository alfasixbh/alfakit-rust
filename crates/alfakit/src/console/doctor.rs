//! `alfakit:doctor`: checks an application's AlfaKit setup and says how to fix what's missing.

use laravel::console::{Console, command};
use laravel::db;

use super::files::{app_path, read, rust_sources};
use super::install::ENTRY;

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

    for name in ["@alfakit/react", "tw-animate-css"] {
        report.check(package.contains(&format!("\"{name}\"")), Status::Error, format!("package.json requires {name}"), "run `laravel alfakit:install`");
    }

    report.check(app_path("node_modules/@alfakit/react/package.json").exists(), Status::Error, "@alfakit/react is installed", "run `npm install`");

    let css = read("resources/css/alfakit.css").unwrap_or_default();
    report.check(
        css.contains("@alfakit/react/styles.css") && css.contains("tw-animate-css") && css.contains("node_modules/@alfakit/react/dist"),
        Status::Error,
        "resources/css/alfakit.css imports AlfaKit's styles",
        "it needs `@import 'tw-animate-css';`, `@import '@alfakit/react/styles.css';` and `@source '../../node_modules/@alfakit/react/dist';` (`laravel alfakit:install` writes it)",
    );

    let entry = read(ENTRY).unwrap_or_default();
    report.check(entry.contains("createAlfakit("), Status::Error, format!("{ENTRY} calls createAlfakit()"), "run `laravel alfakit:install`");
    report.check(entry.contains("alfakit.css"), Status::Error, format!("{ENTRY} imports resources/css/alfakit.css"), "add `import '../../css/alfakit.css';`");

    let view = read("resources/views/alfakit.html").unwrap_or_default();
    report.check(
        view.contains(ENTRY) && view.contains("{{ inertia }}"),
        Status::Error,
        "resources/views/alfakit.html loads the panel entry",
        format!("the root view must call `vite(\"{ENTRY}\")` and render `{{{{ inertia }}}}`"),
    );

    let vite = read("vite.config.ts").or_else(|| read("vite.config.js")).unwrap_or_default();
    report.check(vite.contains(ENTRY), Status::Error, "Vite builds the panel entry", format!("add '{ENTRY}' to the laravel() plugin's `input`"));

    let manifest = read("public/build/manifest.json");
    report.check(
        manifest.as_deref().is_some_and(|manifest| manifest.contains(ENTRY)) || app_path("public/hot").exists(),
        Status::Warning,
        "The frontend is built",
        "run `npm run build` (or `npm run dev` while you work)",
    );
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
        let declared: Vec<std::path::PathBuf> = contents
            .lines()
            .filter_map(|line| line.trim().strip_prefix("mod ").and_then(|rest| rest.strip_suffix(';')))
            .map(|module| directory.join(format!("{module}.rs")))
            .collect();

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
