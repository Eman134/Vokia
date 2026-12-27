use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::claude::{ConsoleKind, LimitName, TurnActivity, TurnUsage};
use crate::orchestrator::fallback::TemporaryOverride;
use crate::orchestrator::RequestOutcome;
use crate::permissions::{ExecutionMode, ExecutionOrigin};

pub use crate::agents::Agent;

pub const EVENT_NAME: &str = "vokia://event";
pub(crate) const USER_SPEAKER: &str = "user";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Speaker {
    User,
    Agent(Agent),
    /// Id bruto de um remetente que não existe mais nesta instância (ex.: agente de outra instância excluída).
    Foreign(String),
}

impl Speaker {
    pub fn as_str(&self) -> &str {
        match self {
            Speaker::User => USER_SPEAKER,
            Speaker::Agent(agent) => agent.as_str(),
            Speaker::Foreign(raw) => raw.as_str(),
        }
    }

    // "User" e " user " também são o usuário: o id passa pela mesma normalização dos agentes.
    pub fn parse(value: &str) -> Option<Speaker> {
        let agent = Agent::from_stored(value)?;
        Some(if agent.as_str() == USER_SPEAKER { Speaker::User } else { Speaker::Agent(agent) })
    }
}

impl Serialize for Speaker {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

// Remetente que não existe mais nesta instância volta como Foreign, como na leitura do histórico.
impl<'de> Deserialize<'de> for Speaker {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Speaker::parse(&raw).unwrap_or(Speaker::Foreign(raw)))
    }
}

impl From<Agent> for Speaker {
    fn from(agent: Agent) -> Self {
        Speaker::Agent(agent)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChildNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub state: AgentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_pid: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentState {
    Sending,
    Thinking,
    Waiting,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CompactionScope {
    Session,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DecisionKind {
    Aprovacao,
    Escolha,
    Pergunta,
    Revisao,
    // Só o app abre (validação final do card): fora de ALL, para o agente não poder pedi-la.
    Validacao,
    // Só o app abre (consentimento para serviço externo): fora de ALL pelo mesmo motivo.
    Consentimento,
    // O usuário precisa fazer algo fora do app (login, enviar arquivo) e avisar quando terminou.
    #[serde(rename = "acao_manual")]
    AcaoManual,
    // Plano pronto para aprovação: as opções são fixas do app e aprovar encerra o modo planejamento.
    Plano,
    // Agente identificou que o pedido pode seguir pelo Fast Path ou ser promovido a um card formal.
    #[serde(rename = "fast_path")]
    FastPath,
}

// Uma pergunta de uma rodada: o usuário responde todas antes de o agente receber as respostas juntas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionQuestion {
    pub title: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub multi: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended: Option<String>,
}

impl DecisionKind {
    pub const ALL: [DecisionKind; 7] = [
        DecisionKind::Aprovacao,
        DecisionKind::Escolha,
        DecisionKind::Pergunta,
        DecisionKind::Revisao,
        DecisionKind::AcaoManual,
        DecisionKind::Plano,
        DecisionKind::FastPath,
    ];

    const STORED: [DecisionKind; 9] = [
        DecisionKind::Aprovacao,
        DecisionKind::Escolha,
        DecisionKind::Pergunta,
        DecisionKind::Revisao,
        DecisionKind::AcaoManual,
        DecisionKind::Plano,
        DecisionKind::FastPath,
        DecisionKind::Validacao,
        DecisionKind::Consentimento,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DecisionKind::Aprovacao => "aprovacao",
            DecisionKind::Escolha => "escolha",
            DecisionKind::Pergunta => "pergunta",
            DecisionKind::Revisao => "revisao",
            DecisionKind::Validacao => "validacao",
            DecisionKind::Consentimento => "consentimento",
            DecisionKind::AcaoManual => "acao_manual",
            DecisionKind::Plano => "plano",
            DecisionKind::FastPath => "fast_path",
        }
    }

    pub fn parse(value: &str) -> Option<DecisionKind> {
        DecisionKind::ALL
            .into_iter()
            .find(|kind| kind.as_str().eq_ignore_ascii_case(value))
    }

    // Decisão gravada pode ser de qualquer tipo, inclusive os que só o app abre.
    pub fn from_stored(value: &str) -> Option<DecisionKind> {
        DecisionKind::STORED.into_iter().find(|kind| kind.as_str() == value)
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub percent: u8,
    pub resets_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestProposal {
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionOutcome {
    Allowed,
    Denied,
    Expired,
}

impl PermissionOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            PermissionOutcome::Allowed => "allowed",
            PermissionOutcome::Denied => "denied",
            PermissionOutcome::Expired => "expired",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoalState {
    Atingido,
    Incompleto,
    SemAvanco,
    Repetindo,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum VokiaEvent {
    #[serde(rename_all = "camelCase")]
    Message {
        from: Speaker,
        to: Speaker,
        text: String,
        time: u64,
        project_id: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        activity: Option<TurnActivity>,
        #[serde(skip_serializing_if = "Option::is_none")]
        request_proposal: Option<RequestProposal>,
        #[serde(skip_serializing_if = "Option::is_none")]
        usage: Option<TurnUsage>,
        #[serde(default, skip_serializing_if = "is_false")]
        is_error: bool,
        /// true quando algum lado da mensagem vem de uma instância excluída (o id bruto fica em `from`/`to`).
        #[serde(default, skip_serializing_if = "is_false")]
        foreign_instance: bool,
    },
    #[serde(rename_all = "camelCase")]
    AgentState {
        agent: Agent,
        state: AgentState,
        project_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    AgentChildren {
        agent: Agent,
        project_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
        children: Vec<AgentChildNode>,
    },
    // Card vivo da execução: substitui o anterior da mesma execução na thread.
    #[serde(rename_all = "camelCase")]
    TaskCardUpdated {
        project_id: i64,
        item_id: String,
        card: Box<crate::orchestrator::task_card::TaskCardSnapshot>,
    },
    // Etapa atual de uma task com card: sai a cada movimento, julgamento do líder, conclusão e reenvio ou escalada.
    TaskStage {
        stage: crate::db::TaskStage,
    },
    Error {
        message: String,
    },
    #[serde(rename_all = "camelCase")]
    UsageLimit {
        agent: Agent,
        project_id: i64,
        window: LimitName,
        resets_at: u64,
        run_id: Option<i64>,
    },
    #[serde(rename_all = "camelCase")]
    UsageLimitFailed {
        agent: Agent,
        project_id: i64,
        #[serde(skip_serializing_if = "Option::is_none")]
        window: Option<LimitName>,
        #[serde(skip_serializing_if = "Option::is_none")]
        resets_at: Option<u64>,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    AgentPausesChanged {
        pauses: Vec<crate::db::AgentPause>,
    },
    #[serde(rename_all = "camelCase")]
    Permission {
        id: String,
        agent: Agent,
        tool: String,
        detail: String,
        project_id: Option<i64>,
        expires_at: u64,
        approved_before: u32,
        suggest_always: bool,
        root_command: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    PermissionClosed {
        id: String,
        project_id: Option<i64>,
        outcome: PermissionOutcome,
    },
    #[serde(rename_all = "camelCase")]
    PermissionByRule {
        agent: Agent,
        detail: String,
        project_id: Option<i64>,
        // true quando a aprovação veio do modo bypass do projeto, e não de uma regra salva.
        #[serde(default, skip_serializing_if = "is_false")]
        bypass: bool,
        // Modo de execução que aprovou o pedido; ausente quando foi uma regra salva.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<ExecutionMode>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
    },
    // O contexto de um agente foi compactado (sessão rotacionada com pacote de passagem); tamanhos em tokens, o "depois" estimado.
    #[serde(rename_all = "camelCase")]
    ContextCompacted {
        project_id: i64,
        agent: Agent,
        item_id: Option<String>,
        scope: CompactionScope,
        before_tokens: u64,
        after_tokens: u64,
    },
    // Modelo e motivo escolhidos para a etapa de um card: a interface mostra e deixa o usuário trocar o nível.
    #[serde(rename_all = "camelCase")]
    StepRouted {
        project_id: i64,
        agent: Agent,
        item_id: Option<String>,
        class: crate::orchestrator::routing::StepClass,
        tier: Option<crate::providers::ModelTier>,
        model: String,
        effort: Option<String>,
        reasons: Vec<crate::orchestrator::routing::RouteReason>,
        user_chosen: bool,
    },
    // Nível do modo econômico mudou (do app inteiro); `auto` indica que o app ligou ou desligou sozinho.
    #[serde(rename_all = "camelCase")]
    EconomyLevelChanged {
        level: crate::orchestrator::economy::EconomyLevel,
        auto: bool,
    },
    // Modo de execução do projeto mudou: a interface atualiza a Actionbar e o aviso ao vivo.
    #[serde(rename_all = "camelCase")]
    ExecutionModeChanged {
        #[serde(flatten)]
        origin: ExecutionOrigin,
        mode: ExecutionMode,
    },
    #[serde(rename_all = "camelCase")]
    Decision {
        id: u64,
        agent: Agent,
        kind: DecisionKind,
        title: String,
        detail: String,
        options: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        questions: Vec<DecisionQuestion>,
        project_id: Option<i64>,
        item_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room_id: Option<String>,
        // A tela usa para mostrar a resposta como mensagem da thread antes de o backend gravá-la.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        continues_thread: bool,
    },
    #[serde(rename_all = "camelCase")]
    DecisionResolved {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    PlanUsage {
        five_hour: UsageWindow,
        seven_day: UsageWindow,
    },
    #[serde(rename_all = "camelCase")]
    ProviderUsageUpdated {
        usage: crate::usage::ProviderPlanUsage,
    },
    #[serde(rename_all = "camelCase")]
    RequestSettled {
        run_id: u64,
        project_id: i64,
        outcome: RequestOutcome,
    },
    #[serde(rename_all = "camelCase")]
    ConsoleLine {
        agent: Agent,
        project_id: i64,
        seq: u64,
        kind: ConsoleKind,
        text: String,
        time: u64,
    },
    // Visual e não gravado: a atividade final segue na mensagem.
    #[serde(rename_all = "camelCase")]
    AgentActivity {
        agent: Agent,
        project_id: i64,
        activity: TurnActivity,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    TurnPlanUpdated {
        project_id: i64,
        agent: Agent,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        card_id: Option<String>,
        turn_id: String,
        plan: crate::orchestrator::turn_plan::TurnPlan,
    },
    #[serde(rename_all = "camelCase")]
    TurnContinuation {
        project_id: i64,
        agent: Agent,
        trigger: crate::orchestrator::continuation::ContinuationTrigger,
        attempt: u32,
        max_attempts: u32,
        marker: String,
        time: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    GoalState {
        project_id: i64,
        state: Option<GoalState>,
        objective: String,
        reason: String,
        checks: u32,
    },
    #[serde(rename_all = "camelCase")]
    TaskResult {
        project_id: i64,
        objective: String,
        concluded: bool,
        turns: i64,
        agents: Vec<Agent>,
        time: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    BacklogChanged {
        project_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    ArtifactsChanged {
        project_id: i64,
    },
    #[serde(rename_all = "camelCase")]
    PrototypeChanged {
        project_id: i64,
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        author: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    PrototypeInspectRequested {
        project_id: i64,
        request_id: String,
        id: String,
        frame_id: String,
        html: String,
        theme_css: String,
        assets: serde_json::Value,
        width: i32,
        height: i32,
        screenshot: bool,
    },
    OrchestrationChanged,
    ProjectsChanged,
    #[serde(rename_all = "camelCase")]
    BatchProgress {
        project_id: i64,
        leader: Agent,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_id: Option<String>,
        returned: usize,
        total: usize,
        running: Vec<Agent>,
        dispatched: Vec<Agent>,
        returned_agents: Vec<Agent>,
        done: bool,
    },
    #[serde(rename_all = "camelCase")]
    AgentNamed {
        project_id: i64,
        agent: Agent,
        name: String,
    },
    // Provedor e modelo do candidato que de fato começa o turno: o perfil do agente não diz isso quando há fallback.
    #[serde(rename_all = "camelCase")]
    AgentRunningOn {
        project_id: i64,
        agent: Agent,
        cli: String,
        model: String,
    },
    #[serde(rename_all = "camelCase")]
    TemporaryOverridesChanged {
        overrides: Vec<TemporaryOverride>,
    },
    #[serde(rename_all = "camelCase")]
    ModelUnavailable {
        agent: Agent,
        provider: String,
        model: String,
        detail: String,
    },
    #[serde(rename_all = "camelCase")]
    ProviderDisabled {
        provider: String,
        label: String,
        reason: String,
    },
    ProvidersChanged,
    #[serde(rename_all = "camelCase")]
    LearningSuggestionsChanged {
        project_id: i64,
        pending_count: usize,
        new_count: usize,
    },
}
