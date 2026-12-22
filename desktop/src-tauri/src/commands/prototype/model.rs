use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::db::{normalize_prototype_body, ArtifactDocument, ArtifactDocumentPatch, Db, KIND_PROTOTYPE};
use crate::events::VokiaEvent;
use crate::i18n::{format, locale_from_app, Locale};
use crate::orchestrator::emit;

use crate::commands::artifacts::notify_artifacts_changed;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeTokens {
    #[serde(default = "default_radius")]
    pub radius: i32,
    #[serde(default = "default_gap")]
    pub gap: i32,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_font")]
    pub font: String,
}

fn default_radius() -> i32 {
    10
}
fn default_gap() -> i32 {
    14
}
fn default_theme() -> String {
    "light".to_string()
}
fn default_font() -> String {
    "system".to_string()
}

impl Default for PrototypeTokens {
    fn default() -> Self {
        Self {
            radius: default_radius(),
            gap: default_gap(),
            theme: default_theme(),
            font: default_font(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeNode {
    #[serde(default = "default_node_type", rename = "type")]
    pub node_type: String,
    pub tag: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub style: BTreeMap<String, String>,
    #[serde(default)]
    pub children: Vec<String>,
}

fn default_node_type() -> String {
    "element".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeFrame {
    pub id: String,
    pub title: String,
    #[serde(default = "default_width")]
    pub width: i32,
    #[serde(default = "default_height")]
    pub height: i32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "default_revision")]
    pub revision: i64,
    #[serde(default)]
    pub root_ids: Vec<String>,
    #[serde(default)]
    pub nodes: BTreeMap<String, PrototypeNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

pub(super) fn default_width() -> i32 {
    460
}
pub(super) fn default_height() -> i32 {
    360
}
fn default_revision() -> i64 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeComment {
    pub id: String,
    pub frame_id: String,
    #[serde(default)]
    pub selector: String,
    pub text: String,
    #[serde(default)]
    pub author: String,
    pub created_at: i64,
    #[serde(default)]
    pub resolved: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeDocument {
    #[serde(default = "default_schema_version")]
    pub schema_version: i32,
    #[serde(default)]
    pub tokens: PrototypeTokens,
    #[serde(default)]
    pub frames: Vec<PrototypeFrame>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<PrototypeComment>,
    // Nome -> data URI; o HTML referencia como `asset:<nome>`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assets: BTreeMap<String, String>,
    // Nome -> HTML do componente reutilizável; gravado em components/<Nome>.html e expandido no render.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub components: BTreeMap<String, String>,
}

fn default_schema_version() -> i32 {
    1
}

// Espaço entre frames vizinhos no canvas; o frontend usa o mesmo valor para posicionar e auto-organizar telas.
pub(super) const FRAME_GAP: i32 = 96;
pub(super) const FRAME_GAP_Y: i32 = 88;
pub(super) const FRAME_HEADER_HEIGHT: i32 = 38;
const MAX_ROW_WIDTH: i32 = 2400;

fn frames_overlap(ax: i32, ay: i32, aw: i32, ah: i32, other: &PrototypeFrame) -> bool {
    let a_bottom = ay + ah + FRAME_HEADER_HEIGHT;
    let b_bottom = other.y + other.height + FRAME_HEADER_HEIGHT;
    ax < other.x + other.width + FRAME_GAP / 2
        && ax + aw + FRAME_GAP / 2 > other.x
        && ay < b_bottom
        && a_bottom > other.y
}

impl PrototypeDocument {
    // Frame novo sem posição entra na linha atual até MAX_ROW_WIDTH, ou abre nova linha abaixo sem sobrepor ninguém.
    pub(super) fn next_free_position(&self, width: i32, height: i32) -> (i32, i32) {
        if self.frames.is_empty() {
            return (0, 0);
        }
        let max_bottom = self
            .frames
            .iter()
            .map(|f| f.y + f.height + FRAME_HEADER_HEIGHT)
            .max()
            .unwrap_or(0);
        let row_y = self.frames.iter().map(|f| f.y).max().unwrap_or(0);
        let row_next_x = self
            .frames
            .iter()
            .filter(|f| (f.y - row_y).abs() <= FRAME_HEADER_HEIGHT)
            .map(|f| f.x + f.width + FRAME_GAP)
            .max()
            .unwrap_or(0);
        let (x, mut y) = if row_next_x + width <= MAX_ROW_WIDTH {
            (row_next_x, row_y)
        } else {
            (0, max_bottom + FRAME_GAP_Y)
        };
        for _ in 0..=self.frames.len() {
            let Some(blocker) = self.frames.iter().find(|f| frames_overlap(x, y, width, height, f)) else {
                break;
            };
            y = blocker.y + blocker.height + FRAME_HEADER_HEIGHT + FRAME_GAP_Y;
        }
        (x, y)
    }

    pub(super) fn frame_mut(&mut self, locale: Locale, frame_id: &str) -> Result<&mut PrototypeFrame, String> {
        self.frames
            .iter_mut()
            .find(|frame| frame.id == frame_id)
            .ok_or_else(|| format(locale, "prototype.errors.frameNotFound", &[("frameId", frame_id)]))
    }

    pub(super) fn frame_ids(&self) -> Vec<String> {
        self.frames.iter().map(|frame| frame.id.clone()).collect()
    }
}

pub(super) fn load_prototype(
    db: &Db,
    locale: Locale,
    project_id: i64,
    id: &str,
) -> Result<(ArtifactDocument, PrototypeDocument), String> {
    let artifact = db.get_artifact(project_id, id).map_err(|e| e.to_string())?;
    let crate::db::ArtifactDetail::Document(doc) = artifact else {
        return Err(format(locale, "prototype.errors.notPrototype", &[("id", id)]));
    };
    if doc.kind != KIND_PROTOTYPE {
        return Err(format(locale, "prototype.errors.wrongKind", &[("id", id), ("kind", &doc.kind)]));
    }
    if let Some(ref file_path) = doc.file_path {
        if let Some(from_disk) = super::storage::read_prototype_files(std::path::Path::new(file_path)) {
            return Ok((doc, from_disk));
        }
    }
    let proto = prototype_from_body(locale, id, &doc)?;
    Ok((doc, proto))
}

// Os frames vivem nos arquivos do manifesto; o corpo do documento é a cópia usada quando eles não existem
// e a fonte do que um restauro de versão devolve.
pub(super) fn prototype_from_body(locale: Locale, id: &str, doc: &ArtifactDocument) -> Result<PrototypeDocument, String> {
    serde_json::from_str(&normalize_prototype_body(&doc.title, &doc.body))
        .map_err(|err| format(locale, "prototype.errors.invalidJson", &[("id", id), ("error", &err.to_string())]))
}

// Uma gravação de protótipo: quem escreveu e onde, para a tela mostrar o cursor do agente ao vivo.
pub(super) struct PrototypeWrite<'a> {
    pub project_id: i64,
    pub id: &'a str,
    pub frame_id: Option<&'a str>,
    pub author: Option<&'a str>,
    pub focus: Option<&'a str>,
}

impl<'a> PrototypeWrite<'a> {
    pub(super) fn new(project_id: i64, id: &'a str) -> Self {
        Self { project_id, id, frame_id: None, author: None, focus: None }
    }
}

// A leitura prefere os arquivos ao corpo: quem muda o corpo por outro caminho (restaurar, editar, duplicar)
// precisa regravá-los, senão o protótipo continua mostrando o conteúdo antigo.
pub(crate) fn mirror_prototype_body(app: &AppHandle, db: &Db, project_id: i64, doc: ArtifactDocument) -> Result<ArtifactDocument, String> {
    if doc.kind != KIND_PROTOTYPE {
        return Ok(doc);
    }
    let proto = prototype_from_body(locale_from_app(app), &doc.id, &doc)?;
    let manifest_path = super::storage::write_prototype_files(app, project_id, &doc.id, &proto)?;
    let patch = ArtifactDocumentPatch { file_path: Some(manifest_path.to_string_lossy().into_owned()), ..Default::default() };
    db.update_artifact_document(project_id, &doc.id, patch).map_err(|e| e.to_string())
}

pub(super) fn save_prototype(
    app: &AppHandle,
    db: &Db,
    write: PrototypeWrite<'_>,
    proto: &PrototypeDocument,
) -> Result<ArtifactDocument, String> {
    let manifest_path = super::storage::write_prototype_files(app, write.project_id, write.id, proto)?;
    let manifest_str = manifest_path.to_string_lossy().into_owned();
    let body = serde_json::to_string(proto).map_err(|e| e.to_string())?;
    let updated = db
        .update_artifact_document(
            write.project_id,
            write.id,
            ArtifactDocumentPatch {
                body: Some(body),
                file_path: Some(manifest_str),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
    announce_change(app, &write, proto);
    Ok(updated)
}

pub(super) fn announce_change(app: &AppHandle, write: &PrototypeWrite<'_>, proto: &PrototypeDocument) {
    let revision = write
        .frame_id
        .and_then(|fid| proto.frames.iter().find(|frame| frame.id == fid))
        .map(|frame| frame.revision);
    let _ = emit(
        app,
        VokiaEvent::PrototypeChanged {
            project_id: write.project_id,
            id: write.id.to_string(),
            frame_id: write.frame_id.map(str::to_string),
            revision,
            author: write.author.map(str::to_string),
            focus: write.focus.map(str::to_string),
        },
    );
    notify_artifacts_changed(app, write.project_id);
}
