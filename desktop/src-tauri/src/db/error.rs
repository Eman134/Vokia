use std::fmt;
use std::path::{Path, PathBuf};

use rusqlite::ErrorCode;
use serde::Serialize;

use super::artifact_kinds::ARTIFACT_KINDS;
use super::backlog::{BACKLOG_LABEL_MAX_CHARS, PLAN_STATES};
use super::orchestration::FlowProblem;
use crate::i18n::{self, Locale};

#[derive(Debug)]
pub enum DbError {
    Io(PathBuf, std::io::Error),
    Corrupt(PathBuf),
    Inaccessible(PathBuf, rusqlite::Error),
    ReadOnly(PathBuf),
    Sqlite(rusqlite::Error),
    Poisoned,
    UnsupportedSchema { found: i64, supported: i64 },
    Unavailable(String),
    NoSelectedProject,
    ProjectNotFound(i64),
    ProjectBusy,
    ProjectHasNoFolder,
    ProjectPathTaken(String),
    InvalidProject(&'static str),
    InvalidAgent(String),
    InvalidSetting(String, String),
    ChannelNameTaken(String),
    ChannelNotFound,
    InvalidBacklogColumn(String),
    ColumnNotMovable(String),
    InvalidBacklogPriority(String),
    InvalidBacklogReorder(String),
    InvalidBacklogState(String),
    InvalidBacklogType(String),
    InvalidMicroTaskStatus(String),
    InvalidPlanState(String),
    InvalidPlanAgent(String),
    InvalidBacklogPlan(&'static str),
    BacklogItemNotFound(String),
    BacklogLabelLength,
    DuplicateBacklogLabel(String),
    BacklogLabelNotFound(String),
    InvalidGitRefKind(String),
    EmptyGitRef,
    DuplicateGitRef(String),
    GitRefNotFound(String),
    ResponsibleNotAllowed(String),
    ResponsibleOutsideTeam(String),
    AgentHasPosition(String),
    BacklogItemArchived,
    BacklogItemNotArchived,
    BacklogDeleteInProgress,
    BacklogItemData { item_id: String, reason: String },
    MessageActivityData(String),
    MessageProposalData(String),
    EmptyCardTitle,
    DuplicateCardTitle(String),
    CurrentCardTitle(String),
    InvalidBacklogOrigin(String),
    AgentOriginNotAllowed,
    AgentForbiddenColumn(String),
    CardClosed(String),
    CardNotOwned(String),
    PlanNotApproved(String),
    CardInReady(String),
    InvalidOrchestrationField {
        field: &'static str,
        value: String,
    },
    OrchestrationOutOfRange {
        field: &'static str,
        min: i64,
        max: i64,
    },
    OrchestrationInstructionsTooLong {
        max: usize,
    },
    OrchestrationNameEmpty,
    ReservedLayerName(String),
    LayerNameTaken(String),
    LayerNotFound(String),
    LayerHasAgents(String),
    LayerOrderInvalid,
    TeamNameTaken(String),
    TeamNotFound(String),
    OrchestratorNotPlaceable,
    FlowNodeOutsideTeam(String),
    ReturnMotiveRequired,
    InvalidClosedBy(String),
    FlowInvalid(Vec<FlowProblem>),
    OrchestratorNotLeader,
    RunNotInterrupted(i64),
    ArtifactNotFound(String),
    ArtifactGroupNotFound(String),
    CriterionNotFound(String),
    UnknownArtifactKind(String),
    ArtifactReadOnly(String),
    ArtifactConflict(String),
    ArtifactCheckNotFound(usize),
    ArtifactFieldTooLong { field: &'static str, max: usize },
    EmptyArtifactTitle,
    EmptyArtifactGroupName,
    EmptyArtifactPatch,
    EmptyArtifactGroupPatch,
    MissingArtifactFilePath,
    MissingArtifactSourceUrl,
    InvalidArtifactSourceUrl(String),
    ArtifactIsNotLink(String),
    PlanNotFound,
    PlanStageStarted(String),
    PlanFileTooLarge { max: usize },
    PlanFileNotText,
    InvalidUsageQuery(super::usage_analytics::UsageQueryError),
    CrossProjectAccess(super::history::CrossProjectRef),
    MessageNotFound(i64),
    SprintNotFound(String),
    EmptySprintName,
    SprintFieldTooLong { field: &'static str, max: usize },
    InvalidSprintStatus(String),
    InvalidSprintPeriod,
    ActiveSprintExists(String),
    SprintClosed(String),
    TaskExecutionNotFound(String),
    NotPlanStage(String),
    DecisionData(String),
    Bundle(super::portability::BundleError),
}

impl DbError {
    // Recusa que o agente pode corrigir; item corrompido (BacklogItemData) é erro de sistema.
    pub fn is_card_refusal(&self) -> bool {
        matches!(
            self,
            DbError::EmptyCardTitle
                | DbError::DuplicateCardTitle(_)
                | DbError::CurrentCardTitle(_)
                | DbError::InvalidBacklogColumn(_)
                | DbError::InvalidBacklogPriority(_)
                | DbError::InvalidBacklogReorder(_)
                | DbError::AgentForbiddenColumn(_)
                | DbError::ReturnMotiveRequired
                | DbError::InvalidClosedBy(_)
                | DbError::CardClosed(_)
                | DbError::CardNotOwned(_)
                | DbError::PlanNotApproved(_)
                | DbError::CardInReady(_)
                | DbError::BacklogItemNotFound(_)
                | DbError::BacklogLabelLength
                | DbError::DuplicateBacklogLabel(_)
                | DbError::BacklogLabelNotFound(_)
                | DbError::InvalidGitRefKind(_)
                | DbError::EmptyGitRef
                | DbError::DuplicateGitRef(_)
                | DbError::GitRefNotFound(_)
                | DbError::ResponsibleNotAllowed(_)
                | DbError::ResponsibleOutsideTeam(_)
                | DbError::BacklogItemArchived
                | DbError::BacklogItemNotArchived
                | DbError::BacklogDeleteInProgress
                | DbError::InvalidPlanState(_)
                | DbError::InvalidPlanAgent(_)
                | DbError::InvalidBacklogPlan(_)
                | DbError::ArtifactNotFound(_)
                | DbError::ArtifactGroupNotFound(_)
                | DbError::CriterionNotFound(_)
                | DbError::UnknownArtifactKind(_)
                | DbError::ArtifactReadOnly(_)
                | DbError::ArtifactConflict(_)
                | DbError::ArtifactCheckNotFound(_)
                | DbError::ArtifactFieldTooLong { .. }
                | DbError::EmptyArtifactTitle
                | DbError::EmptyArtifactGroupName
                | DbError::MissingArtifactFilePath
                | DbError::MissingArtifactSourceUrl
                | DbError::InvalidArtifactSourceUrl(_)
                | DbError::ArtifactIsNotLink(_)
                | DbError::EmptyArtifactPatch
                | DbError::EmptyArtifactGroupPatch
                | DbError::PlanNotFound
                | DbError::PlanStageStarted(_)
                | DbError::PlanFileTooLarge { .. }
                | DbError::PlanFileNotText
                | DbError::SprintNotFound(_)
                | DbError::EmptySprintName
                | DbError::SprintFieldTooLong { .. }
                | DbError::InvalidSprintStatus(_)
                | DbError::InvalidSprintPeriod
                | DbError::ActiveSprintExists(_)
                | DbError::SprintClosed(_)
                | DbError::TaskExecutionNotFound(_)
                | DbError::NotPlanStage(_)
        )
    }
}

impl DbError {
    pub fn display(&self, locale: Locale) -> String {
        match self {
            DbError::Io(path, error) => i18n::format(
                locale,
                "dbError.io",
                &[("path", &path.display().to_string()), ("error", &error.to_string())],
            ),
            DbError::Corrupt(path) => i18n::format(
                locale,
                "dbError.corrupt",
                &[("path", &path.display().to_string())],
            ),
            DbError::Inaccessible(path, error) => i18n::format(
                locale,
                "dbError.inaccessible",
                &[("path", &path.display().to_string()), ("error", &error.to_string())],
            ),
            DbError::ReadOnly(path) => i18n::format(
                locale,
                "dbError.readOnly",
                &[("path", &path.display().to_string())],
            ),
            DbError::Sqlite(error) => {
                i18n::format(locale, "dbError.sqlite", &[("error", &error.to_string())])
            }
            DbError::Poisoned => i18n::text(locale, "dbError.poisoned").to_string(),
            DbError::UnsupportedSchema { found, supported } => i18n::format(
                locale,
                "dbError.unsupportedSchema",
                &[("found", &found.to_string()), ("supported", &supported.to_string())],
            ),
            DbError::Unavailable(reason) => reason.clone(),
            DbError::NoSelectedProject => i18n::text(locale, "dbError.noSelectedProject").to_string(),
            DbError::ProjectNotFound(id) => {
                i18n::format(locale, "dbError.projectNotFound", &[("id", &id.to_string())])
            }
            DbError::ProjectBusy => i18n::text(locale, "dbError.projectBusy").to_string(),
            DbError::ProjectHasNoFolder => i18n::text(locale, "dbError.projectHasNoFolder").to_string(),
            DbError::ProjectPathTaken(path) => {
                i18n::format(locale, "dbError.projectPathTaken", &[("path", path)])
            }
            DbError::InvalidProject(reason) => (*reason).to_string(),
            DbError::Bundle(error) => error.display(locale),
            DbError::InvalidAgent(value) => {
                i18n::format(locale, "dbError.invalidAgent", &[("value", value)])
            }
            DbError::InvalidSetting(key, value) => i18n::format(
                locale,
                "dbError.invalidSetting",
                &[("key", key), ("value", &format!("{value:?}"))],
            ),
            DbError::ChannelNameTaken(name) => {
                i18n::format(locale, "dbError.channelNameTaken", &[("name", name)])
            }
            DbError::ChannelNotFound => i18n::text(locale, "dbError.channelNotFound").to_string(),
            DbError::InvalidBacklogColumn(value) => i18n::format(
                locale,
                "dbError.invalidBacklogColumn",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::ColumnNotMovable(value) => i18n::format(
                locale,
                "dbError.columnNotMovable",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::InvalidBacklogPriority(value) => i18n::format(
                locale,
                "dbError.invalidBacklogPriority",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::InvalidBacklogReorder(reason) => reason.clone(),
            DbError::InvalidBacklogState(value) => i18n::format(
                locale,
                "dbError.invalidBacklogState",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::InvalidBacklogType(value) => i18n::format(
                locale,
                "dbError.invalidBacklogType",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::InvalidMicroTaskStatus(value) => i18n::format(
                locale,
                "dbError.invalidMicroTaskStatus",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::InvalidPlanState(value) => i18n::format(
                locale,
                "dbError.invalidPlanState",
                &[
                    ("value", &format!("{value:?}")),
                    ("accepted", &PLAN_STATES.join(", ")),
                ],
            ),
            DbError::InvalidPlanAgent(value) => i18n::format(
                locale,
                "dbError.invalidPlanAgent",
                &[("value", &format!("{value:?}"))],
            ),
            DbError::InvalidBacklogPlan(reason) => (*reason).to_string(),
            DbError::BacklogItemNotFound(id) => {
                i18n::format(locale, "dbError.backlogItemNotFound", &[("id", id)])
            }
            DbError::BacklogLabelLength => i18n::format(
                locale,
                "dbError.backlogLabelLength",
                &[("max", &BACKLOG_LABEL_MAX_CHARS.to_string())],
            ),
            DbError::DuplicateBacklogLabel(label) => {
                i18n::format(locale, "dbError.duplicateBacklogLabel", &[("label", label)])
            }
            DbError::BacklogLabelNotFound(label) => {
                i18n::format(locale, "dbError.backlogLabelNotFound", &[("label", label)])
            }
            DbError::InvalidGitRefKind(kind) => {
                i18n::format(locale, "dbError.invalidGitRefKind", &[("kind", kind)])
            }
            DbError::EmptyGitRef => i18n::text(locale, "dbError.emptyGitRef").to_string(),
            DbError::DuplicateGitRef(id) => {
                i18n::format(locale, "dbError.duplicateGitRef", &[("id", id)])
            }
            DbError::GitRefNotFound(id) => {
                i18n::format(locale, "dbError.gitRefNotFound", &[("id", id)])
            }
            DbError::ResponsibleNotAllowed(item_id) => {
                i18n::format(locale, "dbError.responsibleNotAllowed", &[("id", item_id)])
            }
            DbError::ResponsibleOutsideTeam(agent) => {
                i18n::format(locale, "dbError.responsibleOutsideTeam", &[("agent", agent)])
            }
            DbError::AgentHasPosition(message) => message.clone(),
            DbError::BacklogItemArchived => i18n::text(locale, "dbError.backlogItemArchived").to_string(),
            DbError::BacklogItemNotArchived => i18n::text(locale, "dbError.backlogItemNotArchived").to_string(),
            DbError::BacklogDeleteInProgress => i18n::text(locale, "dbError.backlogDeleteInProgress").to_string(),
            DbError::BacklogItemData { item_id, reason } => i18n::format(
                locale,
                "dbError.backlogItemData",
                &[("id", item_id), ("reason", reason)],
            ),
            DbError::MessageActivityData(reason) => {
                i18n::format(locale, "dbError.messageActivityData", &[("reason", reason)])
            }
            DbError::MessageProposalData(reason) => {
                i18n::format(locale, "dbError.messageProposalData", &[("reason", reason)])
            }
            DbError::EmptyCardTitle => i18n::text(locale, "dbError.emptyCardTitle").to_string(),
            DbError::DuplicateCardTitle(id) => {
                i18n::format(locale, "dbError.duplicateCardTitle", &[("id", id)])
            }
            DbError::CurrentCardTitle(id) => {
                i18n::format(locale, "dbError.currentCardTitle", &[("id", id)])
            }
            DbError::InvalidBacklogOrigin(value) => {
                i18n::format(locale, "dbError.invalidBacklogOrigin", &[("value", value)])
            }
            DbError::AgentOriginNotAllowed => i18n::text(locale, "dbError.agentOriginNotAllowed").to_string(),
            DbError::AgentForbiddenColumn(column) => {
                i18n::format(locale, "dbError.agentForbiddenColumn", &[("column", column)])
            }
            DbError::CardClosed(id) => i18n::format(locale, "dbError.cardClosed", &[("id", id)]),
            DbError::CardNotOwned(id) => i18n::format(locale, "dbError.cardNotOwned", &[("id", id)]),
            DbError::PlanNotApproved(id) => i18n::format(locale, "dbError.planNotApproved", &[("id", id)]),
            DbError::CardInReady(id) => i18n::format(locale, "dbError.cardInReady", &[("id", id)]),
            DbError::InvalidOrchestrationField { field, value } => i18n::format(
                locale,
                "dbError.invalidOrchestrationField",
                &[("field", field), ("value", &format!("{value:?}"))],
            ),
            DbError::OrchestrationOutOfRange { field, min, max } => i18n::format(
                locale,
                "dbError.orchestrationOutOfRange",
                &[("field", field), ("min", &min.to_string()), ("max", &max.to_string())],
            ),
            DbError::OrchestrationInstructionsTooLong { max } => i18n::format(
                locale,
                "dbError.orchestrationInstructionsTooLong",
                &[("max", &max.to_string())],
            ),
            DbError::OrchestrationNameEmpty => i18n::text(locale, "dbError.orchestrationNameEmpty").to_string(),
            DbError::ReservedLayerName(name) => i18n::format(
                locale,
                "dbError.reservedLayerName",
                &[("name", &format!("{name:?}"))],
            ),
            DbError::LayerNameTaken(id) => {
                i18n::format(locale, "dbError.layerNameTaken", &[("id", id)])
            }
            DbError::LayerNotFound(id) => i18n::format(locale, "dbError.layerNotFound", &[("id", id)]),
            DbError::LayerHasAgents(id) => i18n::format(locale, "dbError.layerHasAgents", &[("id", id)]),
            DbError::LayerOrderInvalid => i18n::text(locale, "dbError.layerOrderInvalid").to_string(),
            DbError::TeamNameTaken(id) => i18n::format(locale, "dbError.teamNameTaken", &[("id", id)]),
            DbError::TeamNotFound(id) => i18n::format(locale, "dbError.teamNotFound", &[("id", id)]),
            DbError::FlowInvalid(problems) => problems
                .iter()
                .map(|problem| problem.message.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            DbError::ReturnMotiveRequired => i18n::text(locale, "dbError.returnMotiveRequired").to_string(),
            DbError::InvalidClosedBy(closer) => {
                i18n::format(locale, "dbError.invalidClosedBy", &[("closer", closer)])
            }
            DbError::FlowNodeOutsideTeam(agent) => {
                i18n::format(locale, "dbError.flowNodeOutsideTeam", &[("agent", agent)])
            }
            DbError::OrchestratorNotPlaceable => i18n::text(locale, "dbError.orchestratorNotPlaceable").to_string(),
            DbError::OrchestratorNotLeader => i18n::text(locale, "dbError.orchestratorNotLeader").to_string(),
            DbError::RunNotInterrupted(id) => {
                i18n::format(locale, "dbError.runNotInterrupted", &[("id", &id.to_string())])
            }
            DbError::ArtifactNotFound(id) => {
                i18n::format(locale, "dbError.artifactNotFound", &[("id", id)])
            }
            DbError::ArtifactGroupNotFound(id) => {
                i18n::format(locale, "dbError.artifactGroupNotFound", &[("id", id)])
            }
            DbError::CriterionNotFound(id) => {
                i18n::format(locale, "dbError.criterionNotFound", &[("id", id)])
            }
            DbError::UnknownArtifactKind(kind) => {
                let kinds: Vec<&str> = ARTIFACT_KINDS.iter().map(|known| known.kind).collect();
                i18n::format(
                    locale,
                    "dbError.unknownArtifactKind",
                    &[("kind", kind), ("kinds", &kinds.join(", "))],
                )
            }
            DbError::ArtifactReadOnly(id) => {
                i18n::format(locale, "dbError.artifactReadOnly", &[("id", id)])
            }
            DbError::ArtifactConflict(id) => {
                i18n::format(locale, "dbError.artifactConflict", &[("id", id)])
            }
            DbError::ArtifactCheckNotFound(index) => {
                i18n::format(locale, "dbError.artifactCheckNotFound", &[("index", &index.to_string())])
            }
            DbError::ArtifactFieldTooLong { field, max } => i18n::format(
                locale,
                "dbError.artifactFieldTooLong",
                &[("field", field), ("max", &max.to_string())],
            ),
            DbError::EmptyArtifactTitle => i18n::text(locale, "dbError.emptyArtifactTitle").to_string(),
            DbError::EmptyArtifactGroupName => i18n::text(locale, "dbError.emptyArtifactGroupName").to_string(),
            DbError::MissingArtifactFilePath => i18n::text(locale, "dbError.missingArtifactFilePath").to_string(),
            DbError::MissingArtifactSourceUrl => i18n::text(locale, "dbError.missingArtifactSourceUrl").to_string(),
            DbError::ArtifactIsNotLink(id) => i18n::format(locale, "dbError.artifactIsNotLink", &[("id", id)]),
            DbError::InvalidArtifactSourceUrl(url) => {
                i18n::format(locale, "dbError.invalidArtifactSourceUrl", &[("url", url)])
            }
            DbError::EmptyArtifactPatch => i18n::text(locale, "dbError.emptyArtifactPatch").to_string(),
            DbError::EmptyArtifactGroupPatch => i18n::text(locale, "dbError.emptyArtifactGroupPatch").to_string(),
            DbError::PlanNotFound => i18n::text(locale, "dbError.planNotFound").to_string(),
            DbError::PlanStageStarted(id) => {
                i18n::format(locale, "dbError.planStageStarted", &[("id", id)])
            }
            DbError::PlanFileTooLarge { max } => {
                i18n::format(locale, "dbError.planFileTooLarge", &[("max", &max.to_string())])
            }
            DbError::PlanFileNotText => i18n::text(locale, "dbError.planFileNotText").to_string(),
            DbError::InvalidUsageQuery(reason) => reason.localized(locale),
            DbError::CrossProjectAccess(target) => {
                let (key, id) = match target {
                    super::history::CrossProjectRef::Message(id) => ("dbError.crossProject.message", id),
                    super::history::CrossProjectRef::Cursor(id) => ("dbError.crossProject.cursor", id),
                };
                i18n::format(locale, key, &[("id", &id.to_string())])
            }
            DbError::TaskExecutionNotFound(id) => {
                i18n::format(locale, "dbError.taskExecutionNotFound", &[("id", id)])
            }
            DbError::NotPlanStage(id) => {
                i18n::format(locale, "dbError.notPlanStage", &[("id", id)])
            }
            DbError::DecisionData(reason) => {
                i18n::format(locale, "dbError.decisionData", &[("reason", reason)])
            }
            DbError::MessageNotFound(id) => {
                i18n::format(locale, "dbError.messageNotFound", &[("id", &id.to_string())])
            }
            DbError::SprintNotFound(id) => {
                i18n::format(locale, "dbError.sprintNotFound", &[("id", id)])
            }
            DbError::EmptySprintName => i18n::text(locale, "dbError.emptySprintName").to_string(),
            DbError::SprintFieldTooLong { field, max } => i18n::format(
                locale,
                "dbError.sprintFieldTooLong",
                &[("field", field), ("max", &max.to_string())],
            ),
            DbError::InvalidSprintStatus(status) => i18n::format(
                locale,
                "dbError.invalidSprintStatus",
                &[("status", &format!("{status:?}"))],
            ),
            DbError::InvalidSprintPeriod => i18n::text(locale, "dbError.invalidSprintPeriod").to_string(),
            DbError::ActiveSprintExists(id) => {
                i18n::format(locale, "dbError.activeSprintExists", &[("id", id)])
            }
            DbError::SprintClosed(id) => i18n::format(locale, "dbError.sprintClosed", &[("id", id)]),
        }
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display(Locale::PtBr))
    }
}

impl From<super::portability::BundleError> for DbError {
    fn from(error: super::portability::BundleError) -> Self {
        DbError::Bundle(error)
    }
}

impl From<rusqlite::Error> for DbError {
    fn from(error: rusqlite::Error) -> Self {
        DbError::Sqlite(error)
    }
}

pub(super) fn classify(path: &Path, error: rusqlite::Error) -> DbError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
            DbError::Corrupt(path.to_path_buf())
        }
        Some(ErrorCode::CannotOpen | ErrorCode::PermissionDenied | ErrorCode::ReadOnly) => {
            DbError::Inaccessible(path.to_path_buf(), error)
        }
        _ => DbError::Sqlite(error),
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbProblem {
    pub reason: String,
}
