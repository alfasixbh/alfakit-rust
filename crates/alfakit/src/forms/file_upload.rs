//! `FileUpload`: files uploaded to a temporary place first (`POST _alfakit/uploads`, keys
//! `tmp:<ulid>.<ext>`), then moved to the field's disk and directory when the form is saved.
//! The state is a list of paths; a single-file field stores one path.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use laravel::storage;
use laravel::validation::{Field as RuleField, InputValue, Rule, RuleError, ValidationRule};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::base::{FieldBase, truthy};
use super::rules::Count;
use super::select::to_list;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::source::BoxFuture;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

/// The prefix of temporary upload keys.
pub const TEMPORARY_PREFIX: &str = "tmp:";

/// Where temporary uploads live on the default disk.
pub const TEMPORARY_DIRECTORY: &str = "alfakit-tmp";

/// How long an upload policy token is valid (seconds).
const POLICY_TTL: i64 = 43_200;

/// The largest upload without a `max_size` (kilobytes), as PHP's `alfakit.uploads.max_size_kb`.
pub const DEFAULT_MAX_KB: u64 = 12_288;

/// The UI strings of this module: AlfaKit's translation keys (PHP `lang/en/forms.php`), and
/// Laravel's own `max` rule message, which is English as the validator's other messages.
pub(crate) mod text {
    pub const IMAGES: &str = "forms.file_upload.types.images";
    pub const VIDEOS: &str = "forms.file_upload.types.videos";
    pub const AUDIO: &str = "forms.file_upload.types.audio";
    pub const TEXT: &str = "forms.file_upload.types.text";
    pub const INVALID_TYPE: &str = "forms.file_upload.invalid_type";
    pub const TOO_LARGE: &str = "The file may not be greater than :max kilobytes.";
    pub const UNAVAILABLE: &str = "forms.file_upload.unavailable";
}

const FILE_TYPE_LABELS: &[(&str, &str)] = &[
    ("image/png", "PNG"),
    ("image/jpeg", "JPG"),
    ("image/jpg", "JPG"),
    ("image/pjpeg", "JPG"),
    ("image/webp", "WebP"),
    ("image/gif", "GIF"),
    ("image/svg+xml", "SVG"),
    ("image/x-icon", "ICO"),
    ("image/vnd.microsoft.icon", "ICO"),
    ("image/avif", "AVIF"),
    ("image/heic", "HEIC"),
    ("image/bmp", "BMP"),
    ("image/tiff", "TIFF"),
    ("application/pdf", "PDF"),
    ("application/zip", "ZIP"),
    ("application/json", "JSON"),
    ("text/plain", "TXT"),
    ("text/csv", "CSV"),
    ("text/markdown", "Markdown"),
    ("application/msword", "DOC"),
    ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", "DOCX"),
    ("application/vnd.ms-excel", "XLS"),
    ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "XLSX"),
    ("application/vnd.oasis.opendocument.text", "ODT"),
    ("application/vnd.oasis.opendocument.spreadsheet", "ODS"),
    ("application/vnd.oasis.opendocument.presentation", "ODP"),
    ("application/vnd.ms-powerpoint", "PPT"),
    ("application/vnd.openxmlformats-officedocument.presentationml.presentation", "PPTX"),
    ("audio/mpeg", "MP3"),
    ("video/mp4", "MP4"),
    ("video/quicktime", "MOV"),
];

fn type_label(kind: &str, extensions: &HashMap<String, String>, scope: &Scope) -> String {
    if let Some((_, label)) = FILE_TYPE_LABELS.iter().find(|(known, _)| *known == kind) {
        return (*label).to_owned();
    }

    if let Some(extension) = extensions.get(kind) {
        return extension.to_uppercase();
    }

    let Some((group, subtype)) = kind.split_once('/') else {
        return kind.trim_start_matches('.').to_uppercase();
    };

    if subtype == "*" {
        return match group {
            "image" => scope.t(text::IMAGES),
            "video" => scope.t(text::VIDEOS),
            "audio" => scope.t(text::AUDIO),
            "text" => scope.t(text::TEXT),
            other => other.to_uppercase(),
        };
    }

    let subtype = subtype.split('+').next().unwrap_or(subtype);
    let subtype = subtype.rsplit('.').next().unwrap_or(subtype);

    subtype.strip_prefix("x-").unwrap_or(subtype).to_uppercase()
}

fn position(value: Option<&str>, center: bool) -> Option<&'static str> {
    let value = value?.to_lowercase();

    match () {
        _ if value.contains("left") || value.contains("start") => Some("start"),
        _ if value.contains("right") || value.contains("end") => Some("end"),
        _ if center && value.contains("center") => Some("center"),
        _ => None,
    }
}

fn is_aspect_ratio(ratio: &str) -> bool {
    ratio.split_once(':').is_some_and(|(width, height)| width.parse::<f64>().is_ok_and(|w| w > 0.0) && height.parse::<f64>().is_ok_and(|h| h > 0.0))
}

/// What the temporary upload endpoint accepts for a field: sealed in `uploadPolicy`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UploadPolicy {
    pub max: Option<u64>,
    pub types: Option<Vec<String>>,
    pub owner: String,
    pub exp: i64,
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_secs() as i64).unwrap_or_default()
}

/// The owner of temporary uploads: the signed-in user.
pub fn owner_of(user_key: &Value) -> String {
    match user_key {
        Value::String(key) => format!("user:{key}"),
        other => format!("user:{other}"),
    }
}

impl UploadPolicy {
    /// The sealed policy, or `None` when the field has neither a size limit nor types.
    pub fn token(max: Option<u64>, types: Option<Vec<String>>, owner: String) -> Option<String> {
        let types = types.filter(|types| !types.is_empty());
        let max = max.filter(|max| *max > 0);

        // Sealing needs the application's key: outside a request (unit tests) there is none.
        if (max.is_none() && types.is_none()) || laravel::context::Context::current().is_none() {
            return None;
        }

        laravel::crypt::encrypt(&Self { max, types, owner, exp: unix_now() + POLICY_TTL }).ok()
    }

    /// The policy of a token, or the defaults when it is missing, forged, someone else's or old.
    pub fn open(token: Option<&str>, owner: &str) -> Self {
        let defaults = Self { max: Some(DEFAULT_MAX_KB), types: None, owner: owner.to_owned(), exp: 0 };
        let Some(policy) = token.filter(|token| !token.is_empty()).and_then(|token| laravel::crypt::decrypt::<Self>(token).ok()) else {
            return defaults;
        };

        if policy.owner != owner || policy.exp < unix_now() {
            return defaults;
        }

        Self { max: policy.max.or(Some(DEFAULT_MAX_KB)), ..policy }
    }

    /// Whether a file of this type and name may be uploaded.
    pub fn accepts(&self, mime: &str, name: &str) -> bool {
        let Some(types) = &self.types else { return true };
        let mime = mime.to_lowercase();
        let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default();

        types.iter().any(|kind| {
            let kind = kind.trim().to_lowercase();

            if let Some(dotted) = kind.strip_prefix('.') {
                dotted == extension
            } else if let Some(group) = kind.strip_suffix("/*") {
                mime.starts_with(&format!("{group}/"))
            } else {
                mime == kind
            }
        })
    }
}

/// A temporary upload's metadata (`alfakit-tmp/<name>.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TemporaryUpload {
    pub name: String,
    pub size: u64,
    pub mime: String,
    pub owner: String,
}

/// The file name of a temporary key (`tmp:01H….pdf` → `01H….pdf`), when it is one.
pub fn temporary_name(key: &str) -> Option<&str> {
    let name = key.strip_prefix(TEMPORARY_PREFIX)?;
    let valid = !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') && !name.starts_with('.');

    valid.then_some(name)
}

/// Reads a temporary upload's metadata.
pub async fn find_temporary(key: &str) -> Option<TemporaryUpload> {
    let name = temporary_name(key)?;
    let disk = storage::default_disk().ok()?;

    disk.json::<TemporaryUpload>(&format!("{TEMPORARY_DIRECTORY}/{name}.json")).await.ok()
}

#[derive(Clone, Debug, Default)]
struct FileInformation {
    name: Option<String>,
    size: Option<u64>,
    url: Option<String>,
    missing: bool,
    temporary: bool,
}

/// A file field.
#[derive(Clone)]
pub struct FileUpload {
    pub(crate) base: FieldBase,
    disk: Option<String>,
    directory: Option<String>,
    multiple: bool,
    image: bool,
    avatar: bool,
    accepted_file_types: Option<Vec<String>>,
    max_size: Option<u64>,
    min_size: Option<u64>,
    max_files: Option<usize>,
    min_files: Option<usize>,
    downloadable: bool,
    openable: bool,
    previewable: bool,
    reorderable: bool,
    deletable: bool,
    pasteable: bool,
    append_files: bool,
    panel_layout: Option<String>,
    panel_aspect_ratio: Option<String>,
    image_preview_height: Option<u32>,
    image_crop_aspect_ratio: Option<String>,
    image_aspect_ratios: Vec<String>,
    image_resize_mode: Option<String>,
    image_resize_target_width: Option<u32>,
    image_resize_target_height: Option<u32>,
    uploading_message: Option<String>,
    image_editor: bool,
    image_editor_aspect_ratios: Option<Vec<Option<String>>>,
    circle_cropper: bool,
    image_editor_mode: Option<u8>,
    image_editor_empty_fill_color: Option<String>,
    image_editor_viewport: Option<(u32, u32)>,
    image_dimensions: Map<String, Value>,
    max_parallel_uploads: Option<u32>,
    mime_type_map: Map<String, Value>,
    remove_button_position: Option<String>,
    progress_indicator_position: Option<String>,
    upload_button_position: Option<String>,
    fetch_file_information: bool,
    loaded: Arc<RwLock<HashMap<String, FileInformation>>>,
}

field_methods!(FileUpload);
field_component!(FileUpload);

impl FileUpload {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::choice(name),
            disk: None,
            directory: None,
            multiple: false,
            image: false,
            avatar: false,
            accepted_file_types: None,
            max_size: None,
            min_size: None,
            max_files: None,
            min_files: None,
            downloadable: false,
            openable: false,
            previewable: true,
            reorderable: false,
            deletable: true,
            pasteable: true,
            append_files: true,
            panel_layout: Some("compact".into()),
            panel_aspect_ratio: None,
            image_preview_height: None,
            image_crop_aspect_ratio: None,
            image_aspect_ratios: Vec::new(),
            image_resize_mode: None,
            image_resize_target_width: None,
            image_resize_target_height: None,
            uploading_message: None,
            image_editor: false,
            image_editor_aspect_ratios: None,
            circle_cropper: false,
            image_editor_mode: None,
            image_editor_empty_fill_color: None,
            image_editor_viewport: None,
            image_dimensions: Map::new(),
            max_parallel_uploads: None,
            mime_type_map: Map::new(),
            remove_button_position: None,
            progress_indicator_position: None,
            upload_button_position: None,
            fetch_file_information: true,
            loaded: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// The disk files are saved on (default: the application's default disk).
    #[must_use]
    pub fn disk(mut self, disk: impl Into<String>) -> Self {
        self.disk = Some(disk.into());
        self
    }

    /// The directory files are saved in.
    #[must_use]
    pub fn directory(mut self, directory: impl Into<String>) -> Self {
        self.directory = Some(directory.into().trim_matches('/').to_owned());
        self
    }

    /// Several files; the state is a list.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }

    /// Images only (`image/*`), with previews.
    #[must_use]
    pub fn image(mut self) -> Self {
        self.image = true;
        self
    }

    /// A round image cropped square.
    #[must_use]
    pub fn avatar(mut self) -> Self {
        self.image = true;
        self.avatar = true;
        self.panel_layout = Some("circle".into());
        self.image_crop_aspect_ratio = Some("1:1".into());
        self
    }

    /// MIME types (`image/png`, `image/*`) or extensions (`.csv`).
    #[must_use]
    pub fn accepted_file_types(mut self, types: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.accepted_file_types = Some(types.into_iter().map(Into::into).collect());
        self
    }

    /// In kilobytes.
    #[must_use]
    pub fn max_size(mut self, kilobytes: u64) -> Self {
        self.max_size = Some(kilobytes);
        self
    }

    /// In kilobytes.
    #[must_use]
    pub fn min_size(mut self, kilobytes: u64) -> Self {
        self.min_size = Some(kilobytes);
        self
    }

    /// Sets `max_files` (max files).
    #[must_use]
    pub fn max_files(mut self, count: usize) -> Self {
        self.max_files = Some(count);
        self
    }

    /// Sets `min_files` (min files).
    #[must_use]
    pub fn min_files(mut self, count: usize) -> Self {
        self.min_files = Some(count);
        self
    }

    /// Sets `downloadable` (downloadable).
    #[must_use]
    pub fn downloadable(mut self) -> Self {
        self.downloadable = true;
        self
    }

    /// Sets `openable` (openable).
    #[must_use]
    pub fn openable(mut self) -> Self {
        self.openable = true;
        self
    }

    /// Sets `previewable` (previewable).
    #[must_use]
    pub fn previewable(mut self, previewable: bool) -> Self {
        self.previewable = previewable;
        self
    }

    /// Sets `reorderable` (reorderable).
    #[must_use]
    pub fn reorderable(mut self) -> Self {
        self.reorderable = true;
        self
    }

    /// Sets `deletable` (deletable).
    #[must_use]
    pub fn deletable(mut self, deletable: bool) -> Self {
        self.deletable = deletable;
        self
    }

    /// Sets `pasteable` (pasteable).
    #[must_use]
    pub fn pasteable(mut self, pasteable: bool) -> Self {
        self.pasteable = pasteable;
        self
    }

    /// `false`: new uploads go first.
    #[must_use]
    pub fn append_files(mut self, append: bool) -> Self {
        self.append_files = append;
        self
    }

    /// `"compact"` (default), `"integrated"`, `"grid"` or `"circle"`.
    #[must_use]
    pub fn panel_layout(mut self, layout: impl Into<String>) -> Self {
        self.panel_layout = Some(layout.into());
        self
    }

    /// `"16:9"`.
    #[must_use]
    pub fn panel_aspect_ratio(mut self, ratio: impl Into<String>) -> Self {
        self.panel_aspect_ratio = Some(ratio.into());
        self
    }

    /// In pixels.
    #[must_use]
    pub fn image_preview_height(mut self, pixels: u32) -> Self {
        self.image_preview_height = Some(pixels);
        self
    }

    /// Sets `image_crop_aspect_ratio` (image crop aspect ratio).
    #[must_use]
    pub fn image_crop_aspect_ratio(mut self, ratio: impl Into<String>) -> Self {
        self.image_crop_aspect_ratio = Some(ratio.into());
        self
    }

    /// The aspect ratios images must have (`["16:9", "4:3"]`).
    #[must_use]
    pub fn image_aspect_ratio(mut self, ratios: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.image_aspect_ratios = ratios.into_iter().map(Into::into).filter(|ratio: &String| is_aspect_ratio(ratio)).collect();
        self
    }

    /// Crops images to `ratio` (or the first `image_aspect_ratio`) before uploading.
    #[must_use]
    pub fn automatically_crop_images_to_aspect_ratio(mut self, ratio: Option<&str>) -> Self {
        self.image_crop_aspect_ratio = ratio.map(str::to_owned).or_else(|| self.image_aspect_ratios.first().cloned());
        self
    }

    /// Filament v4 name of `image_resize_mode`.
    #[must_use]
    pub fn automatically_resize_images_mode(self, mode: impl Into<String>) -> Self {
        self.image_resize_mode(mode)
    }

    /// Filament v4 name of `image_resize_target_width`.
    #[must_use]
    pub fn automatically_resize_images_to_width(self, pixels: u32) -> Self {
        self.image_resize_target_width(pixels)
    }

    /// Filament v4 name of `image_resize_target_height`.
    #[must_use]
    pub fn automatically_resize_images_to_height(self, pixels: u32) -> Self {
        self.image_resize_target_height(pixels)
    }

    /// `"cover"`, `"contain"` or `"force"`.
    #[must_use]
    pub fn image_resize_mode(mut self, mode: impl Into<String>) -> Self {
        self.image_resize_mode = Some(mode.into());
        self
    }

    /// Sets `image_resize_target_width` (image resize target width).
    #[must_use]
    pub fn image_resize_target_width(mut self, pixels: u32) -> Self {
        self.image_resize_target_width = Some(pixels);
        self
    }

    /// Sets `image_resize_target_height` (image resize target height).
    #[must_use]
    pub fn image_resize_target_height(mut self, pixels: u32) -> Self {
        self.image_resize_target_height = Some(pixels);
        self
    }

    /// Sets `uploading_message` (uploading message).
    #[must_use]
    pub fn uploading_message(mut self, message: impl Into<String>) -> Self {
        self.uploading_message = Some(message.into());
        self
    }

    /// An image editor (crop, rotate, flip) before uploading.
    #[must_use]
    pub fn image_editor(mut self) -> Self {
        self.image_editor = true;
        self
    }

    /// The editor's aspect ratios (`None` is free).
    #[must_use]
    pub fn image_editor_aspect_ratios(mut self, ratios: Vec<Option<&str>>) -> Self {
        self.image_editor_aspect_ratios = Some(ratios.into_iter().map(|ratio| ratio.map(str::to_owned)).collect());
        self
    }

    /// A round crop (square ratio).
    #[must_use]
    pub fn circle_cropper(mut self) -> Self {
        self.circle_cropper = true;
        self
    }

    /// Cropper.js view mode, 0 to 3.
    #[must_use]
    pub fn image_editor_mode(mut self, mode: u8) -> Self {
        self.image_editor_mode = Some(mode);
        self
    }

    /// Sets `image_editor_empty_fill_color` (image editor empty fill color).
    #[must_use]
    pub fn image_editor_empty_fill_color(mut self, color: impl Into<String>) -> Self {
        self.image_editor_empty_fill_color = Some(color.into());
        self
    }

    /// Sets `image_editor_viewport` (image editor viewport).
    #[must_use]
    pub fn image_editor_viewport(mut self, width: u32, height: u32) -> Self {
        self.image_editor_viewport = Some((width, height));
        self
    }

    /// Pixel limits: `min_width`, `max_width`, `min_height`, `max_height` (`None` for no limit).
    #[must_use]
    pub fn image_dimensions(mut self, min_width: Option<u32>, max_width: Option<u32>, min_height: Option<u32>, max_height: Option<u32>) -> Self {
        for (key, value) in [("minWidth", min_width), ("maxWidth", max_width), ("minHeight", min_height), ("maxHeight", max_height)] {
            if let Some(value) = value {
                self.image_dimensions.insert(key.into(), json!(value));
            }
        }
        self
    }

    /// Sets `max_parallel_uploads` (max parallel uploads).
    #[must_use]
    pub fn max_parallel_uploads(mut self, count: u32) -> Self {
        self.max_parallel_uploads = Some(count.max(1));
        self
    }

    /// Extensions the browser may not know, by MIME type: `[("cst", "application/x-custom")]`.
    #[must_use]
    pub fn mime_type_map(mut self, map: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        for (extension, mime) in map {
            self.mime_type_map.insert(extension.into(), Value::String(mime.into()));
        }
        self
    }

    /// `"left"`/`"start"` or `"right"`/`"end"`.
    #[must_use]
    pub fn remove_uploaded_file_button_position(mut self, position: impl Into<String>) -> Self {
        self.remove_button_position = Some(position.into());
        self
    }

    /// Sets `upload_progress_indicator_position` (upload progress indicator position).
    #[must_use]
    pub fn upload_progress_indicator_position(mut self, position: impl Into<String>) -> Self {
        self.progress_indicator_position = Some(position.into());
        self
    }

    /// `"start"`, `"center"` or `"end"`.
    #[must_use]
    pub fn upload_button_position(mut self, position: impl Into<String>) -> Self {
        self.upload_button_position = Some(position.into());
        self
    }

    /// Whether stored files' sizes and existence are read from the disk (default on).
    #[must_use]
    pub fn fetch_file_information(mut self, fetch: bool) -> Self {
        self.fetch_file_information = fetch;
        self
    }

    fn accepted_types(&self) -> Option<Vec<String>> {
        match &self.accepted_file_types {
            Some(types) => Some(types.clone()),
            None if self.image => Some(vec!["image/*".into()]),
            None => None,
        }
    }

    fn accepted_types_label(&self, scope: &Scope) -> Option<String> {
        let types = self.accepted_types()?;
        let extensions: HashMap<String, String> = self.mime_type_map.iter().rev().filter_map(|(extension, mime)| mime.as_str().map(|mime| (mime.to_lowercase(), extension.clone()))).collect();
        let mut labels: Vec<String> = Vec::new();

        for kind in types {
            let kind = kind.trim().to_lowercase();
            if kind.is_empty() {
                continue;
            }
            let label = type_label(&kind, &extensions, scope);
            if !labels.contains(&label) {
                labels.push(label);
            }
        }

        (!labels.is_empty()).then(|| labels.join(", "))
    }

    fn editor(&self) -> Value {
        if !self.image_editor {
            return Value::Null;
        }

        let ratios: Vec<Option<String>> = if self.circle_cropper {
            vec![Some("1:1".into())]
        } else {
            self.image_editor_aspect_ratios.clone().unwrap_or_else(|| if self.image_aspect_ratios.is_empty() { vec![None] } else { self.image_aspect_ratios.iter().cloned().map(Some).collect() })
        };
        let mut editor = Map::new();

        editor.insert("aspectRatios".into(), json!(ratios.into_iter().map(|ratio| ratio.filter(|ratio| is_aspect_ratio(ratio))).collect::<Vec<_>>()));
        editor.insert("circle".into(), json!(self.circle_cropper));
        if let Some(mode) = self.image_editor_mode.filter(|mode| *mode <= 3) {
            editor.insert("mode".into(), json!(mode));
        }
        if let Some(color) = &self.image_editor_empty_fill_color {
            editor.insert("emptyFillColor".into(), json!(color));
        }
        if let Some((width, height)) = self.image_editor_viewport.filter(|(width, height)| *width > 0 && *height > 0) {
            editor.insert("viewportWidth".into(), json!(width));
            editor.insert("viewportHeight".into(), json!(height));
        }

        Value::Object(editor)
    }

    fn paths(value: Option<&Value>) -> Vec<String> {
        to_list(value).into_iter().filter_map(|path| path.as_str().map(str::to_owned)).filter(|path| !path.is_empty()).collect()
    }

    fn file_schema(&self, path: &str) -> Value {
        let information = self.loaded.read().ok().and_then(|loaded| loaded.get(path).cloned()).unwrap_or_else(|| FileInformation {
            temporary: path.starts_with(TEMPORARY_PREFIX),
            missing: path.starts_with(TEMPORARY_PREFIX),
            ..FileInformation::default()
        });
        let mut file = Map::new();

        file.insert("path".into(), json!(path));
        file.insert("name".into(), json!(information.name.clone().unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_owned())));
        if let Some(size) = information.size {
            file.insert("size".into(), json!(size));
        }
        if let Some(url) = &information.url {
            file.insert("url".into(), json!(url));
        }
        if information.missing {
            file.insert("missing".into(), json!(true));
        }
        if information.temporary {
            file.insert("temporary".into(), json!(true));
        }

        Value::Object(file)
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let files: Vec<Value> = Self::paths(scope.get(self.base.path())).iter().map(|path| self.file_schema(path)).collect();
        let positions: Map<String, Value> = [
            ("removeButton", position(self.remove_button_position.as_deref(), false)),
            ("progressIndicator", position(self.progress_indicator_position.as_deref(), false)),
            ("uploadButton", position(self.upload_button_position.as_deref(), true)),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key.to_owned(), json!(value))))
        .collect();
        let policy = UploadPolicy::token(self.max_size, if self.mime_type_map.is_empty() { self.accepted_types() } else { None }, owner_of(&scope.user.key));

        let mut props = Map::new();
        props.insert("multiple".into(), truthy(self.multiple));
        props.insert("image".into(), truthy(self.image));
        props.insert("avatar".into(), truthy(self.avatar));
        props.insert("acceptedFileTypes".into(), json!(self.accepted_types()));
        props.insert("acceptedFileTypesLabel".into(), json!(self.accepted_types_label(scope)));
        props.insert("maxSize".into(), json!(self.max_size));
        props.insert("minSize".into(), json!(self.min_size));
        props.insert("maxFiles".into(), if self.multiple { json!(self.max_files) } else { json!(1) });
        props.insert("minFiles".into(), json!(self.min_files));
        props.insert("downloadable".into(), truthy(self.downloadable));
        props.insert("openable".into(), truthy(self.openable));
        props.insert("previewable".into(), json!(self.previewable));
        props.insert("reorderable".into(), truthy(self.reorderable));
        props.insert("deletable".into(), json!(self.deletable));
        props.insert("panelLayout".into(), json!(self.panel_layout));
        props.insert("panelAspectRatio".into(), json!(self.panel_aspect_ratio.clone().filter(|ratio| is_aspect_ratio(ratio))));
        props.insert("imagePreviewHeight".into(), json!(self.image_preview_height));
        props.insert("imageCropAspectRatio".into(), json!(self.image_crop_aspect_ratio));
        props.insert("imageResizeMode".into(), json!(self.image_resize_mode));
        props.insert("imageResizeTargetWidth".into(), json!(self.image_resize_target_width));
        props.insert("imageResizeTargetHeight".into(), json!(self.image_resize_target_height));
        props.insert("uploadingMessage".into(), json!(self.uploading_message));
        props.insert("imageEditor".into(), self.editor());
        props.insert("imageAspectRatio".into(), if self.image_aspect_ratios.is_empty() { Value::Null } else { json!(self.image_aspect_ratios) });
        props.insert("imageDimensions".into(), if self.image_dimensions.is_empty() { Value::Null } else { Value::Object(self.image_dimensions.clone()) });
        props.insert("pasteable".into(), json!(self.pasteable));
        props.insert("maxParallelUploads".into(), json!(self.max_parallel_uploads));
        props.insert("uploadPolicy".into(), json!(policy));
        props.insert("appendFiles".into(), if self.append_files { Value::Null } else { json!(false) });
        props.insert("mimeTypeMap".into(), if self.mime_type_map.is_empty() { Value::Null } else { Value::Object(self.mime_type_map.clone()) });
        props.insert("positions".into(), if positions.is_empty() { Value::Null } else { Value::Object(positions) });
        props.insert("files".into(), Value::Array(files));

        self.base.to_schema("FileUpload", scope, props)
    }

    fn target_disk(&self) -> laravel::Result<storage::Disk> {
        Ok(match &self.disk {
            Some(name) => storage::disk(name)?,
            None => storage::default_disk()?,
        })
    }

    /// The record's stored paths.
    fn stored(&self, scope: &Scope) -> Vec<String> {
        scope.record.as_ref().map(|record| Self::paths(record.get(self.base.path()))).unwrap_or_default()
    }
}

/// A path or a list of paths (PHP wraps a single path before its `array` rule).
struct PathsShape;

impl ValidationRule for PathsShape {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(InputValue::Array(_) | InputValue::String(_) | InputValue::Null) | None => Ok(()),
            _ => Err(field.reject("The :attribute field must be an array.")),
        }
    }
}

/// Each file is a temporary upload of the user's or one of the record's own files.
struct KnownFiles {
    stored: Vec<String>,
    /// `forms.file_upload.unavailable` in the request's language.
    message: String,
}

impl ValidationRule for KnownFiles {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let paths: Vec<String> = match field.value {
            Some(InputValue::Array(items)) => items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect(),
            Some(InputValue::String(path)) => vec![path.clone()],
            _ => return Ok(()),
        };

        for path in paths {
            let known = if path.starts_with(TEMPORARY_PREFIX) { temporary_name(&path).is_some() } else { self.stored.contains(&path) };

            if !known {
                return Err(field.reject(self.message.as_str()));
            }
        }

        Ok(())
    }
}

impl Field for FileUpload {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default.clone().map(|value| json!(Self::paths(Some(&value)))).unwrap_or_else(|| json!([]))
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(json!(Self::paths(record.get(self.base.path()))))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let paths = Self::paths(Some(&value));
        let value = if self.multiple { json!(paths) } else { paths.into_iter().next().map_or(Value::Null, Value::String) };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        let count = Self::paths(scope.get(self.base.path())).len();
        let stored = self.stored(scope);

        self.base.rules_with(scope, |rules| {
            // The browser sends a single file's path as text: a path or a list of paths.
            rules.add("array", Rule::custom(PathsShape));

            if self.multiple {
                if let Some(count) = self.min_files {
                    rules.add(format!("min:{count}"), Rule::custom(Count { count, min: true }));
                }
                if let Some(count) = self.max_files {
                    rules.add(format!("max:{count}"), Rule::custom(Count { count, min: false }));
                }
            } else {
                rules.add("max:1", Rule::custom(Count { count: 1, min: false }));
            }

            rules.push(Rule::custom(KnownFiles { stored, message: scope.t(text::UNAVAILABLE) }));

            for index in 0..count {
                let mut item = FieldRules { omit_presence: true, ..FieldRules::default() };
                item.add("string", Rule::string());
                rules.nest(index.to_string(), item);
            }
        })
    }

    fn load(&self, scope: Scope) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let paths = Self::paths(scope.get(self.base.path()));
            let disk = self.target_disk().ok();
            let mut loaded = HashMap::new();

            for path in paths {
                let mut information = FileInformation::default();

                if path.starts_with(TEMPORARY_PREFIX) {
                    information.temporary = true;
                    match find_temporary(&path).await {
                        Some(upload) => {
                            information.name = Some(upload.name);
                            information.size = Some(upload.size);
                        }
                        None => information.missing = true,
                    }
                } else if let Some(disk) = &disk {
                    information.url = disk.url(&path).await.ok();

                    if self.fetch_file_information {
                        match disk.size(&path).await {
                            Ok(size) => information.size = Some(size),
                            Err(_) => information.missing = true,
                        }
                    }
                }

                loaded.insert(path, information);
            }

            if let Ok(mut current) = self.loaded.write() {
                *current = loaded;
            }

            Ok(())
        })
    }

    fn save(&self, value: Value, scope: Scope) -> BoxFuture<'_, laravel::Result<Option<Value>>> {
        Box::pin(async move {
            let disk = self.target_disk()?;
            let temporary = storage::default_disk()?;
            let owner = owner_of(&scope.user.key);
            let mut saved = Vec::new();

            for path in Self::paths(Some(&value)) {
                let Some(name) = temporary_name(&path) else {
                    saved.push(path);
                    continue;
                };

                // Someone else's or expired uploads are dropped, as PHP drops missing ones.
                let Some(upload) = find_temporary(&path).await.filter(|upload| upload.owner == owner) else { continue };
                let _ = upload;
                let destination = match &self.directory {
                    Some(directory) if !directory.is_empty() => format!("{directory}/{name}"),
                    _ => name.to_owned(),
                };
                let source = format!("{TEMPORARY_DIRECTORY}/{name}");
                let bytes = temporary.get(&source).await?;

                disk.put(&destination, bytes.to_vec()).await?;
                let _ = temporary.delete(&source).await;
                let _ = temporary.delete(&format!("{source}.json")).await;
                saved.push(destination);
            }

            // Files the record had and the form no longer lists are deleted.
            for old in self.stored(&scope) {
                if !saved.contains(&old) {
                    let _ = disk.delete(&old).await;
                }
            }

            Ok(Some(if self.multiple { json!(saved) } else { saved.into_iter().next().map_or(Value::Null, Value::String) }))
        })
    }
}
