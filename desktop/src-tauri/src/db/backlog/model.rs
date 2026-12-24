use serde::{Deserialize, Serialize};

use crate::events::Agent;

use super::cards::default_origin;
use super::constants::PROPOSED_PLAN;
use super::super::sprints::Sprint;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Children {
    pub total: u32,
    pub done: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriageQuestion {
    pub id: String,
    pub text: String,
    pub options: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptBlock {
    pub context: String,
    pub files: Vec<String>,
    pub steps: Vec<String>,
    pub done: Vec<String>,
    pub limits: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicroTask {
    pub id: String,
    pub title: String,
    pub who: String,
    pub model: String,
    pub status: String,
    pub script: ScriptBlock,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returned: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub learned: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    pub id: String,
    pub text: String,
    pub done: bool,
    #[serde(default)]
    pub blocked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    pub text: String,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRefLinkInput {
    pub kind: String,
    pub ref_id: String,
    pub label: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacklogItem {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_id: Option<String>,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub triage_step: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    // Instrução do usuário para quem planeja: entra no prompt do pedido e dos ajustes do plano.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_note: Option<String>,
    // Texto literal das mensagens do usuário sobre o card. Só cresce por append_user_request; nem o upsert do
    // quadro nem update_card o alteram, para nenhum agente resumir o pedido no caminho.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Children>,
    pub who: String,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_new: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<i64>,
    #[serde(default)]
    pub questions: Vec<TriageQuestion>,
    #[serde(default)]
    pub micro: Vec<MicroTask>,
    #[serde(default)]
    pub criteria: Vec<Criterion>,
    #[serde(default)]
    pub activity: Vec<Activity>,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default = "default_origin")]
    pub origin: String,
    pub branch: Option<String>,
    pub worktree_path: Option<String>,
    // Quem concluiu o card (usuario ou automatico) e quantas devoluções da validação automática ele já teve.
    #[serde(default)]
    pub closed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<i64>,
    #[serde(default)]
    pub auto_attempts: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprint_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_activity_at: Option<i64>,
    #[serde(default)]
    pub interaction_count: u32,
    // Etapa de plano marcada para revisão: ao concluir, o plano espera o usuário aprovar antes de seguir.
    #[serde(default)]
    pub review_gate: bool,
    // Modo de execução da task: "team" (orquestrado em time), "solo" (ponta a ponta por um agente; outros só observam/revisam) ou None (automático).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_style: Option<String>,
    // Onde o card roda: "worktree" ou "local" fixam a escolha; None segue a política de worktree do mapa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ItemError>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemError {
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedPlan {
    pub id: String,
    pub name: String,
    pub meta: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemPlanInput {
    pub state: String,
    pub proposal: Option<String>,
    pub plan: Option<LinkedPlan>,
    pub agent: Option<String>,
    #[serde(default, alias = "public_id")]
    pub public_id: Option<String>,
}

impl ItemPlanInput {
    pub fn is_proposed(&self) -> bool {
        self.state == PROPOSED_PLAN
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemPlanEntry {
    pub item_id: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<LinkedPlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub linked_at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BacklogSnapshot {
    pub items: Vec<BacklogItem>,
    pub plans: Vec<ItemPlanEntry>,
    pub sprints: Vec<Sprint>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCard {
    pub title: String,
    pub description: Option<String>,
    pub origin: String,
    #[serde(default)]
    pub links: Vec<Link>,
}

pub struct AgentActor {
    pub id: Agent,
    pub name: String,
    pub current_card: Option<String>,
    // Mensagem digitada pelo usuário que originou o turno; None em prompts de protocolo e delegações.
    pub user_request: Option<String>,
}

// Líder que assume o card criado pelo orquestrador; o autor continua sendo quem criou.
pub struct CardResponsible {
    pub leader: Agent,
    pub team_name: String,
    pub leader_name: String,
}

pub enum CardOperation {
    Create {
        title: String,
        description: Option<String>,
        priority: Option<String>,
        responsible: Option<CardResponsible>,
    },
    Move {
        id: String,
        column: String,
    },
    Update {
        id: String,
        title: Option<String>,
        description: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CardOutcome {
    #[serde(rename = "criado")]
    Created,
    #[serde(rename = "movido")]
    Moved,
    #[serde(rename = "atualizado")]
    Updated,
    #[serde(rename = "sem mudança")]
    Unchanged,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardResult {
    pub id: String,
    pub title: String,
    pub column: String,
    pub outcome: CardOutcome,
}

pub(super) struct CardDraft<'a> {
    pub(super) title: String,
    pub(super) kind: &'a str,
    pub(super) owner: &'a str,
    pub(super) description: Option<String>,
    pub(super) origin: &'a str,
    pub(super) activity: Vec<Activity>,
    pub(super) links: Vec<Link>,
}

pub(super) struct PlanCard<'a> {
    pub(super) id: String,
    pub(super) parent: &'a str,
    pub(super) who: &'a str,
    pub(super) title: &'a str,
    pub(super) description: Option<&'a str>,
}

pub(super) struct StoredPlanCard {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) column: String,
    pub(super) archived: bool,
}
