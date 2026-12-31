use crate::db::anchored_channel;
use std::collections::{HashMap, HashSet, VecDeque};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::claude::{TurnActivity, TurnUsage};
use crate::console_log::ConsoleLog;
use crate::events::{Agent, AgentState, Speaker};
use crate::orchestrator::continuation::ContinuationRegistry;
use crate::orchestrator::fallback::{CooldownTracker, TemporaryOverride};
use crate::orchestrator::turn_plan::TurnPlanStore;
use crate::orchestrator::{RequestOutcome, SessionPool};
use crate::permissions::{ExecutionOrigin, PermissionBroker};
use crate::pty::PtyManager;
use crate::session_key::SessionKey;
use crate::task::{Cache, TaskRecord};
use crate::usage::UsageEngine;

#[derive(Default)]
pub struct AppState {
    pub cache: Mutex<HashMap<i64, Cache>>,
    pub flow: Mutex<FlowQueue>,
    pub sessions: SessionPool,
    pub steering: crate::orchestrator::steer_registry::SteerRegistry,
    pub archive: Mutex<Vec<TaskRecord>>,
    pub permissions: PermissionBroker,
    pub decisions: Mutex<HashMap<u64, PendingDecision>>,
    pub pending_command_confirmations: Mutex<HashMap<u64, PendingCommandConfirmation>>,
    pub confirmation_batches: crate::orchestrator::ConfirmationBatches,
    pub approved_command_retries: Mutex<HashSet<(i64, String, Option<String>)>>,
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

#[derive(Clone)]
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
    pub room_id: Option<String>,
}

pub struct PendingCommandConfirmation {
    pub command: String,
    pub arguments: serde_json::Value,
    pub project_id: i64,
    pub agent: crate::events::Agent,
    pub origin: ExecutionOrigin,
}

impl PendingDecision {
    pub fn origin(&self) -> ExecutionOrigin {
        ExecutionOrigin {
            project_id: self.project_id,
            item_id: self.item_id.clone(),
            channel_id: self.channel_id,
            room_id: self.room_id.clone(),
        }
    }

    pub fn event(&self, id: u64) -> crate::events::VokiaEvent {
        crate::events::VokiaEvent::Decision {
            id,
            agent: self.agent.clone(),
            kind: self.kind,
            title: self.title.clone(),
            detail: self.detail.clone(),
            options: self.options.clone(),
            questions: self.questions.clone(),
            project_id: (self.project_id > 0).then_some(self.project_id),
            item_id: self.item_id.clone(),
            channel_id: self.channel_id,
            room_id: self.room_id.clone(),
            continues_thread: self.continues_thread(),
        }
    }

    // Confirmar um comando ou trocar de provedor não escreve a resposta na thread.
    fn continues_thread(&self) -> bool {
        self.room_id.is_some()
            && !crate::orchestrator::fallback::is_switch_decision(&self.request)
            && !crate::orchestrator::command_consent::is_confirmation_request(&self.request)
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
    // Consulta: quem delegou parou o próprio trabalho à espera deste resultado e é acordado com ele.
    #[serde(default)]
    pub awaits_return: bool,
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
    // Worktree escolhido no composer: vazio é a pasta padrão e None mantém o da conversa.
    #[serde(default)]
    pub worktree_path: Option<String>,
    // Desfecho de algo que esta instância pediu: espera na fila dela em vez de ir para uma réplica sem o histórico.
    #[serde(default)]
    pub same_instance: bool,
}

impl RequestContext {
    pub fn new(run_id: Option<u64>, item_id: Option<String>, channel_id: Option<i64>) -> Self {
        let item_id = item_id
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        Self {
            run_id,
            channel_id: anchored_channel(channel_id, item_id.as_deref()),
            item_id,
            parallel: false,
            batch: None,
            attachments: Vec::new(),
            resumed_run: None,
            ping_seconds: None,
            reply_to: None,
            awaits_return: false,
            feedback: false,
            steer: false,
            silent: false,
            user_authored: false,
            worktree_path: None,
            same_instance: false,
        }
    }
}

pub struct QueuedJob {
    pub db_id: Option<i64>,
    pub text: String,
    pub context: RequestContext,
    pub queued_at: Instant,
}

impl QueuedJob {
    pub fn new(db_id: Option<i64>, text: String, context: RequestContext) -> Self {
        Self {
            db_id,
            text,
            context,
            queued_at: Instant::now(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

impl WaitingDelegation {
    pub fn new(base: crate::events::Agent, text: String, context: RequestContext, reason: WaitingReason) -> Self {
        Self {
            base,
            text,
            context,
            reason,
            queued_at: Instant::now(),
        }
    }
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

impl DeferredSettlement {
    pub fn failed(run_id: u64, project_id: i64) -> Self {
        Self {
            run_id,
            project_id,
            outcome: RequestOutcome::Failed,
        }
    }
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
    // Card que o usuário mandou executar ou devolveu: quando o trabalho nele acaba, vai para revisão mesmo que o agente não o envie.
    pub ordered: HashSet<(i64, String)>,
    // Card cujo agente já foi lembrado do que falta: repete só quando as pendências mudam (progresso real), com teto.
    pub reminded: HashMap<(i64, String), PendingReminder>,
    // RequestSettled adiados por card até fecharem todos os ramos e lotes abertos.
    pub deferred_card_settlements: HashMap<(i64, String), Vec<DeferredSettlement>>,
    // RequestSettled adiados por lote quando o fluxo não pertence a um card.
    pub deferred_batch_settlements: HashMap<u64, Vec<DeferredSettlement>>,
    // Delegações despachadas por (projeto, agente destino, card); a nova entrada da mesma chave substitui a anterior.
    pub active_delegations: HashMap<(i64, Agent, Option<String>), ActiveDelegation>,
    // Último estado emitido por (projeto, agente), para reconciliar agentes presos em Waiting.
    pub agent_states: HashMap<(i64, Agent), AgentState>,
    // Canal do turno em andamento de cada agente e card: estado, decisões e permissões saem nele.
    // O card entra na chave porque ramos paralelos de cards diferentes rodam na mesma instância.
    pub agent_channels: HashMap<(i64, Agent, Option<String>), i64>,
    // Agentes em turn.requesters aguardando resposta em um run_turns ativo, indexados pela chave do fluxo.
    pub turn_waiters: HashMap<SessionKey, Vec<Agent>>,
    // Wakeups do líder adiados (ocupado, pausado ou com decisão aberta), em ordem de chegada: nenhum substitui outro.
    pub deferred_wakes: HashMap<(i64, Agent), Vec<DeferredWake>>,
    // Pedidos entre agentes segurados por agente pausado ou decisão aberta no card; voltam quando a trava sai.
    pub held_requests: Vec<HeldRequest>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldRequest {
    pub project_id: i64,
    pub from: Speaker,
    pub recipient: Agent,
    pub text: String,
    pub context: RequestContext,
}

impl FlowQueue {
    // Canal do turno do card; sem card, o canal do agente só vale quando é o único registrado (vários cards = ambíguo).
    pub fn agent_channel_of(&self, project_id: i64, agent: &Agent, item_id: Option<&str>) -> Option<i64> {
        let exact = (project_id, agent.clone(), item_id.map(str::to_string));
        if let Some(channel) = self.agent_channels.get(&exact) {
            return Some(*channel);
        }
        if item_id.is_some() {
            return None;
        }
        let mut own = self
            .agent_channels
            .iter()
            .filter(|((project, owner, _), _)| *project == project_id && owner == agent)
            .map(|(_, channel)| *channel);
        let only = own.next()?;
        own.next().is_none().then_some(only)
    }

    // Sem card esquece todos os canais do agente; com card, só o dele.
    pub fn forget_agent_channels(&mut self, project_id: i64, agent: &Agent, item_id: Option<&str>) {
        self.agent_channels.retain(|(project, owner, item), _| {
            !(*project == project_id && owner == agent && item_id.is_none_or(|wanted| item.as_deref() == Some(wanted)))
        });
    }

    pub fn enqueue_waiting(&mut self, project_id: i64, waiting: WaitingDelegation) {
        self.waiting.entry(project_id).or_default().push_back(waiting);
    }

    pub fn pop_waiting(&mut self, project_id: i64) -> Option<WaitingDelegation> {
        self.waiting.get_mut(&project_id)?.pop_front()
    }

    // Agentes em Waiting (aguardando lote ou decisão humana) não consomem vaga de execução paralela.
    pub fn active_running_count(&self, project_id: i64) -> i64 {
        self.pending
            .keys()
            .filter(|key| {
                key.project_id == project_id
                    && self.agent_states.get(&(project_id, key.agent.clone())) != Some(&AgentState::Waiting)
            })
            .count() as i64
    }

    pub fn open_branch_count(&self, project_id: i64, item_id: &str) -> u32 {
        self.open_branches
            .get(&(project_id, item_id.to_string()))
            .copied()
            .unwrap_or(0)
    }

    // Cards com trabalho vivo no projeto: turno rodando, ramo aberto ou delegação despachada.
    pub fn active_items(&self, project_id: i64) -> Vec<&str> {
        let running = self
            .running
            .iter()
            .filter(|(key, _)| key.project_id == project_id)
            .map(|(_, item)| item.as_str());
        let branches = self
            .open_branches
            .iter()
            .filter(|((pid, _), count)| *pid == project_id && **count > 0)
            .map(|((_, item), _)| item.as_str());
        let delegations = self
            .active_delegations
            .iter()
            .filter(|((pid, _, _), _)| *pid == project_id)
            .filter_map(|(_, delegation)| delegation.item_id.as_deref());
        running
            .chain(branches)
            .chain(delegations)
            .filter(|item| !item.trim().is_empty())
            .collect()
    }

    // Ordem do usuário em que ninguém mais tem trabalho a entregar no card.
    pub fn is_order_settled(&self, project_id: i64, item_id: &str) -> bool {
        let working = self.open_branch_count(project_id, item_id) > 0
            || self
                .batches
                .values()
                .any(|batch| batch.project_id == project_id && batch.item_id.as_deref() == Some(item_id))
            || self
                .active_delegations
                .iter()
                .any(|((pid, _, _), delegation)| *pid == project_id && delegation.item_id.as_deref() == Some(item_id));
        !working && self.ordered.contains(&(project_id, item_id.to_string()))
    }

    pub fn close_order(&mut self, project_id: i64, item_id: &str) {
        let card = (project_id, item_id.to_string());
        self.ordered.remove(&card);
        self.reminded.remove(&card);
    }

    // Permite novo lembrete na primeira vez ou quando as pendências mudaram (progresso real),
    // até o teto de segurança. Encerrar com as mesmas pendências não repete o lembrete.
    pub fn record_progress_reminder(
        &mut self,
        project_id: i64,
        item_id: &str,
        pending: &[String],
    ) -> bool {
        if pending.is_empty() {
            return false;
        }
        let key = (project_id, item_id.to_string());
        let entry = self.reminded.entry(key).or_default();
        if entry.count >= MAX_PROGRESS_REMINDERS || entry.last_pending == pending {
            return false;
        }
        entry.last_pending = pending.to_vec();
        entry.count += 1;
        true
    }

    pub fn defer_wake(&mut self, project_id: i64, leader_base: Agent, wake: DeferredWake) {
        let wakes = self.deferred_wakes.entry((project_id, leader_base)).or_default();
        // Aviso mais recente do mesmo agente no mesmo card substitui o anterior, evitando entrega atrasada/desatualizada.
        if !wake.feedback && wake.item_id.is_some() {
            let incoming_base = crate::agents::replica_of(wake.from_agent.as_str())
                .map_or(wake.from_agent.as_str(), |(base, _)| base);
            wakes.retain(|existing| {
                let existing_base = crate::agents::replica_of(existing.from_agent.as_str())
                    .map_or(existing.from_agent.as_str(), |(base, _)| base);
                existing.feedback
                    || existing.item_id != wake.item_id
                    || existing_base != incoming_base
            });
        }
        wakes.push(wake);
    }

    pub fn take_deferred_wakes(
        &mut self,
        matches: impl Fn(i64, &DeferredWake) -> bool,
    ) -> Vec<DeferredWake> {
        let mut taken = Vec::new();
        self.deferred_wakes.retain(|(project_id, _), wakes| {
            let (out, kept): (Vec<_>, Vec<_>) =
                std::mem::take(wakes).into_iter().partition(|wake| matches(*project_id, wake));
            taken.extend(out);
            *wakes = kept;
            !wakes.is_empty()
        });
        taken
    }
}

const MAX_PROGRESS_REMINDERS: u8 = 12;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PendingReminder {
    pub last_pending: Vec<String>,
    pub count: u8,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeferredWake {
    pub leader: Agent,
    pub from_agent: Agent,
    pub item_id: Option<String>,
    pub channel_id: Option<i64>,
    pub text: String,
    #[serde(default)]
    pub feedback: bool,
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
    // Quem consultou o líder deste lote e ainda espera a resposta: o resultado vai para ele, sem revisão no meio.
    pub returns_to: Option<crate::events::Agent>,
}
