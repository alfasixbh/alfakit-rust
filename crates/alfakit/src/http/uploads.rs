//! Temporary uploads of `FileUpload` fields (the PHP package's `UploadController`):
//!
//! - `POST _alfakit/uploads` (multipart `file`, `policy`): stores the file on the default disk
//!   under `alfakit-tmp/` with its metadata and answers `{key: "tmp:<ulid>.<ext>", name, size,
//!   mime}`. The field's sealed policy sets the size limit and the accepted types.
//! - `DELETE _alfakit/uploads` `{key}`: deletes one of the user's temporary uploads.
//!
//! Saving the form moves the files into place (`FileUpload::save`). Chunked uploads are not
//! served: the panel doesn't announce their endpoint, so the client sends files whole.

use std::sync::Arc;

use laravel::axum::Extension;
use laravel::http::{IntoResponse, Json, Response, StatusCode, UploadedFile};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{Valid, Validate};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::forms::file_upload::{TEMPORARY_DIRECTORY, TemporaryUpload, UploadPolicy, find_temporary, owner_of, temporary_name, text};
use crate::panel::{HasPanelUser, Panel, Visit};

/// The multipart body of an upload.
#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct UploadForm {
    #[validate(required)]
    file: UploadedFile,
    policy: Option<String>,
}

/// Registers the upload endpoints in the panel's route group.
pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let _ = panel;

    route.post(
        "/_alfakit/uploads",
        move |Extension(visit): Extension<Visit>, Valid(form): Valid<UploadForm>| async move { store(&owner_of(&super::user_key(&visit)), form, &visit.translator()).await },
    );

    route.delete("/_alfakit/uploads", move |Extension(visit): Extension<Visit>, Json(body): Json<Value>| async move { destroy(&owner_of(&super::user_key(&visit)), body).await });
}

/// Plain text formats accepted by extension when their contents have no signature.
const TEXT_TYPES: &[(&str, &str)] = &[("txt", "text/plain"), ("csv", "text/csv"), ("md", "text/markdown"), ("json", "application/json")];

/// Types never stored, whatever the field accepts (they run in a browser or on a server).
const BLOCKED_TYPES: &[&str] = &["text/html", "image/svg+xml", "application/javascript", "text/javascript", "application/x-php", "application/xhtml+xml"];

fn invalid(message: String) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message, "errors": { "file": [message] } }))).into_response()
}

async fn store(owner: &str, form: UploadForm, translator: &crate::i18n::Translator) -> laravel::Result<Response> {
    let policy = UploadPolicy::open(form.policy.as_deref(), owner);
    let file = form.file;
    let max = policy.max.unwrap_or(crate::forms::file_upload::DEFAULT_MAX_KB);

    if file.size() > max * 1024 {
        return Ok(invalid(text::TOO_LARGE.replace(":max", &max.to_string())));
    }

    // Trust the detected type, never the client's name or Content-Type. Undetected contents
    // are only accepted as plain text formats, by an allowlisted extension.
    let original = file.client_name().to_owned();
    let (mime, extension) = match (file.content_type(), file.extension()) {
        (Some(mime), Some(extension)) => (mime.to_owned(), Some(extension.to_lowercase())),
        _ => match file.client_extension().map(str::to_lowercase).as_deref() {
            Some(extension @ ("txt" | "csv" | "md" | "json")) => {
                (TEXT_TYPES.iter().find(|(known, _)| *known == extension).map_or("text/plain", |(_, mime)| mime).to_owned(), Some(extension.to_owned()))
            }
            _ => ("application/octet-stream".to_owned(), None),
        },
    };

    if BLOCKED_TYPES.contains(&mime.as_str()) || !policy.accepts(&mime, &original) {
        return Ok(invalid(translator.t(text::INVALID_TYPE, &[])));
    }

    let extension = extension.filter(|extension| !extension.is_empty() && extension.len() <= 10 && extension.chars().all(|c| c.is_ascii_alphanumeric()));
    let name = match extension {
        Some(extension) => format!("{}.{extension}", laravel::str::ulid()),
        None => laravel::str::ulid().to_string(),
    };
    let disk = storage::default_disk()?;
    let size = file.size();

    disk.put(&format!("{TEMPORARY_DIRECTORY}/{name}"), file.bytes().await?).await?;
    disk.put(&format!("{TEMPORARY_DIRECTORY}/{name}.json"), serde_json::to_vec(&TemporaryUpload { name: original.clone(), size, mime: mime.clone(), owner: owner.to_owned() })?).await?;

    Ok(Json(json!({ "key": format!("tmp:{name}"), "name": original, "size": size, "mime": mime })).into_response())
}

async fn destroy(owner: &str, body: Value) -> laravel::Result<Response> {
    let key = body["key"].as_str().unwrap_or_default();
    let name = temporary_name(key).or_abort(400)?;

    if find_temporary(key).await.is_some_and(|upload| upload.owner == owner) {
        let disk = storage::default_disk()?;
        let _ = disk.delete(&format!("{TEMPORARY_DIRECTORY}/{name}")).await;
        let _ = disk.delete(&format!("{TEMPORARY_DIRECTORY}/{name}.json")).await;
    }

    Ok(Json(json!({ "ok": true })).into_response())
}
