use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

use crate::db::DbState;
use crate::events::VokiaEvent;
use crate::i18n::{format, locale_from_app, text};
use crate::orchestrator::emit;

use super::export::theme_css;
use super::model::load_prototype;

const INSPECT_TIMEOUT: Duration = Duration::from_secs(20);
const SHOTS_DIR: &str = "prototype-inspections";
const SCREENSHOT_KEY: &str = "screenshotPng";
const PNG_DATA_PREFIX: &str = "data:image/png;base64,";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeInspectFrameArgs {
    pub project_id: i64,
    pub id: String,
    pub frame_id: String,
    #[serde(default)]
    pub screenshot: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeSubmitInspectionArgs {
    pub request_id: String,
    pub report: Value,
}

fn pending() -> &'static Mutex<HashMap<String, oneshot::Sender<Value>>> {
    static PENDING: OnceLock<Mutex<HashMap<String, oneshot::Sender<Value>>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

fn next_request_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!("inspect-{}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn drop_pending(request_id: &str) {
    if let Ok(mut map) = pending().lock() {
        map.remove(request_id);
    }
}

// Capturas que o agente abre como imagem; fica fora do projeto, na pasta de cache do app.
pub(crate) fn inspections_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|dir| dir.join(SHOTS_DIR))
}

// O PNG chega em base64; o agente recebe o caminho do arquivo para abrir como imagem.
fn store_screenshot(app: &AppHandle, report: &mut Value, id: &str, frame_id: &str, revision: i64) {
    let Some(raw) = report.get(SCREENSHOT_KEY).and_then(Value::as_str).map(str::to_string) else { return };
    report.as_object_mut().map(|obj| obj.remove(SCREENSHOT_KEY));
    let encoded = raw.strip_prefix(PNG_DATA_PREFIX).unwrap_or(&raw);
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else { return };
    let Some(dir) = inspections_dir(app) else { return };
    let path = dir.join(format!("{id}-{frame_id}-r{revision}.png"));
    if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, bytes)).is_ok() {
        report["screenshotPath"] = json!(path.display().to_string());
    }
}

// A renderização mora na janela: o backend pede, a tela mede o frame num iframe fora da vista e responde.
pub(crate) async fn prototype_inspect_frame_exec(app: &AppHandle, args: PrototypeInspectFrameArgs) -> Result<Value, String> {
    let locale = locale_from_app(app);
    let (frame, proto) = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|e| e.to_string())?;
        let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
        let frame = proto.frame_mut(locale, &args.frame_id)?.clone();
        (frame, proto)
    };
    let request_id = next_request_id();
    let (sender, receiver) = oneshot::channel();
    pending().lock().map_err(|e| e.to_string())?.insert(request_id.clone(), sender);
    let event = VokiaEvent::PrototypeInspectRequested {
        project_id: args.project_id,
        request_id: request_id.clone(),
        id: args.id.clone(),
        frame_id: frame.id.clone(),
        html: frame.html.clone().unwrap_or_default(),
        theme_css: theme_css(&proto),
        assets: json!(proto.assets),
        width: frame.width,
        height: frame.height,
        screenshot: args.screenshot,
    };
    if emit(app, event).is_err() {
        drop_pending(&request_id);
        return Err(text(locale, "prototype.errors.inspectNeedsWindow").to_string());
    }
    let mut report = match tokio::time::timeout(INSPECT_TIMEOUT, receiver).await {
        Ok(Ok(report)) => report,
        _ => {
            drop_pending(&request_id);
            return Err(format(locale, "prototype.errors.inspectTimeout", &[("seconds", &INSPECT_TIMEOUT.as_secs().to_string())]));
        }
    };
    store_screenshot(app, &mut report, &args.id, &frame.id, frame.revision);
    report["frameId"] = json!(frame.id);
    report["revision"] = json!(frame.revision);
    Ok(report)
}

pub(crate) fn prototype_submit_inspection_exec(_app: &AppHandle, args: PrototypeSubmitInspectionArgs) -> Result<(), String> {
    let sender = pending().lock().map_err(|e| e.to_string())?.remove(&args.request_id);
    if let Some(sender) = sender {
        let _ = sender.send(args.report);
    }
    Ok(())
}
