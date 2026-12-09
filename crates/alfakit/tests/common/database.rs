//! The database a test application runs on: a fresh SQLite file by default, or a fresh scratch
//! database on the server in `ALFAKIT_TEST_DATABASE_URL` (PostgreSQL, MySQL or MariaDB).
//!
//! ```text
//! ALFAKIT_TEST_DATABASE_URL=mysql://root@127.0.0.1:3306/alfakit_rust_scratch cargo test --features alfakit/mysql
//! ALFAKIT_TEST_DATABASE_URL=mariadb://root@127.0.0.1:3306/alfakit_rust_scratch cargo test --features alfakit/mysql
//! ALFAKIT_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/alfakit_rust_scratch cargo test --features alfakit/postgres
//! ```
//!
//! The URL's database name is a prefix: each application gets `<prefix>_t_<process>_<n>`,
//! created by [`prepare`] before the test's first query. The first [`prepare`] of a test binary
//! drops the `<prefix>_t_…` databases earlier runs left behind, and nothing else.
//! `ALFAKIT_TEST_INIT_SQL` runs on each new connection (a MySQL `sql_mode`, for instance).
#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};

use laravel::Application;
use laravel::config::database::{ConnectionConfig, Database};
use laravel::db::{self, AssertSqlSafe};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// The server URL, when the tests run on a server.
pub fn server_url() -> Option<String> {
    std::env::var("ALFAKIT_TEST_DATABASE_URL").ok().filter(|url| !url.is_empty() && !url.starts_with("sqlite"))
}

/// `scheme://user@host:port` and the database name of a server URL.
fn split(url: &str) -> (String, String) {
    let (base, query) = url.split_once('?').map_or((url, ""), |(base, query)| (base, query));
    let (server, name) = base.rsplit_once('/').expect("ALFAKIT_TEST_DATABASE_URL needs a database name");
    let query = if query.is_empty() { String::new() } else { format!("?{query}") };

    (format!("{server}/{{}}{query}"), name.to_owned())
}

fn is_postgres(url: &str) -> bool {
    url.starts_with("postgres")
}

/// A test application on its own database; `label` names the SQLite file.
pub fn create(label: &str) -> Application {
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let url = match server_url() {
        Some(url) => {
            let (template, prefix) = split(&url);
            template.replace("{}", &format!("{prefix}_t_{}_{number}", std::process::id()))
        }
        None => {
            let path = std::env::temp_dir().join(format!("alfakit-{label}-{}-{number}.sqlite", std::process::id()));
            let _ = std::fs::remove_file(&path);
            format!("sqlite://{}?mode=rwc", path.display())
        }
    };

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "testing")])
        .with_config(move |config, _| {
            let mut database = config.get_mut::<Database>().cloned().unwrap_or_default();

            let mut connection = ConnectionConfig::new(url.clone());

            // `ALFAKIT_TEST_INIT_SQL` runs on each new connection, such as
            // `set session sql_mode = concat(@@sql_mode, ',NO_BACKSLASH_ESCAPES')`.
            if let Ok(sql) = std::env::var("ALFAKIT_TEST_INIT_SQL")
                && !sql.is_empty()
            {
                connection = connection.initialize(AssertSqlSafe(sql));
            }

            database.add_connection("testing", connection);
            database.default = "testing".into();
            config.set(database);
        })
        .create()
}

/// Creates the application's scratch database on a server (nothing for SQLite). Call it before
/// the test's first query.
pub async fn prepare() {
    let Some(url) = server_url() else { return };
    let (template, prefix) = split(&url);
    let configured = db::manager().configuration("testing").expect("the testing connection");
    let laravel::config::database::Source::Url(source) = &configured.source else { panic!("the testing connection is a URL") };
    let name = source.rsplit_once('/').map(|(_, name)| name.split('?').next().unwrap_or(name).to_owned()).expect("a database name");
    let admin = template.replace("{}", if is_postgres(&url) { "postgres" } else { "mysql" });
    let server = db::manager().connect(ConnectionConfig::new(admin)).expect("a server connection");

    static SWEPT: std::sync::Once = std::sync::Once::new();
    let mut sweep = false;
    SWEPT.call_once(|| sweep = true);

    if sweep {
        let own = format!("{prefix}_t_{}_", std::process::id());
        let pattern = format!("{}\\_t\\_%", prefix.replace('_', "\\_"));
        let sql = if is_postgres(&url) {
            format!("select datname from pg_database where datname like '{pattern}'")
        } else {
            format!("select schema_name from information_schema.schemata where schema_name like '{pattern}'")
        };
        let names: Vec<String> = server.query(AssertSqlSafe(sql)).select_as::<(String,)>().await.unwrap_or_default().into_iter().map(|(name,)| name).collect();

        for name in names.into_iter().filter(|name| name.starts_with(&format!("{prefix}_t_")) && !name.starts_with(&own)) {
            let _ = server.query(AssertSqlSafe(drop_sql(&url, &name))).statement().await;
        }
    }

    server.query(AssertSqlSafe(drop_sql(&url, &name))).statement().await.expect("drop the scratch database");
    server.query(AssertSqlSafe(format!("create database {}", quote(&url, &name)))).statement().await.expect("create the scratch database");
}

fn quote(url: &str, name: &str) -> String {
    if is_postgres(url) { format!("\"{name}\"") } else { format!("`{name}`") }
}

fn drop_sql(url: &str, name: &str) -> String {
    if is_postgres(url) { format!("drop database if exists {} with (force)", quote(url, name)) } else { format!("drop database if exists {}", quote(url, name)) }
}
