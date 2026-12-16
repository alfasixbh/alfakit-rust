use laravel::console::{Console, command};
use laravel::process::Process;
use laravel::storage;
use laravel::stream::TryStreamExt;

use crate::config::demo::Demo;
use crate::demo;

/// The disks visitors' uploads land on: the default (`local`, temporary uploads and private
/// attachments) and `public` (covers and editor images).
const UPLOAD_DISKS: [&str; 2] = ["local", "public"];

/// Rebuild the public demo: empty the upload disks, then `migrate:fresh --seeder=demo`, which
/// also drops the sessions, cache and rate limit counters. Visitors see the maintenance page
/// meanwhile. Runs only with `DEMO_MODE=true`.
#[command("demo:reset")]
pub async fn demo_reset(
    /// Leave the files on the upload disks in place.
    #[arg(long)]
    keep_uploads: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if !laravel::config().section::<Demo>().enabled {
        console.error("demo:reset rebuilds the whole database: it runs only with DEMO_MODE=true.");

        return Ok(1);
    }

    let flag = demo::maintenance_flag();
    if let Some(directory) = flag.parent() {
        std::fs::create_dir_all(directory)?;
    }
    std::fs::write(&flag, b"")?;

    let result = reset(keep_uploads, console).await;
    let _ = std::fs::remove_file(&flag);

    result
}

async fn reset(keep_uploads: bool, console: &mut Console) -> laravel::Result<u8> {
    if !keep_uploads {
        for name in UPLOAD_DISKS {
            let disk = storage::disk(name)?;

            for directory in disk.directories("").try_collect::<Vec<String>>().await? {
                disk.delete_directory(&directory).await?;
            }

            for file in disk.files("").try_collect::<Vec<String>>().await? {
                if !file.ends_with(".gitignore") {
                    disk.delete(&file).await?;
                }
            }
        }

        console.info("Demo uploads cleared.");
    }

    // The migrations and seeders run as their own command, in a process of their own.
    let program = std::env::current_exe()?;
    let result = Process::new([
        program.to_string_lossy().as_ref(),
        "migrate:fresh",
        "--seeder=demo",
        "--force",
    ])
    .run()
    .await?;

    console.line(result.output().trim_end());

    if result.failed() {
        console.error(result.error_output().trim_end());

        return Ok(1);
    }

    console.success(format!(
        "Demo reset. Sign in with {} / {}.",
        demo::EMAIL,
        demo::PASSWORD
    ));

    Ok(0)
}
