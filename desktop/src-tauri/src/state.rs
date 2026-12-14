use std::collections::{HashMap, HashSet, VecDeque};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::claude::{CliProblem, TurnActivity, TurnUsage};
use crate::console_log::ConsoleLog;
use crate::events::{Agent, AgentState};
use crate::orchestrator::continuation::ContinuationRegistry;
use crate::orchestrator::fallback::{CooldownTracker, TemporaryOverride};
use crate::orchestrator::turn_plan::TurnPlanStore;
use crate::orchestrator::{RequestOutcome, SessionPool};
use crate::permissions::PermissionBroker;
use crate::pty::PtyManager;
use crate::session_key::SessionKey;
use crate::task::{Cache, TaskRecord};
use crate::usage::UsageEngine;

pub struct AppState {
    cli: Mutex<Result<PathBuf, CliProblem>>,
    pub cache: Mutex<HashMap<i64, Cache>>,
    pub flow: Mutex<FlowQueue>,
    pub sessions: SessionPool,
    pub archive: Mutex<Vec<TaskRecord>>,
    pub permissions: PermissionBroker,
    pub decisions: Mutex<HashMap<u64, PendingDecision>>,
    pub pending_command_confirmations: Mutex<HashMap<u64, PendingCommandConfirmation>>,
    pub console: ConsoleLog,
    pub cooldowns: Mutex<CooldownTracker>,
    pub temporary_overrides: Mutex<HashMap<Agent, TemporaryOverride>>,
    pub usage: UsageEngine,
    pub economy: crate::orchestrator::economy::EconomyState,
    pub routing: crate::orchestrator::routing::RoutingState,
    pub turn_plans: TurnPlanStore,
    pub continuations: ContinuationRegistry,
    pub memory_review_active: AtomicBool,
    pub task_cards: crate::orchestrator::task_card::TaskCardQueue,
    pub pty: PtyManager,
    pub awake: crate::awake::AwakeManager,
}

impl AppState {
    pub fn new(cli: Result<PathBuf, CliProblem>) -> Self {
        Self {
            cli: Mutex::new(cli),
            cache: Mutex::new(HashMap::new()),
            flow: Mutex::new(FlowQueue::default()),
            sessions: SessionPool::default(),
            archive: Mutex::new(Vec::new()),
            permissions: PermissionBroker::default(),
            decisions: Mutex::new(HashMap::new()),
            pending_command_confirmations: Mutex::new(HashMap::new()),
            console: ConsoleLog::default(),
            cooldowns: Mutex::new(CooldownTracker::default()),
            temporary_overrides: Mutex::new(HashMap::new()),
            usage: UsageEngine::default(),
            economy: Default::default(),
            routing: Default::default(),
            turn_plans: TurnPlanStore::default(),
            continuations: ContinuationRegistry::default(),
            task_cards: Default::default(),
            memory_review_active: AtomicBool::new(false),
            pty: PtyManager::default(),
            awake: crate::awake::AwakeManager::default(),
        }
    }

    pub fn cli(&self) -> Result<PathBuf, CliProblem> {
        self.cli.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_cli(&self, cli: Result<PathBuf, CliProblem>) {
        *self.cli.lock().unwrap_or_else(|e| e.into_inner()) = cli;
    }
}

pub struct PendingDecision {
    pub agent: Agent,
    pub project_id: i64,
    pub kind: crate::events::DecisionKind,
    pub title: String,
    pub detail: String,
    pub request: String,
    pub item_id: Option<String>,
    // Opções da decisão: quando o Ember pergunta o projeto, a escolha troca o projeto do pedido.
    pub options: Vec<String>,
    pub questions: Vec<crate::events::DecisionQuestion>,
    pub channel_id: Option<i64>,
}

pub struct PendingCommandConfirmation {
    pub command: String,
    pub arguments: serde_json::Value,
    pub project_id: i64,
}

impl PendingDecision {
    pub fn event(&self, id: u64) -> crate::events::VokiaEvent {
        crate::events::VokiaEvent::Decision {
            id,
            agent: self.agent.clone(),
            kind: self.kind,
            title: self.title.clone(),
            detail: self.detail.clone(),
            options: self.options.clone(),
            questions: self.questions.clone(),
            project_id: Some(self.project_id),
            item_id: self.item_id.clone(),
            channel_id: self.channel_id,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RequestContext {
    pub run_id: Option<u64>,
    pub item_id: Option<String>,
    pub channel_id: Option<i64>,
    // Pedido delegado em paralelo: roda uma vez na instância, sem tarefa do projeto.
    pub parallel: bool,
    // Lote de delegações paralelas ao qual este pedido pertence (a junção espera todas).
    pub batch: Option<u64>,
    // Anexos que a mensagem do usuário referencia; são marcados como enviados ao gravar a mensagem.
    pub attachments: Vec<String>,
    // Pedido interrompido em retomada: reaproveita o registro original e não regrava a mensagem do usuário.
    pub resumed_run: Option<i64>,
    // Intervalo de verificação pedido pelo agente que delegou; o watchdog aplica padrão e limites.
    pub ping_seconds: Option<u64>,
    // Orquestrador que delegou e seguiu atendendo: a resposta final do fluxo vai para ele como mensagem, sem abrir turno.
    pub reply_to: Option<crate::events::Agent>,
    // Aviso (delegate com notify): ao terminar, a resposta do agente volta a reply_to como novo pedido.
    #[serde(default)]
    pub feedback: bool,
    // Correção de rumo (steering) enviada durante um turno ativo, sem esperar o término completo.
    #[serde(default)]
    pub steer: bool,
    // Disparo interno silencioso (ex.: watchdog de etapa parada): não grava mensagem no chat como se fosse do usuário.
    #[serde(default)]
    pub silent: bool,
    // Texto digitado pelo usuário (não um prompt de protocolo do app): vira o pedido literal do card.
    #[serde(default)]
    pub user_authored: bool,
}

impl RequestContext {
    pub fn new(run_id: Option<u64>, item_id: Option<String>, channel_id: Option<i64>) -> Self {
        let item_id = item_id
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        Self {
            run_id,
            item_id,
            channel_id,
            parallel: false,
            batch: None,
            attachments: Vec::new(),
            resumed_run: None,
            ping_seconds: None,
            reply_to: None,
            feedback: false,
            steer: false,
            silent: false,
            user_authored: false,
        }
    }
}

pub struct QueuedJob {
    pub db_id: Option<i64>,
    pub text: String,
    pub context: RequestContext,
    pub queued_at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitingReason {
    Paused,
    TaskPaused,
    WorktreeLimit,
    MaxParallel,
}

// Delegação paralela que esperou o teto de max_parallel, worktree ou pausa.
pub struct WaitingDelegation {
    pub base: crate::events::Agent,
    pub text: String,
    pub context: RequestContext,
    pub reason: WaitingReason,
    pub queued_at: Instant,
}

pub const DEFAULT_DELEGATION_PING_SECS: u64 = 20;
pub const MIN_DELEGATION_PING_SECS: u64 = 5;
pub const MAX_DELEGATION_PING_SECS: u64 = 300;
pub const MAX_WATCHDOG_RETRIES: u32 = 2;

// Delegação despachada; `activated` vira true quando o agente destino começa a trabalhar.
pub struct ActiveDelegation {
    pub project_id: i64,
    pub to_agent: Agent,
    pub item_id: Option<String>,
    pub created_at: Instant,
    pub ping_interval: Duration,
    pub activated: bool,
    pub retries: u32,
    pub batch: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeferredSettlement {
    pub run_id: u64,
    pub project_id: i64,
    pub outcome: RequestOutcome,
}

// Uma chave presente é um fluxo em andamento; os pedidos que chegam nesse meio-tempo esperam aqui.
#[derive(Default)]
pub struct FlowQueue {
    pub pending: HashMap<SessionKey, VecDeque<QueuedJob>>,
    // Item do turno em andamento de cada fluxo; sai junto com a chave em pending.
    pub running: HashMap<SessionKey, String>,
    pub waiting: HashMap<i64, VecDeque<WaitingDelegation>>,
    pub batches: HashMap<u64, Batch>,
    pub next_batch: u64,
    // Ramos abertos de cada card (por projeto): o principal, as linhas assíncronas e as saídas de gateway paralelo.
    pub open_branches: HashMap<(i64, String), u32>,
    // Card que chegou ao fim do fluxo, com o agente que chegou: a validação final roda quando o último ramo termina.
    pub ended: HashMap<(i64, String), crate::events::Agent>,
    // Card com algum ramo que parou por erro: a validação final não abre enquanto o card não tiver todos os ramos concluídos.
    pub stopped: HashSet<(i64, String)>,
    // RequestSettled adiados por card até fecharem todos os ramos e lotes abertos.
    pub deferred_card_settlements: HashMap<(i64, String), Vec<DeferredSettlement>>,
    // RequestSettled adiados por lote quando o fluxo não pertence a um card.
    pub deferred_batch_settlements: HashMap<u64, Vec<DeferredSettlement>>,
    // Delegações despachadas por (projeto, agente destino, card); a nova entrada da mesma chave substitui a anterior.
    pub active_delegations: HashMap<(i64, Agent, Option<String>), ActiveDelegation>,
    // Último estado emitido por (projeto, agente), para reconciliar agentes presos em Waiting.
    pub agent_states: HashMap<(i64, Agent), AgentState>,
    // Canal do turno em andamento de cada agente: estado, decisões e permissões saem nele, não só na tela do agente.
    pub agent_channels: HashMap<(i64, Agent), i64>,
    // Agentes em turn.requesters aguardando resposta em um run_turns ativo, indexados pela chave do fluxo.
    pub turn_waiters: HashMap<SessionKey, Vec<Agent>>,
    // Wakeups do líder adiados enquanto ele ainda estava executando outro turno.
    pub deferred_wakes: HashMap<(i64, Agent), DeferredWake>,
}

#[derive(Clone)]
pub struct DeferredWake {
    pub leader: Agent,
    pub from_agent: Agent,
    pub item_id: Option<String>,
    pub channel_id: Option<i64>,
    pub text: String,
}

// Um lote: as trocas paralelas de um turno do líder. A junção sai quando a última volta.
pub struct Batch {
    pub project_id: i64,
    pub leader: Agent,
    pub objective: String,
    pub variables: Vec<crate::task::Variable>,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
    pub pending: usize,
    pub results: Vec<(String, String)>,
    pub usages: Vec<TurnUsage>,
    pub activities: Vec<TurnActivity>,
    // Agente base de cada delegação despachada (total do placar); instâncias que estão rodando e que já voltaram.
    pub dispatched: Vec<crate::events::Agent>,
    pub started: Vec<crate::events::Agent>,
    pub returned: Vec<crate::events::Agent>,
    // Contadores da tarefa do líder: a réplica confere política e limites contra eles.
    pub counters: crate::orchestration::counters::TaskCounters,
}
