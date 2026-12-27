use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::commands::artifacts::{
    absolutize_in_project, notify_artifacts_changed, resolve_contained_in_project,
};
use crate::db::{ArtifactDocument, DbState, NewArtifactDocument, KIND_PROTOTYPE};
use crate::i18n::{format, locale_from_app, Locale};

use super::assets::{valid_name, DATA_URI_PREFIX, MAX_TOTAL_ASSET_BYTES};
use super::export::{preview_files, EXPORT_ROOT};
use super::model::{load_prototype, mirror_prototype_body, PrototypeDocument};
use super::storage::{safe_segment, COMPONENTS_DIR, FRAMES_DIR, MANIFEST_FILE};

const ARCHIVE_FORMAT: &str = "vokia-prototype";
const ARCHIVE_VERSION: u32 = 1;
const IMPORT_FAILED: &str = "prototype.errors.importFailed";
const ASSETS_DIR: &str = "assets";
const PREVIEW_DIR: &str = "preview";
const BASE64_MARK: &str = ";base64";
const HTML_EXTENSION: &str = ".html";
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
const MAX_FRAMES: usize = 500;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeExportZipArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(skip)]
    pub contain_in_project: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeImportZipArgs {
    pub project_id: i64,
    pub path: String,
    #[serde(skip)]
    pub contain_in_project: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeZipResult {
    pub path: String,
    pub files: Vec<String>,
}

// Onde está, dentro do zip, o conteúdo de cada tela, componente e asset. O nome original fica na chave: o do arquivo
// perde acentos e espaços.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ArchiveFiles {
    frames: BTreeMap<String, String>,
    components: BTreeMap<String, String>,
    assets: BTreeMap<String, ArchivedAsset>,
}

#[derive(Serialize, Deserialize)]
struct ArchivedAsset {
    path: String,
    // Começo do data URI ("data:image/png;base64"), para o asset voltar com o mesmo tipo.
    header: String,
    base64: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArchiveManifest {
    format: String,
    version: u32,
    // Tipo do artefato guardado no zip, usado pelo importador para saber o que criar. Ausente nos zips mais antigos.
    #[serde(default = "prototype_kind")]
    kind: String,
    title: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    tags: Vec<String>,
    files: ArchiveFiles,
    prototype: PrototypeDocument,
}

fn prototype_kind() -> String {
    KIND_PROTOTYPE.to_string()
}

#[derive(Default)]
struct ArchiveBuilder {
    entries: Vec<(String, Vec<u8>)>,
    taken: BTreeSet<String>,
}

impl ArchiveBuilder {
    // Nomes diferentes podem virar o mesmo arquivo ("Tab Bar" e "Tab_Bar"), e no Windows a caixa não distingue.
    fn add(&mut self, dir: &str, stem: &str, extension: &str, content: Vec<u8>) -> String {
        let path = (1..)
            .map(|n| if n == 1 { format!("{dir}/{stem}{extension}") } else { format!("{dir}/{stem}-{n}{extension}") })
            .find(|path| self.taken.insert(path.to_lowercase()))
            .unwrap_or_default();
        self.entries.push((path.clone(), content));
        path
    }

    fn add_asset(&mut self, name: &str, data_uri: &str) -> ArchivedAsset {
        let (header, payload) = data_uri.split_once(',').unwrap_or((data_uri, ""));
        // Payload que não é base64 válido segue como texto e volta idêntico.
        let decoded = header.ends_with(BASE64_MARK).then(|| STANDARD.decode(payload).ok()).flatten();
        let base64 = decoded.is_some();
        let (stem, extension) = name.rsplit_once('.').unwrap_or((name, "bin"));
        let extension = format!(".{}", safe_segment(extension));
        let content = decoded.unwrap_or_else(|| payload.as_bytes().to_vec());
        ArchivedAsset { path: self.add(ASSETS_DIR, &safe_segment(stem), &extension, content), header: header.to_string(), base64 }
    }

    fn finish(self) -> zip::result::ZipResult<(Vec<u8>, Vec<String>)> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let mut names = Vec::with_capacity(self.entries.len());
        for (name, content) in self.entries {
            writer.start_file(name.as_str(), options)?;
            writer.write_all(&content)?;
            names.push(name);
        }
        Ok((writer.finish()?.into_inner(), names))
    }
}

fn zip_error(locale: Locale, key: &str, path: &Path, error: impl ToString) -> String {
    format(locale, key, &[("path", &path.display().to_string()), ("error", &error.to_string())])
}

fn build_archive(doc: &ArtifactDocument, mut proto: PrototypeDocument) -> Result<(Vec<u8>, Vec<String>), String> {
    let previews = preview_files(&doc.title, &proto);
    let mut builder = ArchiveBuilder::default();
    let mut files = ArchiveFiles::default();
    for frame in &mut proto.frames {
        if let Some(html) = frame.html.take() {
            let path = builder.add(FRAMES_DIR, &safe_segment(&frame.id), HTML_EXTENSION, html.into_bytes());
            files.frames.insert(frame.id.clone(), path);
        }
    }
    for (name, html) in std::mem::take(&mut proto.components) {
        let path = builder.add(COMPONENTS_DIR, &safe_segment(&name), HTML_EXTENSION, html.into_bytes());
        files.components.insert(name, path);
    }
    for (name, data_uri) in std::mem::take(&mut proto.assets) {
        let asset = builder.add_asset(&name, &data_uri);
        files.assets.insert(name, asset);
    }
    let manifest = ArchiveManifest {
        format: ARCHIVE_FORMAT.to_string(),
        version: ARCHIVE_VERSION,
        kind: prototype_kind(),
        title: doc.title.clone(),
        summary: doc.summary.clone(),
        tags: doc.tags.clone(),
        files,
        prototype: proto,
    };
    let manifest = serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?;
    builder.entries.insert(0, (MANIFEST_FILE.to_string(), manifest));
    builder.entries.extend(previews.into_iter().map(|(name, html)| (format!("{PREVIEW_DIR}/{name}"), html.into_bytes())));
    builder.finish().map_err(|error| error.to_string())
}

pub(crate) fn prototype_export_zip_exec(app: &AppHandle, args: PrototypeExportZipArgs) -> Result<PrototypeZipResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let (doc, proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    let relative = args.path.map(PathBuf::from).unwrap_or_else(|| Path::new(EXPORT_ROOT).join(format!("{}.zip", safe_segment(&args.id))));
    let path = if args.contain_in_project {
        resolve_contained_in_project(db, args.project_id, &relative, locale)?
    } else {
        absolutize_in_project(db, args.project_id, &relative)
    };
    let failed = |error: String| zip_error(locale, "prototype.errors.exportFailed", &path, error);
    let (bytes, files) = build_archive(&doc, proto).map_err(failed)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| failed(error.to_string()))?;
    }
    std::fs::write(&path, bytes).map_err(|error| failed(error.to_string()))?;
    Ok(PrototypeZipResult { path: path.display().to_string(), files })
}

// Lê só as entradas citadas pelo manifesto, em memória: nada é extraído para o disco, então um caminho malicioso no zip
// não escreve em lugar nenhum. O total lido tem teto, porque um zip pequeno pode descompactar em gigabytes.
struct ArchiveReader<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    budget: u64,
}

fn check_size(size: u64) -> Result<(), String> {
    if size > MAX_ARCHIVE_BYTES {
        return Err(format!("{size} > {MAX_ARCHIVE_BYTES} bytes"));
    }
    Ok(())
}

fn read_archive(path: &Path) -> Result<Vec<u8>, String> {
    check_size(std::fs::metadata(path).map_err(|error| error.to_string())?.len())?;
    std::fs::read(path).map_err(|error| error.to_string())
}

impl<'a> ArchiveReader<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, String> {
        check_size(bytes.len() as u64)?;
        let archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
        Ok(Self { archive, budget: MAX_ARCHIVE_BYTES })
    }

    fn bytes(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let limit = MAX_ENTRY_BYTES.min(self.budget);
        let entry = self.archive.by_name(name).map_err(|error| format!("{name}: {error}"))?;
        let mut content = Vec::new();
        entry.take(limit + 1).read_to_end(&mut content).map_err(|error| format!("{name}: {error}"))?;
        let read = content.len() as u64;
        if read > limit {
            return Err(format!("{name}: > {limit} bytes"));
        }
        self.budget -= read;
        Ok(content)
    }

    fn text(&mut self, name: &str) -> Result<String, String> {
        String::from_utf8(self.bytes(name)?).map_err(|error| format!("{name}: {error}"))
    }

    fn asset(&mut self, name: &str, asset: &ArchivedAsset) -> Result<String, String> {
        if !valid_name(name) || !asset.header.starts_with(DATA_URI_PREFIX) || asset.header.contains([',', '"', '<', '>']) {
            return Err(name.to_string());
        }
        let payload = if asset.base64 { STANDARD.encode(self.bytes(&asset.path)?) } else { self.text(&asset.path)? };
        Ok(format!("{},{payload}", asset.header))
    }

    fn manifest(&mut self) -> Result<ArchiveManifest, String> {
        let manifest: ArchiveManifest = serde_json::from_str(&self.text(MANIFEST_FILE)?).map_err(|error| error.to_string())?;
        if manifest.format != ARCHIVE_FORMAT || manifest.version > ARCHIVE_VERSION || manifest.kind != KIND_PROTOTYPE {
            return Err(format!("{} v{} ({})", manifest.format, manifest.version, manifest.kind));
        }
        Ok(manifest)
    }

    fn prototype(&mut self) -> Result<ArchiveManifest, String> {
        let mut manifest = self.manifest()?;
        let proto = &mut manifest.prototype;
        let ids: BTreeSet<&str> = proto.frames.iter().map(|frame| frame.id.as_str()).collect();
        if proto.frames.is_empty() || proto.frames.len() > MAX_FRAMES || ids.len() != proto.frames.len() {
            return Err(format!("frames: {}", proto.frames.len()));
        }
        for frame in &mut proto.frames {
            if let Some(path) = manifest.files.frames.get(&frame.id) {
                frame.html = Some(self.text(path)?);
            }
        }
        for (name, path) in &manifest.files.components {
            proto.components.insert(name.clone(), self.text(path)?);
        }
        for (name, asset) in &manifest.files.assets {
            proto.assets.insert(name.clone(), self.asset(name, asset)?);
        }
        let total: usize = proto.assets.values().map(String::len).sum();
        if total > MAX_TOTAL_ASSET_BYTES {
            return Err(format!("assets: {total} > {MAX_TOTAL_ASSET_BYTES} bytes"));
        }
        Ok(manifest)
    }
}

// Título do protótipo guardado no zip, lido só do manifesto.
pub(crate) fn prototype_in_archive(locale: Locale, path: &Path) -> Result<String, String> {
    read_archive(path)
        .and_then(|bytes| ArchiveReader::open(&bytes)?.manifest())
        .map(|manifest| manifest.title)
        .map_err(|error| zip_error(locale, IMPORT_FAILED, path, error))
}

// None quando o zip não é um protótipo do Vokia: quem chamou o trata como um arquivo qualquer.
pub(crate) fn import_archived_prototype(app: &AppHandle, project_id: i64, name: &str, bytes: &[u8]) -> Option<Result<ArtifactDocument, String>> {
    ArchiveReader::open(bytes).and_then(|mut reader| reader.manifest()).ok()?;
    Some(create_from_archive(app, project_id, Path::new(name), bytes))
}

pub(crate) fn prototype_import_zip_exec(app: &AppHandle, args: PrototypeImportZipArgs) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let locale = locale_from_app(app);
    let path = if args.contain_in_project {
        resolve_contained_in_project(db, args.project_id, Path::new(&args.path), locale)?
    } else {
        absolutize_in_project(db, args.project_id, Path::new(&args.path))
    };
    let bytes = read_archive(&path).map_err(|error| zip_error(locale, IMPORT_FAILED, &path, error))?;
    create_from_archive(app, args.project_id, &path, &bytes)
}

fn create_from_archive(app: &AppHandle, project_id: i64, path: &Path, bytes: &[u8]) -> Result<ArtifactDocument, String> {
    let manifest = ArchiveReader::open(bytes)
        .and_then(|mut reader| reader.prototype())
        .map_err(|error| zip_error(locale_from_app(app), IMPORT_FAILED, path, error))?;
    let body = serde_json::to_string(&manifest.prototype).map_err(|error| error.to_string())?;
    let document = NewArtifactDocument {
        kind: manifest.kind,
        title: manifest.title,
        summary: Some(manifest.summary),
        tags: manifest.tags,
        body: Some(body),
        ..NewArtifactDocument::default()
    };
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let created = db
        .create_artifact_document_exact(project_id, document)
        .map_err(|error| error.to_string())?;
    let created = mirror_prototype_body(app, db, project_id, created)?;
    notify_artifacts_changed(app, project_id);
    Ok(created)
}
