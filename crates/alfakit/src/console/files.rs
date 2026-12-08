//! Writing and editing the application's files: never overwrite without `--force`, never edit
//! a file twice, and say what was done.

use std::fs;
use std::path::{Path, PathBuf};

use laravel::console::Console;

/// The application's root (`APP_BASE_PATH`, the directory the command runs in).
pub fn base_path() -> PathBuf {
    laravel::config().app.base_path.clone()
}

/// A path relative to the application's root.
pub fn app_path(relative: &str) -> PathBuf {
    base_path().join(relative)
}

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Created,
    Overwritten,
    Updated,
    Unchanged,
    Skipped,
}

/// Writes `contents` to `relative` unless it exists (then only with `force`), and reports it.
pub fn write(console: &mut Console, relative: &str, contents: &str, force: bool) -> laravel::Result<Outcome> {
    let path = app_path(relative);
    let exists = path.exists();

    if exists && fs::read_to_string(&path).is_ok_and(|current| current == contents) {
        console.line(format!("  {relative}: up to date"));
        return Ok(Outcome::Unchanged);
    }

    if exists && !force {
        console.warn(format!("{relative} already exists, skipping (use --force to overwrite)."));
        return Ok(Outcome::Skipped);
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| fail(&path, &error))?;
    }

    fs::write(&path, contents).map_err(|error| fail(&path, &error))?;
    console.success(format!("{} {relative}", if exists { "Overwrote" } else { "Created" }));

    Ok(if exists { Outcome::Overwritten } else { Outcome::Created })
}

/// Applies `edit` to an existing file. `edit` returns the new contents, `None` when the file
/// already has the change, or `Err` with a hint when it can't find where the change goes.
pub fn edit(console: &mut Console, relative: &str, edit: impl FnOnce(&str) -> Result<Option<String>, String>) -> laravel::Result<Outcome> {
    let path = app_path(relative);
    let Ok(current) = fs::read_to_string(&path) else {
        console.warn(format!("{relative} not found: {}", edit("").err().unwrap_or_default()));
        return Ok(Outcome::Skipped);
    };

    match edit(&current) {
        Ok(Some(updated)) => {
            fs::write(&path, updated).map_err(|error| fail(&path, &error))?;
            console.success(format!("Updated {relative}"));
            Ok(Outcome::Updated)
        }
        Ok(None) => {
            console.line(format!("  {relative}: up to date"));
            Ok(Outcome::Unchanged)
        }
        Err(hint) => {
            console.warn(format!("Could not update {relative} automatically. {hint}"));
            Ok(Outcome::Skipped)
        }
    }
}

/// Reads a file of the application, if it exists.
pub fn read(relative: &str) -> Option<String> {
    fs::read_to_string(app_path(relative)).ok()
}

/// Every `.rs` file under `src/`, with its contents.
pub fn rust_sources() -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    collect(&app_path("src"), &mut files);
    files
}

fn collect(directory: &Path, files: &mut Vec<(PathBuf, String)>) {
    let Ok(entries) = fs::read_dir(directory) else { return };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs")
            && let Ok(contents) = fs::read_to_string(&path)
        {
            files.push((path, contents));
        }
    }
}

fn fail(path: &Path, error: &std::io::Error) -> laravel::Error {
    laravel::abort_with(500, format!("failed to write `{}`: {error}", path.display()))
}

// ---------------------------------------------------------------- text edits (pure)

/// Adds `line` after the last line that starts with `prefix` (or before the first item when
/// there is none), unless the file already has it.
pub fn add_line_after_last(source: &str, prefix: &str, line: &str) -> Option<String> {
    if source.lines().any(|existing| existing.trim() == line.trim()) {
        return None;
    }

    let lines: Vec<&str> = source.lines().collect();
    let position = lines.iter().rposition(|existing| existing.starts_with(prefix)).map(|index| index + 1).or_else(|| {
        // After the leading doc comments and attributes.
        lines.iter().position(|existing| !existing.starts_with("//") && !existing.starts_with("#!") && !existing.trim().is_empty())
    });
    let position = position.unwrap_or(lines.len());
    let mut output: Vec<&str> = lines[..position].to_vec();
    output.push(line);
    output.extend_from_slice(&lines[position..]);

    Some(join(&output, source))
}

/// Inserts `line` before the first line containing `anchor`, with that line's indentation,
/// unless a line equal to `line` exists. `Err` when the anchor is missing.
pub fn insert_before(source: &str, anchor: &str, line: &str) -> Result<Option<String>, ()> {
    if source.lines().any(|existing| existing.trim() == line.trim()) {
        return Ok(None);
    }

    let lines: Vec<&str> = source.lines().collect();
    let Some(index) = lines.iter().position(|existing| existing.contains(anchor)) else {
        return Err(());
    };
    let indent: String = lines[index].chars().take_while(|c| c.is_whitespace()).collect();
    let inserted = format!("{indent}{}", line.trim());
    let mut output: Vec<&str> = lines[..index].to_vec();
    output.push(&inserted);
    output.extend_from_slice(&lines[index..]);

    Ok(Some(join(&output, source)))
}

fn join(lines: &[&str], original: &str) -> String {
    let mut output = lines.join("\n");

    if original.ends_with('\n') || original.is_empty() {
        output.push('\n');
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_adds_a_module_after_the_last_one() {
        let source = "mod app;\npub mod config;\nmod console;\n\npub use app::create;\n";
        let updated = add_line_after_last(source, "pub mod ", "pub mod admin;").unwrap();

        assert_eq!(updated, "mod app;\npub mod config;\npub mod admin;\nmod console;\n\npub use app::create;\n");
        assert_eq!(add_line_after_last(&updated, "pub mod ", "pub mod admin;"), None);
    }

    #[test]
    fn it_adds_a_module_after_the_doc_comment_when_there_is_none() {
        let source = "//! Docs.\n\nuse a::b;\n";

        assert_eq!(add_line_after_last(source, "mod ", "mod post;").unwrap(), "//! Docs.\n\nmod post;\nuse a::b;\n");
    }

    #[test]
    fn it_inserts_before_an_anchor_with_its_indentation() {
        let source = "fn routes() {\n    Panel::new()\n        .brand(\"A\")\n        .routes(route);\n}\n";
        let updated = insert_before(source, ".routes(route)", ".resource(post::PostResource)").unwrap().unwrap();

        assert!(updated.contains("        .resource(post::PostResource)\n        .routes(route);"));
        assert_eq!(insert_before(&updated, ".routes(route)", ".resource(post::PostResource)"), Ok(None));
        assert_eq!(insert_before(source, "nowhere", "x"), Err(()));
    }
}
