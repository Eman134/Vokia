use rusqlite::params;
use url::Url;

use super::artifact_kinds::KIND_LINK;
use super::artifact_documents::{
    check_length, reject_plan, ArtifactDetail, ArtifactDocument, ArtifactDocumentPatch, ArtifactTab, BODY_MAX_CHARS,
};
use super::connection::Db;
use super::error::DbError;
use super::prototype_body::KIND_PROTOTYPE;

pub const SOURCE_URL_MAX_CHARS: usize = 4000;
pub const MAIN_TAB_ID: &str = "main";
pub const AGENT_TAB_ID: &str = "agent-complement";

pub struct AgentComplement {
    pub main_tab_title: String,
    pub tab_title: String,
    pub text: String,
    pub agent: String,
}

pub(super) fn normalize_source_url(raw: Option<&str>) -> Result<Option<String>, DbError> {
    let Some(trimmed) = raw.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    check_length("URL", trimmed, SOURCE_URL_MAX_CHARS)?;
    let url = Url::parse(trimmed)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
        .ok_or_else(|| DbError::InvalidArtifactSourceUrl(trimmed.to_string()))?;
    Ok(Some(url.to_string()))
}

pub fn required_source_url(raw: &str) -> Result<String, DbError> {
    normalize_source_url(Some(raw))?.ok_or(DbError::MissingArtifactSourceUrl)
}

pub struct LinkExtraction {
    pub title: Option<String>,
    pub body: String,
    // Motivo de o conteúdo faltar ou estar cortado.
    pub error: Option<String>,
}

impl Db {
    pub fn link_artifact(&self, project_id: i64, id: &str) -> Result<ArtifactDocument, DbError> {
        match self.get_artifact(project_id, id)? {
            ArtifactDetail::Document(document) if document.kind == KIND_LINK => Ok(document),
            _ => Err(DbError::ArtifactIsNotLink(id.to_string())),
        }
    }

    pub fn find_link_artifact(&self, project_id: i64, source_url: &str) -> Result<Option<ArtifactDocument>, DbError> {
        self.list_artifact_summaries(project_id)?
            .into_iter()
            .find(|summary| {
                summary.kind == KIND_LINK
                    && summary.archived_at.is_none()
                    && summary.source_url.as_deref() == Some(source_url)
            })
            .map(|summary| self.link_artifact(project_id, &summary.id))
            .transpose()
    }

    // Uma nova leitura que falhou não apaga o conteúdo que já existia; só registra o motivo.
    pub fn save_link_extraction(
        &self,
        project_id: i64,
        id: &str,
        extraction: LinkExtraction,
        author: Option<&str>,
    ) -> Result<ArtifactDocument, DbError> {
        let current = self.link_artifact(project_id, id)?;
        if !extraction.body.is_empty() && extraction.body != current.body {
            if !current.body.is_empty() {
                self.save_artifact_version(project_id, id, None, author)?;
            }
            let mut tabs = current.tabs;
            if let Some(main) = tabs.first_mut() {
                main.body.clone_from(&extraction.body);
            }
            let untitled = current.source_url.as_deref() == Some(current.title.as_str());
            self.update_artifact_document(
                project_id,
                id,
                ArtifactDocumentPatch {
                    title: extraction.title.filter(|_| untitled),
                    body: Some(extraction.body),
                    tabs: Some(tabs),
                    expected_updated_at: Some(current.updated_at),
                    ..ArtifactDocumentPatch::default()
                },
            )?;
        }
        self.conn()?.execute(
            "UPDATE artifact_documents SET extraction_error = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, id, extraction.error],
        )?;
        self.link_artifact(project_id, id)
    }

    pub fn triageable_artifact(&self, project_id: i64, id: &str) -> Result<ArtifactDocument, DbError> {
        reject_plan(id)?;
        match self.get_artifact(project_id, id)? {
            ArtifactDetail::Document(document) if document.kind != KIND_PROTOTYPE => Ok(document),
            _ => Err(DbError::ArtifactReadOnly(id.to_string())),
        }
    }

    // O conteúdo original fica intacto na primeira aba; uma nova triagem troca só a aba do agente e guarda a anterior como versão.
    pub fn save_agent_complement(
        &self,
        project_id: i64,
        id: &str,
        complement: AgentComplement,
    ) -> Result<ArtifactDocument, DbError> {
        let current = self.triageable_artifact(project_id, id)?;
        let mut tabs = current.tabs;
        if tabs.is_empty() {
            tabs.push(ArtifactTab {
                id: MAIN_TAB_ID.to_string(),
                title: complement.main_tab_title,
                body: current.body,
            });
        }
        let body: String = complement.text.chars().take(BODY_MAX_CHARS).collect();
        match tabs.iter_mut().find(|tab| tab.id == AGENT_TAB_ID) {
            Some(tab) => {
                self.save_artifact_version(project_id, id, Some(&tab.title), Some(&complement.agent))?;
                tab.body = body;
            }
            None => tabs.push(ArtifactTab {
                id: AGENT_TAB_ID.to_string(),
                title: complement.tab_title,
                body,
            }),
        }
        self.update_artifact_document(
            project_id,
            id,
            ArtifactDocumentPatch {
                tabs: Some(tabs),
                expected_updated_at: Some(current.updated_at),
                ..ArtifactDocumentPatch::default()
            },
        )
    }
}
