use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{format, locale_from_app, Locale};

use crate::commands::artifacts::absolutize_in_project;

use super::model::{load_prototype, save_prototype, PrototypeWrite};

const MAX_ASSET_BYTES: usize = 1536 * 1024;
pub(super) const MAX_TOTAL_ASSET_BYTES: usize = 6 * 1024 * 1024;
const MAX_NAME_CHARS: usize = 60;
pub(super) const DATA_URI_PREFIX: &str = "data:";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypePutAssetArgs {
    pub project_id: i64,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub data_uri: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub remove: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeAssetsResult {
    pub id: String,
    pub assets: Vec<String>,
}

fn mime_of(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "woff2" => Some("font/woff2"),
        "woff" => Some("font/woff"),
        _ => None,
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= MAX_NAME_CHARS && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn data_uri_from_path(locale: Locale, path: &Path, name: &str) -> Result<String, String> {
    let invalid = || format(locale, "prototype.errors.assetInvalid", &[("name", name)]);
    let mime = mime_of(path).ok_or_else(invalid)?;
    let bytes = std::fs::read(path).map_err(|err| format(locale, "prototype.errors.assetRead", &[("path", &path.display().to_string()), ("error", &err.to_string())]))?;
    if bytes.len() > MAX_ASSET_BYTES {
        return Err(format(locale, "prototype.errors.assetTooLarge", &[("name", name), ("limit", &MAX_ASSET_BYTES.to_string())]));
    }
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub(crate) fn prototype_put_asset_exec(app: &AppHandle, args: PrototypePutAssetArgs) -> Result<PrototypeAssetsResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    if !valid_name(&args.name) {
        return Err(format(locale, "prototype.errors.assetInvalid", &[("name", &args.name)]));
    }
    if args.remove {
        proto.assets.remove(&args.name);
    } else {
        let data = match (&args.data_uri, &args.path) {
            (Some(uri), _) if uri.starts_with(DATA_URI_PREFIX) => uri.clone(),
            (_, Some(path)) => data_uri_from_path(locale, &absolutize_in_project(db, args.project_id, Path::new(path)), &args.name)?,
            _ => return Err(format(locale, "prototype.errors.opMissingField", &[("op", "put_asset"), ("field", "dataUri|path")])),
        };
        if data.len() > MAX_ASSET_BYTES * 4 / 3 + 64 {
            return Err(format(locale, "prototype.errors.assetTooLarge", &[("name", &args.name), ("limit", &MAX_ASSET_BYTES.to_string())]));
        }
        proto.assets.insert(args.name.clone(), data);
        let total: usize = proto.assets.values().map(String::len).sum();
        if total > MAX_TOTAL_ASSET_BYTES {
            return Err(format(locale, "prototype.errors.assetsTotalTooLarge", &[("limit", &MAX_TOTAL_ASSET_BYTES.to_string())]));
        }
    }
    save_prototype(app, db, PrototypeWrite::new(args.project_id, &args.id), &proto)?;
    Ok(PrototypeAssetsResult { id: args.id, assets: proto.assets.keys().cloned().collect() })
}
