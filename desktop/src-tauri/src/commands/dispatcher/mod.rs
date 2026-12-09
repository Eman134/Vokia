use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::events::Agent;
use crate::i18n::{locale_from_app, tr, Locale, LocalizedText};
use crate::orchestrator::command_consent;
use crate::projects::ProjectError;
use crate::state::AppState;

use super::{
    advisor, agents, artifacts, attachments, backlog, channels, command_search, delivery, economy,
    execution_mode, firecrawl, history, learning, mcp_connections, orchestration, projects,
    providers, pty, roles, routing, search, settings, sprints, task_card, team, turn_plan, usage,
    usage_analytics, web_search,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPolicy {
    Read,
    ProjectWrite,
    ConfirmByUser,
    UserOnly,
    UiOnly,
}

impl CommandPolicy {
    pub const fn is_agent_callable(self) -> bool {
        matches!(
            self,
            CommandPolicy::Read | CommandPolicy::ProjectWrite | CommandPolicy::ConfirmByUser
        )
    }
}

pub struct CommandMeta {
    pub domain: &'static str,
    pub name: &'static str,
    pub description: LocalizedText,
    pub when_to_use: LocalizedText,
    pub policy: CommandPolicy,
    pub schema: fn(Locale) -> Value,
}

pub(crate) const APP_PREFIX: &str = "app:";

fn ui_only_error(locale: Locale) -> &'static str {
    tr(
        locale,
        "Comando exclusivo da interface gráfica (não disponível via MCP/CLI).",
        "UI-only command (exclusive to the graphical interface; unavailable via MCP/CLI).",
    )
}

fn user_only_error(locale: Locale) -> &'static str {
    tr(
        locale,
        "Comando restrito ao usuário (não disponível para agentes via MCP/CLI); peça ao usuário pela interface.",
        "User-only command (restricted to the user; unavailable to agents via MCP/CLI); ask the user through the UI.",
    )
}

const fn exposed(
    domain: &'static str,
    name: &'static str,
    description: (&'static str, &'static str),
    when_to_use: (&'static str, &'static str),
    schema: fn(Locale) -> Value,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description: LocalizedText::new(description.0, description.1),
        when_to_use: LocalizedText::new(when_to_use.0, when_to_use.1),
        policy: default_policy_for(name),
        schema,
    }
}

const fn user_only(
    domain: &'static str,
    name: &'static str,
    description: (&'static str, &'static str),
    when_to_use: (&'static str, &'static str),
    schema: fn(Locale) -> Value,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description: LocalizedText::new(description.0, description.1),
        when_to_use: LocalizedText::new(when_to_use.0, when_to_use.1),
        policy: CommandPolicy::UserOnly,
        schema,
    }
}

const fn confirm_by_user(
    domain: &'static str,
    name: &'static str,
    description: (&'static str, &'static str),
    when_to_use: (&'static str, &'static str),
    schema: fn(Locale) -> Value,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description: LocalizedText::new(description.0, description.1),
        when_to_use: LocalizedText::new(when_to_use.0, when_to_use.1),
        policy: CommandPolicy::ConfirmByUser,
        schema,
    }
}

const fn ui_only(
    domain: &'static str,
    name: &'static str,
    description: (&'static str, &'static str),
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description: LocalizedText::new(description.0, description.1),
        when_to_use: LocalizedText::new("", ""),
        policy: CommandPolicy::UiOnly,
        schema: empty_object_schema,
    }
}

const fn str_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn default_policy_for(name: &str) -> CommandPolicy {
    const READ_COMMANDS: &[&str] = &[
        "cli_problem",
        "list_agent_pauses",
        "list_interrupted_runs",
        "request_target",
        "list_queued_requests",
        "ask_btw",
        "check_connection",
        "agent_console",
        "list_projects",
        "get_economy_level",
        "get_economy_config",
        "get_advisor_config",
        "list_mcp_catalog",
        "list_mcp_connections",
        "ask_advisor",
        "get_routing_table",
        "get_execution_mode",
        "inspect_folder",
        "inspect_github_repo",
        "load_history",
        "load_history_page",
        "load_thread_summaries",
        "list_permission_rules",
        "list_channels",
        "list_backlog",
        "list_git_refs",
        "list_archived_backlog_items",
        "list_sprints",
        "list_artifact_kinds",
        "list_artifacts",
        "get_artifact",
        "read_attachment_preview",
        "list_agents",
        "available_providers",
        "list_temporary_overrides",
        "role_list",
        "get_orchestration",
        "list_agent_activity",
        "queue_metrics",
        "list_agent_copies",
        "list_orch_events",
        "list_turn_checkpoints",
        "get_turn_plan",
        "list_providers",
        "check_provider_status",
        "get_active_llm",
        "discover_provider_models",
        "build_setup_prompt",
        "get_provider_login_state",
        "list_provider_env",
        "db_problem",
        "get_settings",
        "get_plan_usage",
        "refresh_plan_usage",
        "get_usage_analytics",
        "global_search",
        "command_search",
        "history_search",
        "history_read",
        "list_turn_work_steps",
        "web_search",
        "firecrawl",
        "get_firecrawl_status",
        "list_learning_suggestions",
        "list_project_memories",
        "get_context_graph",
        "memory_graph_query",
    ];
    let mut i = 0;
    while i < READ_COMMANDS.len() {
        if str_eq(name, READ_COMMANDS[i]) {
            return CommandPolicy::Read;
        }
        i += 1;
    }
    CommandPolicy::ProjectWrite
}

fn is_project_scoped(name: &str) -> bool {
    matches!(
        name,
        "send_request"
            | "set_agent_paused"
            | "stop_agent_turn"
            | "request_target"
            | "enqueue_queued_request"
            | "ask_btw"
            | "agent_console"
            | "clear_conversation"
            | "load_history"
            | "load_history_page"
            | "load_thread_summaries"
            | "list_permission_rules"
            | "get_execution_mode"
            | "set_step_model"
            | "list_channels"
            | "create_channel"
            | "update_channel"
            | "delete_channel"
            | "list_backlog"
            | "save_backlog_item"
            | "create_backlog_item"
            | "create_request_from_proposal"
            | "move_backlog_item"
            | "reorder_backlog_column"
            | "set_item_priority"
            | "set_item_effort"
            | "set_item_execution_style"
            | "return_task"
            | "stop_task_run"
            | "save_item_plan"
            | "add_backlog_label"
            | "remove_backlog_label"
            | "link_git_ref"
            | "unlink_git_ref"
            | "list_git_refs"
            | "set_backlog_responsible"
            | "archive_backlog_item"
            | "restore_backlog_item"
            | "list_archived_backlog_items"
            | "delete_backlog_item"
            | "list_sprints"
            | "create_sprint"
            | "update_sprint"
            | "close_sprint"
            | "delete_sprint"
            | "set_item_sprint"
            | "list_artifacts"
            | "get_artifact"
            | "create_artifact"
            | "update_artifact"
            | "delete_artifact"
            | "set_artifact_check"
            | "set_artifact_criterion"
            | "update_item_plan"
            | "import_plan"
            | "save_attachment_files"
            | "discard_attachment"
            | "list_agent_copies"
            | "list_orch_events"
            | "list_turn_checkpoints"
            | "create_turn_checkpoint"
            | "restore_turn_checkpoint"
            | "get_turn_plan"
            | "get_usage_analytics"
            | "global_search"
            | "history_search"
            | "history_read"
            | "list_turn_work_steps"
            | "web_search"
            | "firecrawl"
            | "run_memory_review"
            | "list_learning_suggestions"
            | "list_project_memories"
            | "save_project_memory"
            | "get_context_graph"
            | "memory_graph_query"
            | "memory_graph_save"
    )
}

mod schemas;
use schemas::*;

const COMMANDS: &[CommandMeta] = &[
    exposed(
        "team",
        "cli_problem",
        (
            "Problema detectado ao localizar a CLI do Claude, se houver.",
            "Problem detected while locating the Claude CLI, if any.",
        ),
        (
            "Para diagnosticar por que nenhum agente consegue rodar: devolve o problema ao localizar a CLI do Claude, ou nada se estiver tudo certo.",
            "To diagnose why no agent can run: returns the issue locating the Claude CLI, or null if everything is ready.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "recheck_cli",
        (
            "Localiza de novo a CLI padrão (Claude) sem reiniciar o app e devolve o problema, ou nada se estiver tudo certo. Para o estado de todos os provedores use check_provider_status.",
            "Re-locates the default CLI (Claude) without restarting the app and returns the problem, or null if everything is ready. For the status of all providers, use check_provider_status.",
        ),
        (
            "Depois de instalar ou logar a CLI padrão: reexecuta a localização e devolve { reason, details, fixCommand }, ou nada se a CLI está pronta.",
            "After installing or signing into the default CLI: re-runs detection and returns { reason, details, fixCommand }, or null if ready.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "send_request",
        (
            "Envia um pedido de texto a um agente de um projeto. Parâmetros: projectId, to, text; opcionais: itemId, channelId, attachments, steer (boolean para corrigir um turno ativo sem esperar o término), userAuthored (boolean; true só para texto digitado pelo usuário, que vira o pedido literal do card criado ou atualizado no turno).",
            "Sends a text request to an agent in a project. Parameters: projectId, to, text; optional: itemId, channelId, attachments, steer (boolean to steer an active turn without waiting for it to finish), userAuthored (boolean; true only for user-typed text, which becomes the literal request of the card created or updated in the turn).",
        ),
        (
            "Para enviar um pedido a um agente em nome do usuário. Exige o projeto e o agente destino; use depois de conferir o projeto com list_projects.",
            "To send a request to an agent on behalf of the user. Requires the project and target agent; use after checking the project with list_projects.",
        ),
        empty_object_schema,
    ),
    user_only(
        "team",
        "answer_permission",
        (
            "Responde a um pedido de permissão pendente. Parâmetros: id, allow, always, root (opcional; com always grava a regra do comando raiz \"<raiz> *\" e vale para qualquer argumento), reason (opcional, só na negação).",
            "Answers a pending permission request. Parameters: id, allow, always, root (optional; with always saves the root command rule \"<root> *\" for any arguments), reason (optional, only on denial).",
        ),
        (
            "Para aprovar ou negar um pedido de permissão pendente de uma ferramenta; precisa do id do pedido.",
            "To approve or deny a pending tool permission request; requires the request id.",
        ),
        empty_object_schema,
    ),
    user_only(
        "team",
        "answer_decision",
        (
            "Responde a uma decisão pendente do fluxo.",
            "Answers a pending workflow decision.",
        ),
        (
            "Para responder uma decisão pendente pedida ao usuário; precisa do id da decisão e do texto da resposta.",
            "To answer a pending decision requested from the user; requires the decision id and answer text.",
        ),
        empty_object_schema,
    ),
    user_only(
        "team",
        "dismiss_decision",
        (
            "Ignora/descarta uma decisão pendente do fluxo sem enviar resposta ao agente.",
            "Dismisses/discards a pending workflow decision without sending a response to the agent.",
        ),
        (
            "Para descartar uma decisão pendente que não precisa de resposta (id).",
            "To dismiss a pending decision that does not need an answer (id).",
        ),
        schema_dismiss_decision,
    ),
    exposed(
        "team",
        "list_agent_pauses",
        (
            "Lista os agentes pausados por projeto.",
            "Lists paused agents per project.",
        ),
        (
            "Para saber quais agentes estão pausados em cada projeto antes de delegar trabalho.",
            "To check which agents are paused in each project before delegating work.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "list_interrupted_runs",
        (
            "Lista as execuções interrompidas.",
            "Lists interrupted runs.",
        ),
        (
            "Para ver execuções interrompidas que ainda podem ser retomadas ou descartadas.",
            "To inspect interrupted runs that can still be resumed or discarded.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "resume_interrupted_run",
        (
            "Retoma uma execução interrompida de onde parou, sem reenviar o pedido: entrega ao agente original (ou ao Ember, se já houve delegações) o estado parcial com delegações, mensagens e ferramentas já registradas. Parâmetro: id (de list_interrupted_runs). Devolve o RequestOutcome.",
            "Resumes an interrupted run from where it stopped without re-sending the prompt: passes partial state with recorded delegations, messages, and tools to the original agent (or Ember if delegations already occurred). Parameter: id (from list_interrupted_runs). Returns RequestOutcome.",
        ),
        (
            "Para continuar uma execução interrompida; liste antes com list_interrupted_runs e use o id dela.",
            "To continue an interrupted run; list first with list_interrupted_runs and pass its id.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "discard_interrupted_run",
        (
            "Descarta uma execução interrompida.",
            "Discards an interrupted run.",
        ),
        (
            "Para abandonar uma execução interrompida que não deve mais continuar.",
            "To abandon an interrupted run that should no longer continue.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "set_agent_paused",
        (
            "Pausa ou retoma um agente em um projeto.",
            "Pauses or resumes an agent in a project.",
        ),
        (
            "Para pausar ou retomar um agente em um projeto sem excluí-lo.",
            "To pause or resume an agent in a project without deleting it.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "stop_agent_turn",
        (
            "Interrompe o turno em andamento de um agente sem pausá-lo.",
            "Stops an agent's active turn without pausing it.",
        ),
        (
            "Para parar imediatamente o pensamento/execução atual de um agente (projectId, agent, itemId opcional).",
            "To immediately stop an agent's current thinking/execution (projectId, agent, optional itemId).",
        ),
        schema_stop_agent_turn,
    ),
    exposed(
        "team",
        "request_target",
        (
            "Diz qual instância do agente atenderia um pedido agora e se ela está ocupada. Parâmetros: projectId, to; opcional: itemId (o card fica com a instância que já o executa). Devolve { agent, busy }; busy true quer dizer que o pedido entraria na fila dessa instância.",
            "Returns which agent instance would handle a request now and whether it is busy. Parameters: projectId, to; optional: itemId (the card stays on the instance already running it). Returns { agent, busy }; busy true means the request would queue on that instance.",
        ),
        (
            "Para decidir entre enviar já, corrigir o turno ativo (send_request com steer) ou deixar o pedido pendente na fila.",
            "To decide between sending immediately, steering the active turn (send_request with steer), or leaving the request queued.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "list_queued_requests",
        (
            "Lista os pedidos persistidos na fila de entrada.",
            "Lists persisted requests in the incoming queue.",
        ),
        (
            "Para consultar os pedidos aguardando envio na fila.",
            "To inspect requests waiting in the queue.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "enqueue_queued_request",
        (
            "Adiciona um pedido na fila persistida. Parâmetros: projectId, to, text, channelId (opcional), itemId (opcional), attachments (opcional), userAuthored (opcional, true só para texto digitado pelo usuário).",
            "Adds a request to the persisted queue. Parameters: projectId, to, text, channelId (optional), itemId (optional), attachments (optional), userAuthored (optional, true only for user-typed text).",
        ),
        (
            "Para enfileirar um pedido persistido no banco.",
            "To enqueue a persisted request in the database.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "ask_btw",
        (
            "Faz uma pergunta rápida (/btw) sem ferramentas, sem entrar na fila e sem interromper o turno ativo. Parâmetros: question, agent (opcional), projectId (opcional).",
            "Asks a quick side question (/btw) without tools, without queueing, and without interrupting the active turn. Parameters: question, agent (optional), projectId (optional).",
        ),
        (
            "Para responder dúvidas rápidas em paralelo durante uma tarefa.",
            "To answer quick questions in parallel during a task.",
        ),
        schema_ask_btw,
    ),
    exposed(
        "team",
        "update_queued_request",
        (
            "Atualiza o texto de um pedido na fila. Parâmetros: id, text.",
            "Updates the text of a queued request. Parameters: id, text.",
        ),
        (
            "Para editar um pedido ainda na fila.",
            "To edit a request still waiting in the queue.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "move_queued_request",
        (
            "Move um pedido na fila para cima ou para baixo. Parâmetros: id, direction ('up' ou 'down').",
            "Moves a queued request up or down. Parameters: id, direction ('up' or 'down').",
        ),
        (
            "Para reordenar a fila de pedidos.",
            "To reorder the request queue.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "remove_queued_request",
        (
            "Remove um pedido da fila persistida. Parâmetro: id.",
            "Removes a request from the persisted queue. Parameter: id.",
        ),
        (
            "Para cancelar ou remover um pedido da fila.",
            "To cancel or remove a request from the queue.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "check_connection",
        (
            "Verifica se o provedor padrão está acessível.",
            "Checks whether the default provider is reachable.",
        ),
        (
            "Para verificar se o provedor padrão responde antes de culpar o agente por uma falha.",
            "To verify that the default provider responds before blaming an agent for a failure.",
        ),
        empty_object_schema,
    ),
    exposed(
        "team",
        "agent_console",
        (
            "Devolve o console recente de um agente em um projeto.",
            "Returns the recent console output of an agent in a project.",
        ),
        (
            "Para inspecionar as últimas linhas do console de um agente em um projeto ao investigar um erro.",
            "To inspect the latest console lines of an agent in a project when investigating an error.",
        ),
        empty_object_schema,
    ),
    exposed(
        "projects",
        "list_projects",
        (
            "Lista os projetos.",
            "Lists all projects.",
        ),
        (
            "Para descobrir os projetos e seus ids; use antes de qualquer comando que peça projectId.",
            "To discover projects and their ids; use before any command requiring projectId.",
        ),
        empty_object_schema,
    ),
    user_only(
        "projects",
        "select_project",
        (
            "Seleciona o projeto ativo.",
            "Selects the active project.",
        ),
        (
            "Para trocar o projeto ativo do usuário; use só quando o usuário pedir.",
            "To switch the user's active project; use only when requested by the user.",
        ),
        empty_object_schema,
    ),
    ui_only(
        "projects",
        "pick_folder",
        (
            "Abre o seletor de pasta do sistema.",
            "Opens the system folder picker.",
        ),
    ),
    ui_only(
        "permissions",
        "set_execution_mode",
        (
            "Define o modo de execução de um projeto: manual, planejamento, auto ou bypass (só a interface).",
            "Sets a project's execution mode: manual, planejamento, auto, or bypass (UI-only).",
        ),
    ),
    exposed(
        "usage",
        "get_economy_level",
        (
            "Devolve o modo econômico do app inteiro: { level: \"normal\"|\"economic\", auto: \"ask\"|\"on\"|\"off\", engagedByAuto }. Sem parâmetros.",
            "Returns the app-wide economy mode: { level: \"normal\"|\"economic\", auto: \"ask\"|\"on\"|\"off\", engagedByAuto }. No parameters.",
        ),
        (
            "Para saber se o app está poupando cota (tetos de modelo e esforço, paralelismo, instâncias, worktree e contexto, configuráveis em get_economy_config) e se isso foi ligado automaticamente.",
            "To check whether the app is saving quota (model and effort caps, parallelism, instances, worktree, and context, configurable via get_economy_config) and whether it was engaged automatically.",
        ),
        empty_object_schema,
    ),
    exposed(
        "usage",
        "get_economy_config",
        (
            "Devolve o que o modo Econômico muda: { tierCap, effortCap, agents: { <agentId>: { exempt, tierCap, effortCap } }, maxParallel, maxInstances, turnGapSecs, memoryContextChars, worktreePolicy }. Sem parâmetros.",
            "Returns what Economy mode changes: { tierCap, effortCap, agents: { <agentId>: { exempt, tierCap, effortCap } }, maxParallel, maxInstances, turnGapSecs, memoryContextChars, worktreePolicy }. No parameters.",
        ),
        (
            "Para ver os tetos do modo Econômico antes de alterá-los.",
            "To inspect Economy mode caps before changing them.",
        ),
        empty_object_schema,
    ),
    exposed(
        "usage",
        "set_economy_config",
        (
            "Grava a configuração do modo Econômico. Parâmetro: config (o objeto completo de get_economy_config). tierCap: basic|intermediate|advanced ou null; effortCap: low|medium|high|xhigh|max ou null; agents: exceções por agente (exempt ignora o modo); maxParallel e maxInstances: inteiros >= 1 ou null; turnGapSecs: segundos entre turnos; memoryContextChars: 400 a 2200; worktreePolicy: \"paralelo\", \"nunca\" ou null (mantém a política do mapa). Vale só enquanto o nível for Econômico.",
            "Saves Economy mode configuration. Parameter: config (the full object from get_economy_config). tierCap: basic|intermediate|advanced or null; effortCap: low|medium|high|xhigh|max or null; agents: per-agent overrides (exempt bypasses economy mode); maxParallel and maxInstances: integers >= 1 or null; turnGapSecs: seconds between turns; memoryContextChars: 400 to 2200; worktreePolicy: \"paralelo\", \"nunca\", or null (keeps map policy). Active only while level is economic.",
        ),
        (
            "Para ajustar quanto o modo Econômico poupa, em cima do time e do mapa que a pessoa montou.",
            "To tune how much quota Economy mode saves on top of the configured team and map.",
        ),
        schema_set_economy_config,
    ),
    exposed(
        "usage",
        "set_economy_level",
        (
            "Define o modo econômico do app inteiro. Parâmetro: level (\"normal\" ou \"economic\"). Devolve o mesmo que get_economy_level. A escolha manual não volta sozinha a Normal quando a cota renova.",
            "Sets the app-wide economy mode. Parameter: level (\"normal\" or \"economic\"). Returns the same payload as get_economy_level. A manual choice does not automatically revert to normal when quota resets.",
        ),
        (
            "Para poupar cota quando o limite de um provedor está perto, ou para voltar ao desempenho normal.",
            "To save quota when a provider limit is close, or to return to normal performance.",
        ),
        schema_set_economy_level,
    ),
    exposed(
        "usage",
        "get_advisor_config",
        (
            "Devolve a configuração do Advisor: { defaults, projects } com { mode: \"off\"|\"ask\"|\"auto\", triage, review, reevaluate, handoffQa, lightTier, consultTier, maxConsultsPerStep }; projects é indexado pelo id do projeto e herda defaults quando ausente. Sem parâmetros.",
            "Returns the Advisor configuration: { defaults, projects } with { mode: \"off\"|\"ask\"|\"auto\", triage, review, reevaluate, handoffQa, lightTier, consultTier, maxConsultsPerStep }; projects is keyed by project id and inherits defaults when absent. No parameters.",
        ),
        (
            "Para ver se o Advisor está ligado num projeto e o que ele faz (triagem, revisão, reavaliação, QA na passagem de etapa).",
            "To see if the Advisor is enabled in a project and what it handles (triage, review, reevaluation, handoff QA).",
        ),
        empty_object_schema,
    ),
    exposed(
        "providers",
        "list_mcp_catalog",
        (
            "Lista o catálogo embutido de servidores MCP conhecidos: id, name, category, transport (http|stdio), url ou command+args, secrets pedidos, extraArg, local (funciona sem rede), oauthOnly (ainda não conectável) e docs. Sem parâmetros.",
            "Lists the built-in catalog of known MCP servers: id, name, category, transport (http|stdio), url or command+args, required secrets, extraArg, local (works offline), oauthOnly (not yet connectable), and docs. No parameters.",
        ),
        (
            "Para saber que servidores MCP de terceiros o Vokia sabe conectar.",
            "To see which third-party MCP servers Vokia knows how to connect.",
        ),
        empty_object_schema,
    ),
    exposed(
        "providers",
        "list_mcp_connections",
        (
            "Lista os servidores MCP de terceiros conectados: { servers: [{ id, name, transport, url|command+args, defaultEnabled, consentedAt, secretKeys, secretsSaved }], projects } onde projects[projectId][id] é \"on\" ou \"off\" (ausente herda defaultEnabled). Nunca devolve valores de segredo. Sem parâmetros.",
            "Lists connected third-party MCP servers: { servers: [{ id, name, transport, url|command+args, defaultEnabled, consentedAt, secretKeys, secretsSaved }], projects } where projects[projectId][id] is \"on\" or \"off\" (when absent, inherits defaultEnabled). Never returns secret values. No parameters.",
        ),
        (
            "Para ver quais MCPs de terceiros estão conectados e em quais projetos valem.",
            "To check which third-party MCPs are connected and which projects enable them.",
        ),
        empty_object_schema,
    ),
    ui_only(
        "providers",
        "save_mcp_connection",
        (
            "Conecta ou edita um servidor MCP de terceiros, com segredos e consentimento (só a interface).",
            "Connects or edits a third-party MCP server with secrets and consent (UI-only).",
        ),
    ),
    ui_only(
        "providers",
        "remove_mcp_connection",
        (
            "Remove um servidor MCP de terceiros e seus segredos (só a interface).",
            "Removes a third-party MCP server and its secrets (UI-only).",
        ),
    ),
    ui_only(
        "providers",
        "set_mcp_project_enabled",
        (
            "Liga ou desliga um servidor MCP num projeto (só a interface).",
            "Enables or disables an MCP server in a project (UI-only).",
        ),
    ),
    ui_only(
        "providers",
        "test_mcp_connection",
        (
            "Abre o servidor MCP e lista suas ferramentas (só a interface).",
            "Connects to the MCP server and lists its tools (UI-only).",
        ),
    ),
    ui_only(
        "providers",
        "import_mcp_json",
        (
            "Lê um .mcp.json e devolve rascunhos de conexão (só a interface).",
            "Reads a .mcp.json file and returns connection drafts (UI-only).",
        ),
    ),
    exposed(
        "usage",
        "set_advisor_config",
        (
            "Altera a configuração do Advisor. Parâmetros: projectId (omitido altera o padrão do app) e settings (mesmo formato de defaults; omitido com projectId devolve o projeto ao padrão). Devolve a configuração salva.",
            "Updates the Advisor configuration. Parameters: projectId (omitted updates the app default) and settings (same shape as defaults; omitted with projectId resets the project to defaults). Returns the saved configuration.",
        ),
        (
            "Para ligar, desligar ou ajustar o Advisor (perguntar ou automático) num projeto, ou mudar o padrão do app.",
            "To enable, disable, or tune the Advisor (ask or auto) in a project, or change the app default.",
        ),
        schema_set_advisor_config,
    ),
    exposed(
        "usage",
        "ask_advisor",
        (
            "Consulta o Advisor (parecer curto de um modelo mais forte). Sem descrever o problema: o Vokia envia o card, plano, critérios e atividade. Parâmetros: itemId (card em andamento, recomendado), question (foco opcional) e projectId (opcional para agentes). Devolve o parecer (seguir|ajustar|escalar + passos). É recomendação: pese, mas adapte se a evidência do código divergir; se discordar com um dado novo, consulte de novo. Consulte antes de começar trabalho grande, antes de declarar pronto, quando travar e antes de mudar de abordagem. Há limite de consultas por card; falha se o Advisor estiver desligado no projeto.",
            "Consults the Advisor (brief opinion from a stronger model). No need to restate the problem: Vokia sends the card, plan, criteria, and activity. Parameters: itemId (active card, recommended), question (optional focus), and projectId (optional for agents). Returns the verdict (seguir|ajustar|escalar + steps). It is advisory: weigh it, adapt if code evidence differs, and re-consult when new data changes the picture. Consult before big work, before declaring done, when stuck, or before switching approaches. Per-card consult limit applies; fails if Advisor is off in the project.",
        ),
        (
            "Para pedir orientação ao Advisor em checkpoints da tarefa.",
            "To request guidance from the Advisor at task checkpoints.",
        ),
        schema_ask_advisor,
    ),
    exposed(
        "usage",
        "get_routing_table",
        (
            "Devolve a tabela de roteamento de modelo por classe de etapa: { enabled, research, simple, standard, complex }, cada classe com { tier: \"basic\"|\"intermediate\"|\"advanced\"|null, effort: string|null }. Sem parâmetros.",
            "Returns the model routing table per stage class: { enabled, research, simple, standard, complex }, each with { tier: \"basic\"|\"intermediate\"|\"advanced\"|null, effort: string|null }. No parameters.",
        ),
        (
            "Para ver que nível de modelo e esforço cada tipo de etapa recebe (pesquisa e etapa simples usam o modelo leve; etapa grande usa o avançado).",
            "To inspect which model tier and effort each stage class uses (research and simple stages use the light tier; large stages use the advanced tier).",
        ),
        empty_object_schema,
    ),
    exposed(
        "usage",
        "set_routing_table",
        (
            "Substitui a tabela de roteamento de modelo por classe de etapa. Parâmetro: table (mesmo formato de get_routing_table; tier null mantém o modelo configurado no agente). Devolve a tabela salva.",
            "Replaces the model routing table per stage class. Parameter: table (same format as get_routing_table; null tier keeps the agent's configured model). Returns the saved table.",
        ),
        (
            "Para ajustar quanto cada tipo de etapa gasta de cota, ou desligar o roteamento com enabled=false.",
            "To adjust quota usage per stage class, or turn routing off with enabled=false.",
        ),
        schema_set_routing_table,
    ),
    exposed(
        "usage",
        "set_step_model",
        (
            "Troca o nível de modelo e o esforço de raciocínio de um agente num card até voltar ao automático. Parâmetros: projectId, itemId, agent, tier (\"basic\"|\"intermediate\"|\"advanced\") e effort (\"low\"|\"medium\"|\"high\"|\"xhigh\"|\"max\"); cada um é opcional e, com os dois omitidos ou null, a etapa volta ao roteamento automático.",
            "Overrides an agent's model tier and reasoning effort for a card until reset to automatic. Parameters: projectId, itemId, agent, tier (\"basic\"|\"intermediate\"|\"advanced\"), and effort (\"low\"|\"medium\"|\"high\"|\"xhigh\"|\"max\"); both are optional, and omitting or setting both to null restores automatic routing.",
        ),
        (
            "Para forçar um modelo mais forte ou mais barato, ou mais ou menos raciocínio, numa etapa específica, sem mexer na configuração do agente.",
            "To force a stronger or cheaper model, or more or less reasoning, for a specific stage without changing the agent config.",
        ),
        schema_set_step_model,
    ),
    exposed(
        "permissions",
        "get_execution_mode",
        (
            "Devolve o modo de execução de um projeto: manual, planejamento, auto ou bypass. Parâmetro: projectId.",
            "Returns a project's execution mode: manual, planejamento, auto, or bypass. Parameter: projectId.",
        ),
        (
            "Para saber como o projeto trata os pedidos de permissão dos agentes (perguntando, só lendo, aprovando o seguro ou aprovando tudo).",
            "To see how the project handles agent permission prompts (ask, read-only, approve safe, or approve all).",
        ),
        schema_project_id,
    ),
    exposed(
        "projects",
        "inspect_folder",
        (
            "Inspeciona uma pasta local para criar um projeto.",
            "Inspects a local folder for creating a project.",
        ),
        (
            "Para ver o que há numa pasta local antes de criar um projeto a partir dela.",
            "To inspect what is inside a local folder before creating a project from it.",
        ),
        empty_object_schema,
    ),
    exposed(
        "projects",
        "inspect_github_repo",
        (
            "Inspeciona um repositório do GitHub para criar um projeto.",
            "Inspects a GitHub repository for creating a project.",
        ),
        (
            "Para validar um repositório do GitHub antes de criar um projeto a partir dele.",
            "To validate a GitHub repository before creating a project from it.",
        ),
        empty_object_schema,
    ),
    user_only(
        "projects",
        "create_project",
        (
            "Cria um projeto.",
            "Creates a project.",
        ),
        (
            "Para criar um projeto novo, depois de inspecionar a pasta ou o repositório.",
            "To create a new project after inspecting the folder or repository.",
        ),
        empty_object_schema,
    ),
    user_only(
        "projects",
        "update_project",
        (
            "Edita um projeto.",
            "Updates a project.",
        ),
        (
            "Para alterar dados de um projeto existente (nome, cor, ícone etc.); precisa do id.",
            "To update an existing project's details (name, color, icon, etc.); requires id.",
        ),
        empty_object_schema,
    ),
    user_only(
        "projects",
        "delete_project",
        (
            "Exclui um projeto.",
            "Deletes a project.",
        ),
        (
            "Para excluir um projeto e seus dados; ação destrutiva, confirme com o usuário antes.",
            "To delete a project and its data; destructive action, confirm with the user first.",
        ),
        empty_object_schema,
    ),
    user_only(
        "projects",
        "pin_project",
        (
            "Fixa ou desafixa um projeto.",
            "Pins or unpins a project.",
        ),
        (
            "Para fixar um projeto como padrão do orquestrador ou desafixar.",
            "To pin a project as the orchestrator default or unpin it.",
        ),
        empty_object_schema,
    ),
    confirm_by_user(
        "projects",
        "clear_conversation",
        (
            "Apaga a conversa de um projeto.",
            "Clears a project's conversation.",
        ),
        (
            "Para apagar a conversa de um projeto; ação destrutiva, exige confirmação do usuário.",
            "To clear a project's conversation; destructive action, requires user confirmation.",
        ),
        empty_object_schema,
    ),
    exposed(
        "projects",
        "load_history",
        (
            "Carrega o histórico de eventos de um projeto (mensagens incluem channelId e itemId quando vinculados).",
            "Loads a project's event history (messages include channelId and itemId when linked).",
        ),
        (
            "Para ler o histórico de eventos de um projeto ao reconstruir o contexto.",
            "To read a project's event history when rebuilding context.",
        ),
        empty_object_schema,
    ),
    exposed(
        "projects",
        "load_history_page",
        (
            "Carrega uma página do histórico de um projeto filtrada por escopo (all|general|channel|thread|agent) com cursor beforeId e limit.",
            "Loads a page of a project's history filtered by scope (all|general|channel|thread|agent) with cursor beforeId and limit.",
        ),
        (
            "Para paginar mensagens antigas de um canal, thread ou DM sem perder mensagens além do limite global.",
            "To paginate older messages in a channel, thread, or DM without losing messages beyond the global cap.",
        ),
        empty_object_schema,
    ),
    exposed(
        "projects",
        "load_thread_summaries",
        (
            "Devolve o resumo de atividade das threads de um projeto (itemId, lastActivity, messageCount, exchangeCount, participants). Parâmetro: projectId.",
            "Returns the activity summary for a project's threads (itemId, lastActivity, messageCount, exchangeCount, participants). Parameter: projectId.",
        ),
        (
            "Para listar e ordenar threads recentes sem carregar o texto completo do histórico.",
            "To list and sort recent threads without loading the full message history text.",
        ),
        schema_project_id,
    ),
    user_only(
        "projects",
        "set_permission_level",
        (
            "Define o nível de permissão de um projeto.",
            "Sets a project's permission level.",
        ),
        (
            "Para mudar o nível de permissão dos agentes em um projeto; recusa se houver fluxo em andamento.",
            "To change the agent permission level in a project; rejected if a workflow is running.",
        ),
        empty_object_schema,
    ),
    exposed(
        "projects",
        "list_permission_rules",
        (
            "Lista as regras de permissão de um projeto.",
            "Lists a project's permission rules.",
        ),
        (
            "Para ver as regras de permissão já gravadas em um projeto.",
            "To view permission rules already saved in a project.",
        ),
        empty_object_schema,
    ),
    user_only(
        "projects",
        "delete_permission_rule",
        (
            "Remove uma regra de permissão de um projeto.",
            "Removes a permission rule from a project.",
        ),
        (
            "Para remover uma regra de permissão gravada; precisa da ferramenta e do comando exatos.",
            "To delete a saved permission rule; requires the exact tool and command.",
        ),
        empty_object_schema,
    ),
    exposed(
        "channels",
        "list_channels",
        (
            "Lista os canais de um projeto.",
            "Lists a project's channels.",
        ),
        (
            "Para ver os canais de um projeto e seus membros.",
            "To inspect a project's channels and their members.",
        ),
        schema_project_id,
    ),
    exposed(
        "channels",
        "create_channel",
        (
            "Cria um canal em um projeto.",
            "Creates a channel in a project.",
        ),
        (
            "Para criar um canal com pelo menos 2 agentes; o nome usa 2 a 32 letras minúsculas, números ou hífen.",
            "To create a channel with at least 2 agents; the name uses 2 to 32 lowercase letters, digits, or hyphens.",
        ),
        schema_create_channel,
    ),
    exposed(
        "channels",
        "update_channel",
        (
            "Edita o nome e os agentes de um canal.",
            "Edits a channel's name and agents.",
        ),
        (
            "Para renomear um canal ou mudar seus membros; precisa do projectId e do id do canal.",
            "To rename a channel or update its members; requires projectId and channel id.",
        ),
        schema_update_channel,
    ),
    confirm_by_user(
        "channels",
        "delete_channel",
        (
            "Exclui um canal de um projeto.",
            "Deletes a channel from a project.",
        ),
        (
            "Para excluir um canal de um projeto; ação destrutiva, exige confirmação do usuário.",
            "To delete a channel from a project; destructive action, requires user confirmation.",
        ),
        schema_delete_channel,
    ),
    exposed(
        "backlog",
        "list_backlog",
        (
            "Lista o backlog de um projeto.",
            "Lists a project's backlog.",
        ),
        (
            "Para ver todos os cards de um projeto com as colunas; use projectId de list_projects.",
            "To see all cards in a project with their columns; use projectId from list_projects.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "save_backlog_item",
        (
            "Grava um item do backlog.",
            "Saves a backlog item.",
        ),
        (
            "Para gravar um card completo já existente; prefira create_backlog_item para criar.",
            "To save an existing full card; prefer create_backlog_item to create one.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "create_backlog_item",
        (
            "Cria um card no backlog.",
            "Creates a backlog card.",
        ),
        (
            "Para criar um card no backlog de um projeto com título e descrição.",
            "To create a card in a project's backlog with title and description.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "create_request_from_proposal",
        (
            "Cria um card de origem agente a partir de uma proposta.",
            "Creates an agent-origin card from a proposal.",
        ),
        (
            "Para transformar uma proposta de um agente em card de origem agente; título repetido é recusado.",
            "To convert an agent proposal into an agent-origin card; duplicate titles are rejected.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "move_backlog_item",
        (
            "Move um item do backlog para outra coluna.",
            "Moves a backlog item to another column.",
        ),
        (
            "Para mover um card de coluna; as colunas válidas são as do quadro, e Done só o usuário conclui.",
            "To move a card across columns; valid columns are the board columns, and only the user can complete Done.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "reorder_backlog_column",
        (
            "Reordena os cards de uma coluna do backlog.",
            "Reorders the cards in a backlog column.",
        ),
        (
            "Para definir a ordem dos cards dentro de uma coluna (projectId, column, itemIds).",
            "To set card order within a column (projectId, column, itemIds).",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "set_item_priority",
        (
            "Define ou limpa a prioridade de um item do backlog.",
            "Sets or clears a backlog item's priority.",
        ),
        (
            "Para definir a prioridade de um card (projectId, itemId, priority: Baixa|Média|Alta|Urgente ou vazio para limpar).",
            "To set a card's priority (projectId, itemId, priority: Baixa|Média|Alta|Urgente or empty to clear).",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "set_item_effort",
        (
            "Define ou limpa o esforço Fibonacci de um item do backlog.",
            "Sets or clears a backlog item's Fibonacci effort.",
        ),
        (
            "Para definir o esforço de um card (projectId, itemId, effort: 1|2|3|5|8|13 ou null para limpar).",
            "To set a card's effort (projectId, itemId, effort: 1|2|3|5|8|13 or null to clear).",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "set_item_execution_style",
        (
            "Define ou limpa o modo de execução de um item do backlog (team|solo|null).",
            "Sets or clears a backlog item's execution style (team|solo|null).",
        ),
        (
            "Para escolher se o card executa com o time ('team'), de ponta a ponta por um agente ('solo') ou automático (null). Parâmetros: projectId, itemId, executionStyle.",
            "To choose whether a card runs with the team ('team'), end-to-end by one agent ('solo'), or auto (null). Parameters: projectId, itemId, executionStyle.",
        ),
        empty_object_schema,
    ),
    exposed(
        "tasks",
        "get_task_card",
        (
            "Devolve o card vivo de uma execução de card: { execution { id, startedAt, endedAt, outcome, pauseRequested, error }, phase (fila|executando|pausando|pausada|aguardando_voce|revisao|concluida|parada|falhou), title, column, criteriaDone, criteriaTotal, stages [{ id, title, who, column, state, reviewGate }], active [{ agent, itemId, state }], decisions (pedidas ao usuário na execução, com resolvedAt/answer), artifacts, milestones [{ itemId, text, at }] } ou null se o card nunca executou. Parâmetros: projectId, itemId (card ou etapa; a etapa resolve para o card pai), executionId (opcional; padrão: a mais recente).",
            "Returns the live task card for a card run: { execution { id, startedAt, endedAt, outcome, pauseRequested, error }, phase (fila|executando|pausando|pausada|aguardando_voce|revisao|concluida|parada|falhou), title, column, criteriaDone, criteriaTotal, stages [{ id, title, who, column, state, reviewGate }], active [{ agent, itemId, state }], decisions (asked of the user during the run, with resolvedAt/answer), artifacts, milestones [{ itemId, text, at }] } or null if never run. Parameters: projectId, itemId (card or stage; stage resolves to parent card), executionId (optional; default: latest).",
        ),
        (
            "Para acompanhar em que pé está a execução de um card, o que espera o usuário e o que já foi entregue.",
            "To track a card run's progress, what is waiting on the user, and what has already been delivered.",
        ),
        schema_task_card,
    ),
    exposed(
        "tasks",
        "list_task_cards",
        (
            "Lista os cards vivos de todas as execuções de um card, da mais antiga à mais recente (mesmo formato de get_task_card). Parâmetros: projectId, itemId.",
            "Lists live task cards for all runs of a card, from oldest to newest (same shape as get_task_card). Parameters: projectId, itemId.",
        ),
        (
            "Para ver o histórico de execuções de um card.",
            "To inspect the run history of a card.",
        ),
        schema_task_run,
    ),
    exposed(
        "tasks",
        "pause_task_run",
        (
            "Pede pausa na execução em andamento de um card: o turno atual termina, e a próxima etapa, delegação ou junção fica segurada até resume_task_run. Parâmetros: projectId, itemId. Devolve a execução. Falha se o card não está em andamento.",
            "Requests a pause on an active card run: the current turn finishes, and the next stage, delegation, or join is held until resume_task_run. Parameters: projectId, itemId. Returns the run. Fails if the card is not running.",
        ),
        (
            "Para segurar a execução de um card depois do passo atual, sem perder o progresso.",
            "To hold a card's execution after the current step without losing progress.",
        ),
        schema_task_run,
    ),
    exposed(
        "tasks",
        "resume_task_run",
        (
            "Retoma a execução pausada de um card, reenviando o que ficou segurado. Parâmetros: projectId, itemId. Devolve a execução.",
            "Resumes a paused card run, re-dispatching what was held. Parameters: projectId, itemId. Returns the run.",
        ),
        (
            "Para continuar um card pausado com pause_task_run.",
            "To continue a card paused with pause_task_run.",
        ),
        schema_task_run,
    ),
    exposed(
        "tasks",
        "set_stage_review_gate",
        (
            "Liga ou desliga o ponto de revisão de uma etapa de plano (id plano-<card>.<n>): ao concluir, a etapa espera o usuário aprovar (\"Aprovar\") ou pedir ajuste (\"Ajustar: <motivo>\") via answer_decision antes de liberar as próximas. Parâmetros: projectId, stageId, enabled. Devolve o card da etapa.",
            "Toggles the review gate on a plan stage (id plano-<card>.<n>): upon completion, the stage waits for the user to approve (\"Aprovar\") or request changes (\"Ajustar: <motivo>\") via answer_decision before unlocking subsequent stages. Parameters: projectId, stageId, enabled. Returns the stage card.",
        ),
        (
            "Para o usuário revisar um entregável intermediário (roteiro, layout) antes de o plano seguir.",
            "To let the user review an intermediate deliverable (script, layout) before the plan proceeds.",
        ),
        schema_stage_review_gate,
    ),
    exposed(
        "tasks",
        "list_pending_decisions",
        (
            "Lista as decisões pendentes pedidas ao usuário (sobrevivem ao reinício do app): [{ id, agent, kind, title, detail, options, projectId, itemId, channelId }]. Parâmetro opcional: projectId. Responda com answer_decision.",
            "Lists pending decisions requested from the user (survives app restarts): [{ id, agent, kind, title, detail, options, projectId, itemId, channelId }]. Optional parameter: projectId. Reply using answer_decision.",
        ),
        (
            "Para saber o que está esperando o usuário antes de responder com answer_decision.",
            "To see what is waiting for the user before replying with answer_decision.",
        ),
        schema_optional_project_id,
    ),
    exposed(
        "tasks",
        "list_item_artifacts",
        (
            "Lista os artefatos gerados durante as execuções de um card: [{ id, kind, title, summary, filePath, author, itemId, executionId, createdAt, updatedAt }]. Parâmetros: projectId, itemId, executionId (opcional).",
            "Lists artifacts produced during a card's runs: [{ id, kind, title, summary, filePath, author, itemId, executionId, createdAt, updatedAt }]. Parameters: projectId, itemId, executionId (optional).",
        ),
        (
            "Para ver o que um card já entregou (documentos, vídeos, PDFs).",
            "To inspect what a card has already delivered (documents, videos, PDFs).",
        ),
        schema_task_card,
    ),
    exposed(
        "backlog",
        "return_task",
        (
            "Devolve uma task concluída ao líder com um motivo.",
            "Returns a completed task to the leader with a reason.",
        ),
        (
            "Para devolver ao líder uma task concluída com um motivo obrigatório; o card volta a In progress.",
            "To return a completed task to the leader with a required reason; the card moves back to In progress.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "stop_task_run",
        (
            "Interrompe a execução, fila ou delegação ativa de um card.",
            "Stops an active execution, queue, or delegation for a card.",
        ),
        (
            "Para parar imediatamente uma task em andamento (projectId, itemId) e devolvê-la para Ready.",
            "To immediately stop an in-progress task (projectId, itemId) and move it back to Ready.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "save_item_plan",
        (
            "Grava o plano de um item do backlog (proposal no protocolo #plano-pronto com #lote, que é o formato recomendado; qualquer texto é aceito).",
            "Saves the plan for a backlog item (proposal in the #plano-pronto protocol with #lote recommended; any text is accepted).",
        ),
        (
            "Para gravar o plano de execução de um card.",
            "To save an execution plan for a card.",
        ),
        schema_save_item_plan,
    ),
    exposed(
        "backlog",
        "add_backlog_label",
        (
            "Adiciona um rótulo a um item do backlog.",
            "Adds a label to a backlog item.",
        ),
        (
            "Para marcar um card com um rótulo.",
            "To tag a card with a label.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "remove_backlog_label",
        (
            "Remove um rótulo de um item do backlog.",
            "Removes a label from a backlog item.",
        ),
        (
            "Para tirar um rótulo de um card.",
            "To remove a label from a card.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "link_git_ref",
        (
            "Vincula um commit, branch ou PR a um card do backlog. Parâmetros: projectId, itemId, kind (commit|branch|pr), refId, label (opcional), url (opcional). Devolve o Link criado.",
            "Links a commit, branch, or PR to a backlog card. Parameters: projectId, itemId, kind (commit|branch|pr), refId, label (optional), url (optional). Returns the created Link.",
        ),
        (
            "Para associar um commit, branch ou PR a um card sem duplicar vínculos.",
            "To associate a commit, branch, or PR with a card without creating duplicates.",
        ),
        schema_link_git_ref,
    ),
    exposed(
        "backlog",
        "unlink_git_ref",
        (
            "Remove um vínculo Git de um card do backlog. Parâmetros: projectId, itemId, linkId.",
            "Removes a Git link from a backlog card. Parameters: projectId, itemId, linkId.",
        ),
        (
            "Para desvincular um commit, branch ou PR de um card pelo linkId (ex.: commit:abc1234).",
            "To unlink a commit, branch, or PR from a card by linkId (e.g. commit:abc1234).",
        ),
        schema_unlink_git_ref,
    ),
    exposed(
        "backlog",
        "list_git_refs",
        (
            "Lista branches e commits recentes do repositório Git do projeto. Parâmetros: projectId, limit (opcional, padrão 20, máx 100).",
            "Lists recent branches and commits in the project's Git repository. Parameters: projectId, limit (optional, default 20, max 100).",
        ),
        (
            "Para consultar referências Git disponíveis no projeto antes de vincular a um card.",
            "To inspect available Git references in the project before linking to a card.",
        ),
        schema_list_git_refs,
    ),
    exposed(
        "backlog",
        "set_backlog_responsible",
        (
            "Define ou troca o agente responsável por um item do backlog.",
            "Sets or changes the responsible agent for a backlog item.",
        ),
        (
            "Para definir ou trocar o responsável de um card (projectId, itemId, agent); o agente precisa existir no elenco. Trocar um responsável já definido cabe ao Ember ou ao responsável atual; indicar o próprio responsável não faz nada.",
            "To assign or reassign a card's owner (projectId, itemId, agent); the agent must exist in the roster. Reassigning an already-set owner belongs to Ember or the current owner; passing the same owner is a no-op.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "archive_backlog_item",
        (
            "Arquiva um item do backlog.",
            "Archives a backlog item.",
        ),
        (
            "Para arquivar um card que saiu de uso sem apagá-lo.",
            "To archive an unused card without deleting it.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "restore_backlog_item",
        (
            "Restaura um item arquivado do backlog.",
            "Restores an archived backlog item.",
        ),
        (
            "Para trazer de volta um card arquivado.",
            "To bring back an archived card.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "list_archived_backlog_items",
        (
            "Lista os itens arquivados de um projeto.",
            "Lists archived items of a project.",
        ),
        (
            "Para consultar os cards arquivados de um projeto; parâmetro projectId.",
            "To query a project's archived cards; parameter projectId.",
        ),
        schema_project_id,
    ),
    confirm_by_user(
        "backlog",
        "delete_backlog_item",
        (
            "Exclui um item do backlog.",
            "Deletes a backlog item.",
        ),
        (
            "Para excluir um card definitivamente; ação destrutiva, exige confirmação do usuário.",
            "To permanently delete a card; destructive action, requires user confirmation.",
        ),
        empty_object_schema,
    ),
    exposed(
        "backlog",
        "list_sprints",
        (
            "Lista as sprints/milestones de um projeto com totalItems e doneItems.",
            "Lists a project's sprints/milestones with totalItems and doneItems.",
        ),
        (
            "Para consultar as sprints planejadas, ativa e encerradas de um projeto; parâmetro projectId.",
            "To inspect planned, active, and closed sprints in a project; parameter projectId.",
        ),
        schema_project_id,
    ),
    exposed(
        "backlog",
        "create_sprint",
        (
            "Cria uma sprint/milestone no projeto. Parâmetros: projectId, name (1..120), goal (opcional), startsAt/endsAt (epoch ms opcionais), status (planejada|ativa|encerrada, padrão planejada).",
            "Creates a sprint/milestone in the project. Parameters: projectId, name (1..120), goal (optional), startsAt/endsAt (optional epoch ms), status (planejada|ativa|encerrada, default planejada).",
        ),
        (
            "Para criar uma sprint ou milestone no projeto; apenas uma sprint pode ficar ativa por projeto.",
            "To create a sprint or milestone in the project; only one sprint can be active per project.",
        ),
        schema_create_sprint,
    ),
    exposed(
        "backlog",
        "update_sprint",
        (
            "Atualiza uma sprint/milestone existente. Parâmetros: projectId, id, e campos opcionais name, goal, startsAt, endsAt, status.",
            "Updates an existing sprint/milestone. Parameters: projectId, id, and optional fields name, goal, startsAt, endsAt, status.",
        ),
        (
            "Para renomear, ajustar período/objetivo ou ativar uma sprint.",
            "To rename, adjust dates/goal, or activate a sprint.",
        ),
        schema_update_sprint,
    ),
    exposed(
        "backlog",
        "close_sprint",
        (
            "Encerra uma sprint/milestone e opcionalmente migra cards pendentes. Parâmetros: projectId, id, movePendingToSprintId (opcional).",
            "Closes a sprint/milestone and optionally migrates pending cards. Parameters: projectId, id, movePendingToSprintId (optional).",
        ),
        (
            "Para encerrar uma sprint; se movePendingToSprintId for informado, move os cards top-level não concluídos e não arquivados para outra sprint não encerrada.",
            "To close a sprint; when movePendingToSprintId is provided, moves incomplete, unarchived top-level cards to another non-closed sprint.",
        ),
        schema_close_sprint,
    ),
    confirm_by_user(
        "backlog",
        "delete_sprint",
        (
            "Exclui uma sprint/milestone e desvincula seus cards. Parâmetros: projectId, id.",
            "Deletes a sprint/milestone and unlinks its cards. Parameters: projectId, id.",
        ),
        (
            "Para excluir uma sprint do projeto limpando sprintId dos cards vinculados; exige confirmação do usuário.",
            "To delete a project sprint while clearing sprintId from linked cards; requires user confirmation.",
        ),
        schema_delete_sprint,
    ),
    exposed(
        "backlog",
        "set_item_sprint",
        (
            "Vincula ou desvincula um card do backlog a uma sprint. Parâmetros: projectId, itemId, sprintId (vazio ou null desvincula).",
            "Links or unlinks a backlog card to a sprint. Parameters: projectId, itemId, sprintId (empty or null unlinks).",
        ),
        (
            "Para associar um card a uma sprint planejada/ativa ou removê-lo da sprint.",
            "To assign a card to a planned/active sprint or remove it from a sprint.",
        ),
        schema_set_item_sprint,
    ),
    exposed(
        "artifacts",
        "list_artifact_kinds",
        (
            "Lista os tipos de artefato livre com rótulo, descrição e template Markdown.",
            "Lists free-form artifact kinds with label, description, and Markdown template.",
        ),
        (
            "Para descobrir os tipos válidos e o template de cada um antes de criar um artefato.",
            "To discover valid artifact kinds and their templates before creating an artifact.",
        ),
        empty_object_schema,
    ),
    exposed(
        "artifacts",
        "list_artifacts",
        (
            "Lista os artefatos de um projeto (planos, documentos e arquivos). Parâmetro: projectId. Devolve id, kind, title, summary, filePath, tags, author, itemId e updatedAt.",
            "Lists a project's artifacts (plans, documents, and files). Parameter: projectId. Returns id, kind, title, summary, filePath, tags, author, itemId, and updatedAt.",
        ),
        (
            "Para ver tudo o que existe de artefato num projeto, sem o corpo; leia um deles com get_artifact.",
            "To see all artifacts in a project without their body; read a specific one with get_artifact.",
        ),
        schema_project_id,
    ),
    exposed(
        "artifacts",
        "get_artifact",
        (
            "Lê um artefato por id. Parâmetros: projectId, id. Devolve o plano com critérios (id plano-*) ou o documento/arquivo com filePath e corpo em Markdown.",
            "Reads an artifact by id. Parameters: projectId, id. Returns a plan with criteria (id plano-*) or a document/file with filePath and Markdown body.",
        ),
        (
            "Para ler o conteúdo completo de um artefato antes de editá-lo ou de usá-lo como contexto.",
            "To read the full contents of an artifact before editing or using it as context.",
        ),
        schema_artifact_ref,
    ),
    exposed(
        "artifacts",
        "create_artifact",
        (
            "Cria um artefato livre. kind: documento|especificacao|checklist|arquitetura|decisao|arquivo; body em Markdown; filePath para referenciar qualquer arquivo local (obrigatório em kind='arquivo'). Devolve o artefato com id <kind>-<n>.",
            "Creates a free-form artifact. kind: documento|especificacao|checklist|arquitetura|decisao|arquivo; body in Markdown; filePath to reference any local file (required when kind='arquivo'). Returns the artifact with id <kind>-<n>.",
        ),
        (
            "Para registrar uma especificação, decisão, checklist, arquitetura, documento ou arquivo gerado (vídeo, imagem, áudio, PDF, etc.) como artefato do projeto.",
            "To record a specification, decision, checklist, architecture, document, or generated file (video, image, audio, PDF, etc.) as a project artifact.",
        ),
        schema_artifact_create,
    ),
    exposed(
        "artifacts",
        "update_artifact",
        (
            "Edita título, resumo, corpo, filePath ou tags de um artefato livre. Parâmetros: projectId, id e ao menos um campo; expectedUpdatedAt recusa a gravação se outro alterou antes. Planos (plano-*) são só leitura.",
            "Edits title, summary, body, filePath, or tags of a free-form artifact. Parameters: projectId, id, and at least one field; expectedUpdatedAt rejects the write if modified concurrently. Plans (plano-*) are read-only.",
        ),
        (
            "Para corrigir ou completar um artefato existente; leia antes com get_artifact e envie expectedUpdatedAt para não sobrescrever uma edição alheia.",
            "To fix or extend an existing artifact; read it first with get_artifact and pass expectedUpdatedAt to avoid overwriting concurrent edits.",
        ),
        schema_artifact_update,
    ),
    confirm_by_user(
        "artifacts",
        "delete_artifact",
        (
            "Exclui um artefato livre ou um plano. Parâmetros: projectId, id. Plano (plano-*) é excluído com cascade: apaga também as etapas (cards plano-*.n) e os vínculos do card com o plano.",
            "Deletes a free-form artifact or a plan. Parameters: projectId, id. A plan (plano-*) is cascade-deleted along with its stages (cards plano-*.n) and card-plan links.",
        ),
        (
            "Para remover um artefato ou plano que não serve mais; ação destrutiva e irreversível, exige confirmação do usuário.",
            "To remove an artifact or plan that is no longer needed; destructive and irreversible action, requires user confirmation.",
        ),
        schema_artifact_ref,
    ),
    exposed(
        "artifacts",
        "set_artifact_check",
        (
            "Marca ou desmarca um item de checklist do corpo de um artefato. Parâmetros: projectId, id, index (0 é o primeiro \"- [ ]\" fora de blocos de código), done. Devolve o artefato.",
            "Checks or unchecks a checklist item in an artifact body. Parameters: projectId, id, index (0 is the first \"- [ ]\" outside code blocks), done. Returns the artifact.",
        ),
        (
            "Para acompanhar a entrega de um checklist item a item sem reescrever o corpo inteiro.",
            "To track checklist completion item by item without rewriting the whole body.",
        ),
        schema_artifact_check,
    ),
    exposed(
        "artifacts",
        "set_artifact_criterion",
        (
            "Marca ou desmarca um critério de aceite de um plano. Parâmetros: projectId, artifactId, criterionId, done.",
            "Checks or unchecks an acceptance criterion of a plan. Parameters: projectId, artifactId, criterionId, done.",
        ),
        (
            "Para marcar um critério de aceite de um plano (artefato plano-*) como cumprido ou pendente.",
            "To mark a plan acceptance criterion (artifact plano-*) as done or pending.",
        ),
        schema_set_artifact_criterion,
    ),
    exposed(
        "artifacts",
        "update_item_plan",
        (
            "Reescreve o texto de um plano proposto ou aceito (protocolo #plano-pronto, #lote, #roteiro...). Parâmetros: projectId, itemId, proposal e expectedUpdatedAt opcional. Mantém os critérios já marcados e, no plano aceito, atualiza, cria ou arquiva as etapas. Devolve o plano.",
            "Rewrites the text of a proposed or accepted plan (#plano-pronto, #lote, #roteiro... protocol). Parameters: projectId, itemId, proposal, and optional expectedUpdatedAt. Preserves already-checked criteria and, on accepted plans, updates, creates, or archives stages. Returns the plan.",
        ),
        (
            "Para corrigir um plano sem refazê-lo: leia antes com get_artifact (id plano-<card>), envie o texto completo e o updatedAt lido em expectedUpdatedAt. Recusa remover etapa já iniciada.",
            "To revise a plan without starting over: read it first with get_artifact (id plano-<card>), send the full text and the read updatedAt as expectedUpdatedAt. Refuses removing stages already started.",
        ),
        schema_update_item_plan,
    ),
    exposed(
        "artifacts",
        "import_plan",
        (
            "Importa um plano pronto no protocolo do Vokia como um card novo com plano proposto. Parâmetros: projectId, title, proposal (qualquer texto; com #lote vira etapas) e author opcional. Devolve o card criado.",
            "Imports a ready plan in Vokia's protocol as a new card with a proposed plan. Parameters: projectId, title, proposal (any text; with #lote creates stages), and optional author. Returns the created card.",
        ),
        (
            "Para trazer para o Vokia um plano já escrito (por exemplo, exportado de outro projeto). Texto livre é aceito como está; para ganhar etapas, escreva no protocolo do Vokia.",
            "To bring an existing plan into Vokia (e.g. exported from another project). Free text is accepted as-is; to generate stages, format it with Vokia's protocol.",
        ),
        schema_import_plan,
    ),
    ui_only(
        "artifacts",
        "save_plan_markdown",
        (
            "Salva o plano em Markdown num arquivo escolhido pelo usuário.",
            "Saves the plan as Markdown to a user-chosen file.",
        ),
    ),
    ui_only(
        "artifacts",
        "pick_plan_file",
        (
            "Abre o seletor de arquivo para importar um plano em Markdown ou texto.",
            "Opens the file picker to import a plan in Markdown or plain text.",
        ),
    ),
    ui_only(
        "artifacts",
        "pick_artifact_file",
        (
            "Abre o seletor de arquivo para vincular um arquivo local a um artefato.",
            "Opens the file picker to link a local file to an artifact.",
        ),
    ),
    ui_only(
        "artifacts",
        "open_artifact_file",
        (
            "Abre o arquivo local referenciado por um artefato no aplicativo padrão do sistema.",
            "Opens the local file referenced by an artifact in the system default application.",
        ),
    ),
    ui_only(
        "artifacts",
        "reveal_artifact_file",
        (
            "Mostra o arquivo local referenciado por um artefato no gerenciador de arquivos.",
            "Reveals the local file referenced by an artifact in the file manager.",
        ),
    ),
    ui_only(
        "attachments",
        "pick_attachment_files",
        (
            "Abre o seletor de arquivos para anexos.",
            "Opens the file picker for attachments.",
        ),
    ),
    exposed(
        "attachments",
        "save_attachment_files",
        (
            "Salva arquivos locais como anexos de um projeto.",
            "Saves local files as project attachments.",
        ),
        (
            "Para anexar arquivos locais a um projeto a partir de caminhos no disco.",
            "To attach local files to a project from disk paths.",
        ),
        empty_object_schema,
    ),
    ui_only(
        "attachments",
        "save_attachment_bytes",
        (
            "Salva anexo enviado como bytes pela interface.",
            "Saves an attachment uploaded as bytes from the UI.",
        ),
    ),
    exposed(
        "attachments",
        "discard_attachment",
        (
            "Descarta um anexo de um projeto.",
            "Discards a project attachment.",
        ),
        (
            "Para remover um anexo que não será enviado.",
            "To remove an attachment that will not be sent.",
        ),
        empty_object_schema,
    ),
    exposed(
        "attachments",
        "read_attachment_preview",
        (
            "Lê uma imagem da pasta de anexos do Vokia e devolve como data URL (base64). Parâmetro: path.",
            "Reads an image from Vokia's attachments folder and returns it as a data URL (base64). Parameter: path.",
        ),
        (
            "Para carregar a miniatura de uma imagem anexada validando que o caminho pertence à pasta de anexos.",
            "To load an attached image thumbnail while validating the path belongs to the attachments folder.",
        ),
        schema_read_attachment_preview,
    ),
    exposed(
        "agents",
        "list_agents",
        (
            "Lista o elenco de agentes.",
            "Lists the agent roster.",
        ),
        (
            "Para ver o elenco completo de agentes com papel, título, descrição, provedor, modelo, cor do chat, pastas extras e modo de notificação.",
            "To view the full agent roster with role, title, description, provider, model, chat color, extra dirs, and notification mode.",
        ),
        empty_object_schema,
    ),
    exposed(
        "agents",
        "available_providers",
        (
            "Lista os provedores instalados na máquina.",
            "Lists providers installed on the machine.",
        ),
        (
            "Para saber quais provedores têm a CLI instalada na máquina antes de configurar um agente.",
            "To check which providers have their CLI installed locally before configuring an agent.",
        ),
        empty_object_schema,
    ),
    user_only(
        "agents",
        "create_agent",
        (
            "Cria um agente.",
            "Creates an agent.",
        ),
        (
            "Para criar um agente novo (draft aceita cli, model, modelTier, reasoningEffort, followDefaultLlm, fallback, title, description, chatColor, extraDirs, notificationMode, backupMode); o papel precisa existir (veja role_list) e o provedor, estar configurado.",
            "To create a new agent (draft accepts cli, model, modelTier, reasoningEffort, followDefaultLlm, fallback, title, description, chatColor, extraDirs, notificationMode, backupMode); the role must exist (see role_list) and the provider must be configured.",
        ),
        schema_draft,
    ),
    user_only(
        "agents",
        "update_agent",
        (
            "Edita um agente.",
            "Updates an agent.",
        ),
        (
            "Para alterar nome, papel, provedor, modelo, esforço de raciocínio (reasoningEffort), title, description, chatColor, extraDirs, notificationMode ou backupMode de um agente existente.",
            "To update name, role, provider, model, reasoningEffort, title, description, chatColor, extraDirs, notificationMode, or backupMode of an existing agent.",
        ),
        schema_id_draft,
    ),
    user_only(
        "agents",
        "delete_agent",
        (
            "Exclui um agente.",
            "Deletes an agent.",
        ),
        (
            "Para excluir um agente; os cards dele passam ao Ember. Confirme com o usuário.",
            "To delete an agent; its cards transfer to Ember. Confirm with the user.",
        ),
        schema_id,
    ),
    user_only(
        "agents",
        "set_agent_instructions",
        (
            "Define as instruções de um agente.",
            "Sets an agent's instructions.",
        ),
        (
            "Para trocar as instruções extras de um agente; a sessão dele é reiniciada.",
            "To update an agent's extra instructions; resets its session.",
        ),
        schema_set_agent_instructions,
    ),
    exposed(
        "agents",
        "list_temporary_overrides",
        (
            "Lista as trocas temporárias de LLM.",
            "Lists temporary LLM overrides.",
        ),
        (
            "Para ver as trocas temporárias de LLM em vigor.",
            "To inspect active temporary LLM overrides.",
        ),
        empty_object_schema,
    ),
    exposed(
        "agents",
        "set_temporary_override",
        (
            "Aplica uma troca temporária de LLM a um agente.",
            "Applies a temporary LLM override to an agent.",
        ),
        (
            "Para forçar um agente a usar outro provedor ou modelo por um tempo, por exemplo ao bater limite de uso.",
            "To temporarily switch an agent to another provider or model, for instance when hitting a usage limit.",
        ),
        schema_set_temporary_override,
    ),
    exposed(
        "agents",
        "clear_temporary_override",
        (
            "Remove a troca temporária de LLM de um agente.",
            "Clears an agent's temporary LLM override.",
        ),
        (
            "Para devolver um agente ao provedor e modelo originais.",
            "To restore an agent to its original provider and model.",
        ),
        schema_agent,
    ),
    exposed(
        "agents",
        "clear_all_temporary_overrides",
        (
            "Remove todas as trocas temporárias de LLM.",
            "Clears all temporary LLM overrides.",
        ),
        (
            "Para desfazer todas as trocas temporárias de LLM de uma vez.",
            "To clear all temporary LLM overrides at once.",
        ),
        empty_object_schema,
    ),
    user_only(
        "agents",
        "update_builtin_llm",
        (
            "Atualiza o LLM de um agente embutido. Parâmetros: agent (\"ember\"|\"advisor\"), cli, modelTier, model, reasoningEffort, fallback, followDefaultLlm (true segue o provedor principal).",
            "Updates the LLM of a built-in agent. Parameters: agent (\"ember\"|\"advisor\"), cli, modelTier, model, reasoningEffort, fallback, followDefaultLlm (true follows the primary provider).",
        ),
        (
            "Para mudar o LLM do Ember ou do Advisor e a lista de fallback; o Ember exige provedor com ferramentas.",
            "To change Ember's or Advisor's LLM and fallback list; Ember requires a provider with tools.",
        ),
        schema_update_builtin_llm,
    ),
    exposed(
        "roles",
        "role_list",
        (
            "Lista os papéis.",
            "Lists all roles.",
        ),
        (
            "Para ver os papéis disponíveis antes de criar ou editar um agente.",
            "To inspect available roles before creating or editing an agent.",
        ),
        empty_object_schema,
    ),
    exposed(
        "roles",
        "role_create",
        (
            "Cria um papel.",
            "Creates a role.",
        ),
        (
            "Para criar um papel novo com nome, descrição e instruções.",
            "To create a new role with name, description, and instructions.",
        ),
        schema_role_create,
    ),
    exposed(
        "roles",
        "role_update",
        (
            "Edita um papel.",
            "Updates a role.",
        ),
        (
            "Para editar um papel existente; precisa do id.",
            "To edit an existing role; requires id.",
        ),
        schema_id_edit,
    ),
    user_only(
        "roles",
        "role_delete",
        (
            "Exclui um papel.",
            "Deletes a role.",
        ),
        (
            "Para excluir um papel; recusado se algum agente ainda o usa.",
            "To delete a role; rejected if any agent still uses it.",
        ),
        schema_id,
    ),
    exposed(
        "orchestration",
        "get_orchestration",
        (
            "Devolve a orquestração (camadas, times e posições).",
            "Returns the orchestration (layers, teams, and placements).",
        ),
        (
            "Para ler camadas, times, líderes e posições da orquestração antes de alterá-la.",
            "To read orchestration layers, teams, leaders, and placements before editing them.",
        ),
        empty_object_schema,
    ),
    exposed(
        "orchestration",
        "save_layer",
        (
            "Grava uma camada da orquestração.",
            "Saves an orchestration layer.",
        ),
        (
            "Para criar ou editar uma camada da orquestração.",
            "To create or edit an orchestration layer.",
        ),
        schema_draft,
    ),
    user_only(
        "orchestration",
        "delete_layer",
        (
            "Exclui uma camada da orquestração.",
            "Deletes an orchestration layer.",
        ),
        (
            "Para excluir uma camada da orquestração.",
            "To delete an orchestration layer.",
        ),
        schema_id,
    ),
    exposed(
        "orchestration",
        "reorder_layers",
        (
            "Reordena as camadas da orquestração.",
            "Reorders orchestration layers.",
        ),
        (
            "Para mudar a ordem das camadas; passe todos os ids na nova ordem.",
            "To change layer order; pass all layer ids in the new order.",
        ),
        schema_reorder_layers,
    ),
    exposed(
        "orchestration",
        "save_team",
        (
            "Grava um time da orquestração.",
            "Saves an orchestration team.",
        ),
        (
            "Para criar ou editar um time, com líder opcional que precisa estar no elenco.",
            "To create or edit a team, with an optional leader that must be in the roster.",
        ),
        schema_save_team,
    ),
    user_only(
        "orchestration",
        "delete_team",
        (
            "Exclui um time da orquestração.",
            "Deletes an orchestration team.",
        ),
        (
            "Para excluir um time; os cards dos agentes dele passam ao Ember.",
            "To delete a team; its agents' cards transfer to Ember.",
        ),
        schema_id,
    ),
    exposed(
        "orchestration",
        "place_agent",
        (
            "Posiciona um agente na orquestração.",
            "Places an agent in the orchestration.",
        ),
        (
            "Para posicionar um agente em uma camada ou time da orquestração.",
            "To place an agent in an orchestration layer or team.",
        ),
        schema_draft,
    ),
    exposed(
        "orchestration",
        "unplace_agent",
        (
            "Remove a posição de um agente na orquestração.",
            "Removes an agent's placement from the orchestration.",
        ),
        (
            "Para tirar um agente da orquestração sem excluí-lo.",
            "To unplace an agent from the orchestration without deleting it.",
        ),
        schema_unplace_agent,
    ),
    exposed(
        "orchestration",
        "save_team_flow",
        (
            "Grava o fluxo de um time.",
            "Saves a team's flow.",
        ),
        (
            "Para gravar de uma vez a estrutura do fluxo de um time (agentes, gateways e ligações); fluxo inválido volta com a lista de problemas.",
            "To save a team's flow graph (agents, gateways, and edges) in one call; an invalid flow returns a list of issues.",
        ),
        schema_save_team_flow,
    ),
    exposed(
        "orchestration",
        "set_final_validation",
        (
            "Define o modo de validação final de um time.",
            "Sets a team's final validation mode.",
        ),
        (
            "Para definir como o time faz a validação final de uma task.",
            "To configure how a team performs final task validation.",
        ),
        schema_set_final_validation,
    ),
    exposed(
        "orchestration",
        "set_judge_full_flow",
        (
            "Liga ou desliga o julgamento de fluxo do líder de um time (args: teamId, enabled). Ligado, o líder escreve #fluxo completo|motivo ou #fluxo reduzido|motivo antes de delegar uma task nova, e o reduzido pula a camada de Revisão.",
            "Toggles flow judgement for a team leader (args: teamId, enabled). When enabled, the leader writes #fluxo completo|reason or #fluxo reduzido|reason before delegating a new task, and reduced skips the Review layer.",
        ),
        (
            "Para deixar o líder do time escolher entre o fluxo completo e o reduzido em cada task.",
            "To let the team leader choose between the full and reduced flow per task.",
        ),
        schema_set_judge_full_flow,
    ),
    exposed(
        "orchestration",
        "save_orchestration_settings",
        (
            "Grava as configurações da orquestração.",
            "Saves orchestration settings.",
        ),
        (
            "Para gravar os limites e opções gerais da orquestração.",
            "To save general orchestration limits and options.",
        ),
        schema_save_orchestration_settings,
    ),
    exposed(
        "orchestration",
        "list_agent_activity",
        (
            "Lista as execuções em andamento por agente.",
            "Lists active runs per agent.",
        ),
        (
            "Para ver o que cada agente está executando agora em todos os projetos.",
            "To inspect what each agent is currently running across all projects.",
        ),
        empty_object_schema,
    ),
    exposed(
        "orchestration",
        "queue_metrics",
        (
            "Devolve métricas em tempo real de instâncias ativas, filas por agente e delegações aguardando vaga/worktree/pausa.",
            "Returns real-time metrics for active instances, per-agent queues, and delegations waiting on slots/worktrees/pauses.",
        ),
        (
            "Para diagnosticar gargalos, tempos de espera (waitMs) e filas da orquestração.",
            "To diagnose orchestration bottlenecks, wait times (waitMs), and queues.",
        ),
        empty_object_schema,
    ),
    exposed(
        "orchestration",
        "list_agent_copies",
        (
            "Lista as réplicas de agentes em execução em um projeto.",
            "Lists running agent replicas in a project.",
        ),
        (
            "Para ver as réplicas de agentes em execução em um projeto e os cards delas.",
            "To see running agent replicas in a project and their cards.",
        ),
        schema_project_id,
    ),
    exposed(
        "orchestration",
        "list_orch_events",
        (
            "Lista os eventos append-only da orquestração de um projeto (filtráveis por itemId, beforeId e limit).",
            "Lists append-only orchestration events for a project (filterable by itemId, beforeId, and limit).",
        ),
        (
            "Para auditar transições de fluxo, decisões e encerramentos registrados no banco.",
            "To audit flow transitions, decisions, and completions recorded in the database.",
        ),
        schema_project_id,
    ),
    exposed(
        "orchestration",
        "list_turn_checkpoints",
        (
            "Lista os checkpoints Git ocultos (refs/vokia/<card>/<turno>) gravados no repositório do projeto.",
            "Lists hidden Git checkpoints (refs/vokia/<card>/<turn>) saved in the project repository.",
        ),
        (
            "Para inspecionar pontos de restauração gravados antes de turnos dos agentes.",
            "To inspect restore points saved before agent turns.",
        ),
        schema_project_id,
    ),
    exposed(
        "orchestration",
        "create_turn_checkpoint",
        (
            "Grava um checkpoint Git oculto (refs/vokia/<card>/<turno>) com o estado atual do working tree sem alterar HEAD.",
            "Records a hidden Git checkpoint (refs/vokia/<card>/<turn>) with the current working tree state without moving HEAD.",
        ),
        (
            "Para criar um ponto de restauração antes de mudanças arriscadas em um card.",
            "To create a restore point before risky changes on a card.",
        ),
        empty_object_schema,
    ),
    confirm_by_user(
        "orchestration",
        "restore_turn_checkpoint",
        (
            "Restaura o working tree do projeto para um checkpoint refs/vokia/... (salva backup antes); exige confirmação do usuário.",
            "Restores the project working tree to a refs/vokia/... checkpoint (saves a backup first); requires user confirmation.",
        ),
        (
            "Para desfazer mudanças de um turno voltando ao checkpoint salvo.",
            "To revert a turn's changes back to a saved checkpoint.",
        ),
        empty_object_schema,
    ),
    exposed(
        "orchestration",
        "get_turn_plan",
        (
            "Devolve o plano vivo de etapas do turno atual (ou mais recente) de um agente. Parâmetros: agent (obrigatório), projectId (opcional), cardId (opcional).",
            "Returns the live step plan for an agent's current (or latest) turn. Parameters: agent (required), projectId (optional), cardId (optional).",
        ),
        (
            "Para consultar o checklist de etapas em execução de um agente ou o último plano registrado para um card.",
            "To inspect an agent's active step checklist or the latest plan recorded for a card.",
        ),
        schema_get_turn_plan,
    ),
    exposed(
        "providers",
        "list_providers",
        (
            "Lista os provedores configurados.",
            "Lists configured providers.",
        ),
        (
            "Para ver os provedores configurados, capacidades de esforço, instalação e estado de conexão de cada um.",
            "To view configured providers, effort capabilities, installation, and connection state.",
        ),
        empty_object_schema,
    ),
    exposed(
        "providers",
        "check_provider_status",
        (
            "Verifica instalação e autenticação de provedores.",
            "Checks provider installation and authentication.",
        ),
        (
            "Para consultar o estado de conexão (connected, signed-out, missing, error) de todos os provedores ou de um id específico.",
            "To check the connection state (connected, signed-out, missing, error) of all providers or a specific id.",
        ),
        schema_optional_id,
    ),
    exposed(
        "providers",
        "get_active_llm",
        (
            "Lê o LLM ativo global.",
            "Reads the global active LLM.",
        ),
        (
            "Para consultar o provedor, modelo, tier e reasoningEffort ativos globalmente.",
            "To query the globally active provider, model, tier, and reasoningEffort.",
        ),
        empty_object_schema,
    ),
    user_only(
        "providers",
        "set_active_llm",
        (
            "Define o LLM ativo global.",
            "Sets the global active LLM.",
        ),
        (
            "Para alterar provedor (cli), modelo, modelTier e reasoningEffort ativos globalmente.",
            "To change the globally active provider (cli), model, modelTier, and reasoningEffort.",
        ),
        schema_set_active_llm,
    ),
    user_only(
        "providers",
        "set_provider_enabled",
        (
            "Ativa ou desativa um provedor.",
            "Enables or disables a provider.",
        ),
        (
            "Para habilitar ou desabilitar um provedor sem removê-lo do catálogo.",
            "To enable or disable a provider without removing it from the catalog.",
        ),
        schema_set_provider_enabled,
    ),
    user_only(
        "providers",
        "save_provider",
        (
            "Grava a configuração de um provedor.",
            "Saves a provider configuration.",
        ),
        (
            "Para criar ou atualizar a configuração de um provedor; o id usa letras, números, hífen ou sublinhado.",
            "To create or update a provider configuration; id uses letters, digits, hyphens, or underscores.",
        ),
        schema_save_provider,
    ),
    user_only(
        "providers",
        "delete_provider",
        (
            "Remove um provedor.",
            "Removes a provider.",
        ),
        (
            "Para remover um provedor; recusado quando estiver em uso por agentes.",
            "To remove a provider; rejected when in use by agents.",
        ),
        schema_id,
    ),
    exposed(
        "providers",
        "discover_provider_models",
        (
            "Descobre os modelos disponíveis de um provedor.",
            "Discovers available models for a provider.",
        ),
        (
            "Para descobrir os modelos de um provedor antes de escolher um modelo para um agente.",
            "To discover a provider's models before choosing one for an agent.",
        ),
        schema_id,
    ),
    user_only(
        "providers",
        "inspect_cli",
        (
            "Inspeciona uma CLI e devolve seu texto de ajuda.",
            "Inspects a CLI and returns its help output.",
        ),
        (
            "Para ler o --help de uma CLI nova antes de configurá-la como provedor.",
            "To read --help from a new CLI before configuring it as a provider.",
        ),
        schema_inspect_cli,
    ),
    exposed(
        "providers",
        "build_setup_prompt",
        (
            "Monta o prompt para configurar uma CLI como provedor.",
            "Builds the prompt to configure a CLI as a provider.",
        ),
        (
            "Para montar o prompt que pede a um agente o JSON de configuração de uma CLI.",
            "To build the prompt asking an agent for a CLI configuration JSON.",
        ),
        empty_object_schema,
    ),
    user_only(
        "providers",
        "test_provider_config",
        (
            "Testa a configuração de um provedor.",
            "Tests a provider configuration.",
        ),
        (
            "Para testar uma configuração de provedor com uma chamada real antes de salvá-la.",
            "To test a provider configuration with a real call before saving it.",
        ),
        schema_test_provider_config,
    ),
    user_only(
        "providers",
        "auto_configure_provider",
        (
            "Configura um provedor automaticamente com um agente.",
            "Automatically configures a provider using an agent.",
        ),
        (
            "Para gerar a configuração de um provedor automaticamente a partir da ajuda da CLI.",
            "To automatically generate a provider configuration from the CLI's help text.",
        ),
        empty_object_schema,
    ),
    user_only(
        "providers",
        "start_provider_login",
        (
            "Inicia o fluxo de autenticação nativo de um provedor (browser, device-code, paste-code, api-key, free-no-login). Parâmetros: id, flowId (opcional), apiKey (opcional).",
            "Starts a provider's native auth flow (browser, device-code, paste-code, api-key, free-no-login). Parameters: id, flowId (optional), apiKey (optional).",
        ),
        (
            "Para iniciar login assistido ou salvar chave API de um provedor.",
            "To start guided login or save an API key for a provider.",
        ),
        empty_object_schema,
    ),
    exposed(
        "providers",
        "get_provider_login_state",
        (
            "Consulta o estado atual do fluxo de login assistido de um provedor (fase, URL, código curto). Parâmetro: id.",
            "Queries the current state of a provider's guided login flow (phase, URL, short code). Parameter: id.",
        ),
        (
            "Para acompanhar o progresso de login em navegador ou device-code.",
            "To track browser or device-code login progress.",
        ),
        schema_id,
    ),
    user_only(
        "providers",
        "submit_provider_login_code",
        (
            "Envia o código de autenticação via stdin ao processo de login do provedor sem registrar em logs. Parâmetros: id, code.",
            "Sends the auth code via stdin to the provider login process without logging it. Parameters: id, code.",
        ),
        (
            "Para concluir fluxo paste-code.",
            "To complete a paste-code login flow.",
        ),
        empty_object_schema,
    ),
    user_only(
        "providers",
        "cancel_provider_login",
        (
            "Cancela um login em andamento e encerra o processo auxiliar da CLI. Parâmetro: id.",
            "Cancels an in-progress login and stops the helper CLI process. Parameter: id.",
        ),
        (
            "Para interromper autenticação em progresso.",
            "To abort authentication in progress.",
        ),
        schema_id,
    ),
    user_only(
        "providers",
        "logout_provider",
        (
            "Desconecta um provedor executando o comando oficial de logout e limpando chaves salvas. Parâmetro: id.",
            "Signs out a provider by running its official logout command and clearing saved keys. Parameter: id.",
        ),
        (
            "Para encerrar a sessão de um provedor.",
            "To end a provider session.",
        ),
        schema_id,
    ),
    exposed(
        "providers",
        "list_provider_env",
        (
            "Lista variáveis de ambiente configuradas de um provedor sem expor valores sensíveis (retorna stored: true). Parâmetro: id.",
            "Lists configured environment variables of a provider without exposing secret values (returns stored: true). Parameter: id.",
        ),
        (
            "Para inspecionar variáveis e gateways configurados de um provedor.",
            "To inspect configured environment variables and gateways of a provider.",
        ),
        schema_id,
    ),
    user_only(
        "providers",
        "set_provider_env",
        (
            "Configura variável de ambiente ou gateway opcional de um provedor (bloqueia nomes reservados e protege sensíveis no cofre do SO). Parâmetros: id, key, value, sensitive.",
            "Configures an environment variable or optional gateway for a provider (blocks reserved names and stores sensitive values in the OS vault). Parameters: id, key, value, sensitive.",
        ),
        (
            "Para configurar BASE_URL, gateway ou chave opcional de um provedor.",
            "To configure BASE_URL, a gateway, or an optional key for a provider.",
        ),
        empty_object_schema,
    ),
    user_only(
        "providers",
        "delete_provider_env",
        (
            "Remove uma variável de ambiente configurada de um provedor. Parâmetros: id, key.",
            "Removes a configured environment variable from a provider. Parameters: id, key.",
        ),
        (
            "Para remover variável de ambiente ou gateway de um provedor.",
            "To remove an environment variable or gateway from a provider.",
        ),
        empty_object_schema,
    ),
    exposed(
        "settings",
        "db_problem",
        (
            "Problema detectado ao abrir o banco, se houver.",
            "Problem detected when opening the database, if any.",
        ),
        (
            "Para diagnosticar falha ao abrir o banco: devolve o problema, ou nada se estiver tudo certo.",
            "To diagnose database startup failure: returns the problem, or null if healthy.",
        ),
        empty_object_schema,
    ),
    user_only(
        "settings",
        "erase_all_data",
        (
            "Apaga todos os dados; exige { \"confirm\": true }.",
            "Erases all data; requires { \"confirm\": true }.",
        ),
        (
            "Para apagar todos os dados do Vokia; ação irreversível que só roda com confirm true, e só depois de o usuário pedir.",
            "To erase all Vokia data; irreversible action that only runs with confirm true, and only after the user asks.",
        ),
        schema_erase_all_data,
    ),
    exposed(
        "settings",
        "get_settings",
        (
            "Devolve as configurações gravadas (inclui continuationEnabled e continuationMaxCount).",
            "Returns saved settings (including continuationEnabled and continuationMaxCount).",
        ),
        (
            "Para ler as configurações gravadas antes de alterar alguma (incluindo continuação automática de turnos).",
            "To read saved settings before changing any (including automatic turn continuation).",
        ),
        empty_object_schema,
    ),
    user_only(
        "settings",
        "set_setting",
        (
            "Grava uma configuração por chave e valor. Chaves suportadas incluem active_llm, auto_pause_on_limit, permission_grant, continuationEnabled (\"true\"|\"false\", padrão \"true\") e continuationMaxCount (inteiro 0..50, padrão \"5\").",
            "Saves a setting by key and value. Supported keys include active_llm, auto_pause_on_limit, permission_grant, continuationEnabled (\"true\"|\"false\", default \"true\"), and continuationMaxCount (integer 0..50, default \"5\").",
        ),
        (
            "Para gravar uma configuração por chave e valor; aceita continuationEnabled e continuationMaxCount para o motor de continuação automática.",
            "To save a setting by key and value; accepts continuationEnabled and continuationMaxCount for the automatic continuation engine.",
        ),
        schema_set_setting,
    ),
    exposed(
        "usage",
        "get_plan_usage",
        (
            "Devolve o snapshot unificado de cotas de uso por provedor (janelas 5h, diária, semanal, mensal, grupos de modelos, limites ativos e retornos pendentes). Parâmetro opcional: providerId.",
            "Returns the unified usage quota snapshot per provider (5h, daily, weekly, monthly windows, model groups, active limits, and pending resets). Optional parameter: providerId.",
        ),
        (
            "Para consultar a cota atual de uso dos planos conectados, limites ativos por modelo e quando cada janela renova.",
            "To check current plan usage quotas, active per-model limits, and when each window resets.",
        ),
        schema_plan_usage,
    ),
    exposed(
        "usage",
        "refresh_plan_usage",
        (
            "Atualiza e devolve as cotas de uso por provedor respeitando o UsageReadGate (single-flight, cache de 4 min e backoff exponencial em erro). Parâmetro opcional: providerId.",
            "Refreshes and returns provider usage quotas respecting UsageReadGate (single-flight, 4-min cache, and exponential error backoff). Optional parameter: providerId.",
        ),
        (
            "Para atualizar a leitura de cotas dos provedores sob demanda sem exceder limites de requisição.",
            "To refresh provider quota readings on demand without exceeding rate limits.",
        ),
        schema_plan_usage,
    ),
    exposed(
        "analytics",
        "get_usage_analytics",
        (
            "Consulta estatísticas desacopladas de uso de tokens, custo USD equivalente à API e tempo por período. Parâmetros opcionais: days (1..367; ex.: 7, 14, 30, 90), from/to (YYYY-MM-DD ou RFC3339, teto 367 dias), timezone (IANA ex.: America/Sao_Paulo ou ±HH:MM), projectId, agentId, providerId. Devolve totais, série diária por (dia, provedor), breakdown por provedor, agente e modelo, e estimativa de economia com cache/tiers leves.",
            "Queries decoupled token usage, API-equivalent USD cost, and duration analytics by period. Optional parameters: days (1..367; e.g. 7, 14, 30, 90), from/to (YYYY-MM-DD or RFC3339, max 367 days), timezone (IANA e.g. America/Sao_Paulo or ±HH:MM), projectId, agentId, providerId. Returns totals, daily series by (day, provider), breakdowns by provider, agent, and model, and estimated cache/light-tier savings.",
        ),
        (
            "Para consultar histórico de consumo de tokens, custo equivalente à API e uso por provedor, agente, modelo ou período.",
            "To inspect historical token consumption, API-equivalent cost, and usage by provider, agent, model, or period.",
        ),
        schema_get_usage_analytics,
    ),
    exposed(
        "search",
        "global_search",
        (
            "Busca global full-text (FTS5) no workspace cobrindo projetos, agentes, cards do backlog, planos, artefatos, memórias e mensagens. Parâmetros: query, projectId (opcional), kinds (opcional: projects|agents|cards|plans|artifacts|memories|messages), limit (opcional, padrão 20, máx 100), cursor/offset (opcional). Devolve resultados agrupados por tipo com snippet destacado, score BM25 + recência e nextCursor.",
            "Workspace-wide full-text search (FTS5) covering projects, agents, backlog cards, plans, artifacts, memories, and messages. Parameters: query, projectId (optional), kinds (optional: projects|agents|cards|plans|artifacts|memories|messages), limit (optional, default 20, max 100), cursor/offset (optional). Returns grouped results with highlighted snippet, BM25 + recency score, and nextCursor.",
        ),
        (
            "Para localizar rapidamente cards, mensagens antigas, planos, artefatos, projetos ou agentes por palavra-chave sem listar tudo.",
            "To quickly locate cards, past messages, plans, artifacts, projects, or agents by keyword without listing everything.",
        ),
        schema_global_search,
    ),
    exposed(
        "search",
        "command_search",
        (
            "Busca sob demanda no catálogo de comandos do Vokia por nome exato ou palavras-chave. Parâmetros: query ou queries (camelCase), domain (opcional), limit (padrão 5, máx 10). Devolve até 3 resultados fortes já com inputSchema, parameters e exampleCall embutidos.",
            "On-demand search in Vokia's command catalog by exact name or keywords. Parameters: query or queries (camelCase), domain (optional), limit (default 5, max 10). Returns up to 3 strong matches with inline inputSchema, parameters, and exampleCall.",
        ),
        (
            "Para descobrir qual comando chamar e seus parâmetros exatos sem carregar o catálogo inteiro nem gastar um turno extra de inspeção.",
            "To find which command to call and its exact parameters without loading the entire catalog or spending an extra inspection turn.",
        ),
        schema_command_search,
    ),
    exposed(
        "search",
        "history_search",
        (
            "Busca no histórico local de mensagens do projeto atual (FTS5 com fallback LIKE), respeitando o último marcador de reset de contexto. Parâmetros: projectId (no MCP usa o projeto vinculado), query, agent (opcional), channelId (opcional), cardId/itemId (opcional), limit (padrão 5, máx 10). Excertos de até 400 chars e resposta total até 8.000 chars com messageId e timestamp.",
            "Searches the current project's local message history (FTS5 with LIKE fallback), respecting the latest context reset marker. Parameters: projectId (under MCP uses the bound project), query, agent (optional), channelId (optional), cardId/itemId (optional), limit (default 5, max 10). Snippets up to 400 chars and total response up to 8,000 chars with messageId and timestamp.",
        ),
        (
            "Para recuperar decisões ou detalhes discutidos em turnos antigos da própria conversa ou card após compactação ou troca de provedor.",
            "To recover decisions or details discussed in earlier turns of the conversation or card after compaction or provider switching.",
        ),
        schema_history_search,
    ),
    exposed(
        "search",
        "history_read",
        (
            "Lê mensagens recentes, uma mensagem específica por messageId ou página anterior a um cursor/beforeMessageId dentro do projeto atual. Parâmetros: projectId, messageId, beforeMessageId/cursor, limit (padrão 10, máx 20), offset, agent, channelId, cardId/itemId, includeWorkSteps, workStepsOffset. Respeita teto de 16.000 chars serializados e devolve nextOffset, nextCursor e nextWorkStepsOffset.",
            "Reads recent messages, a specific message by messageId, or a page prior to cursor/beforeMessageId within the current project. Parameters: projectId, messageId, beforeMessageId/cursor, limit (default 10, max 20), offset, agent, channelId, cardId/itemId, includeWorkSteps, workStepsOffset. Enforces a 16,000-char serialized cap and returns nextOffset, nextCursor, and nextWorkStepsOffset.",
        ),
        (
            "Para ler na íntegra uma mensagem antiga encontrada por history_search, paginar turnos anteriores ou inspecionar blocos [work steps] sob demanda.",
            "To read an older message found via history_search in full, paginate previous turns, or inspect [work steps] blocks on demand.",
        ),
        schema_history_read,
    ),
    exposed(
        "search",
        "list_turn_work_steps",
        (
            "Lista blocos [work steps] recentes de um projeto (filtráveis por agent e cardId/itemId) com paginação por limit (padrão 10, máx 50) e offset. Devolve workSteps, hasMore e nextOffset.",
            "Lists recent [work steps] blocks of a project (filterable by agent and cardId/itemId) paginated with limit (default 10, max 50) and offset. Returns workSteps, hasMore, and nextOffset.",
        ),
        (
            "Para consultar de forma leve as etapas compactas executadas por um agente ou card sem carregar mensagens.",
            "To lightly inspect compact work steps executed by an agent or card without loading full messages.",
        ),
        schema_list_turn_work_steps,
    ),
    exposed(
        "search",
        "web_search",
        (
            "Pesquisa na web via provedor auxiliar com busca nativa ou conector MCP configurado em Configurações › Pesquisa. Parâmetros: query (obrigatório), projectId (opcional). Devolve summary conciso, lista de sources com URLs verificáveis, backend utilizado e stepLabel.",
            "Searches the web via an auxiliary provider with native search or an MCP connector configured in Settings › Search. Parameters: query (required), projectId (optional). Returns a concise summary, list of verifiable sources with URLs, backend used, and stepLabel.",
        ),
        (
            "Para provedores sem busca web nativa (ex.: OpenCode ou CLI customizada) pesquisarem documentação e referências atualizadas na web.",
            "To let providers without native web search (e.g. OpenCode or custom CLI) look up up-to-date docs and web references.",
        ),
        schema_web_search,
    ),
    exposed(
        "search",
        "firecrawl",
        (
            "Lê páginas e documentos em Markdown. Rodam no próprio Vokia, sem consentimento: firecrawl_scrape {url, onlyMainContent} (HTML, PDF ou Office servido pela URL; sem JavaScript) e firecrawl_parse {filePath} para PDF/Word/Excel/PowerPoint/ODT/RTF/EPUB/CSV/HTML da pasta do projeto, anexos ou worktrees (até 50 MB). Usam a nuvem da Firecrawl: firecrawl_search {query, limit}, firecrawl_map {url}, firecrawl_crawl {url, limit}, firecrawl_check_crawl_status {id} (map e crawl exigem Firecrawl Local ou chave), e a reserva de scrape/parse quando a leitura local não basta (página que exige JavaScript, site que bloqueia robôs, PDF escaneado). O uso da nuvem abre uma decisão de consentimento para o usuário e falha até ele responder. Parâmetros: tool, arguments (objeto da ferramenta), projectId (opcional). Devolve engine (vokia|firecrawl), backend (api_key|local|keyless, só na nuvem), tool, text (Markdown com front matter source/title) e truncated.",
            "Reads web pages and documents as Markdown. Runs locally in Vokia without consent: firecrawl_scrape {url, onlyMainContent} (HTML, PDF, or Office served at URL; no JavaScript) and firecrawl_parse {filePath} for PDF/Word/Excel/PowerPoint/ODT/RTF/EPUB/CSV/HTML in the project folder, attachments, or worktrees (up to 50 MB). Uses Firecrawl cloud: firecrawl_search {query, limit}, firecrawl_map {url}, firecrawl_crawl {url, limit}, firecrawl_check_crawl_status {id} (map and crawl require Local Firecrawl or API key), plus fallback scrape/parse when local reading is insufficient (JS-rendered pages, bot-blocked sites, scanned PDFs). Cloud usage opens a user consent decision and fails until answered. Parameters: tool, arguments (tool object), projectId (optional). Returns engine (vokia|firecrawl), backend (api_key|local|keyless, cloud only), tool, text (Markdown with source/title front matter), and truncated.",
        ),
        (
            "Para extrair o conteúdo de páginas, rastrear sites ou converter documentos do projeto (PDF, Office) em Markdown; em projetos Somente leitura só o parse funciona.",
            "To extract web page content, crawl sites, or convert project documents (PDF, Office) into Markdown; in read-only projects only parse works.",
        ),
        schema_firecrawl,
    ),
    exposed(
        "search",
        "get_firecrawl_status",
        (
            "Devolve o estado do Firecrawl: consent (pending|granted|declined), backend (api_key|local|keyless), hasApiKey, localAvailable (Firecrawl Local em localhost:3002) e npxAvailable.",
            "Returns Firecrawl status: consent (pending|granted|declined), backend (api_key|local|keyless), hasApiKey, localAvailable (Local Firecrawl at localhost:3002), and npxAvailable.",
        ),
        (
            "Para saber se o Firecrawl está ativado e qual backend será usado antes de chamar firecrawl.",
            "To check whether Firecrawl is enabled and which backend will be used before calling firecrawl.",
        ),
        empty_object_schema,
    ),
    ui_only(
        "search",
        "save_firecrawl_settings",
        (
            "Grava o consentimento e a chave de API do Firecrawl (só o usuário, pela interface).",
            "Saves Firecrawl consent and API key (UI-only).",
        ),
    ),
    exposed(
        "learning",
        "run_memory_review",
        (
            "Dispara revisão assíncrona de memórias e sugestão de skills para um projeto usando ModelTier::Basic, respeitando limites de uso (75%) e modo configurado. Parâmetros: projectId, agent (opcional), cardId (opcional), trigger (opcional).",
            "Triggers asynchronous memory review and skill suggestion for a project using ModelTier::Basic, respecting usage limits (75%) and configured mode. Parameters: projectId, agent (optional), cardId (optional), trigger (optional).",
        ),
        (
            "Para revisar aprendizados duráveis e sugerir memórias ou SKILL.md após entrega de card ou sob demanda.",
            "To review durable learnings and suggest memories or SKILL.md after card delivery or on demand.",
        ),
        schema_run_memory_review,
    ),
    exposed(
        "learning",
        "list_learning_suggestions",
        (
            "Lista sugestões de memória e SKILL.md geradas pela revisão assíncrona. Parâmetros opcionais: projectId, status (pending|applied|dismissed).",
            "Lists memory and SKILL.md suggestions generated by asynchronous review. Optional parameters: projectId, status (pending|applied|dismissed).",
        ),
        (
            "Para consultar sugestões pendentes ou histórico de aprendizados.",
            "To inspect pending suggestions or learning history.",
        ),
        schema_list_learning_suggestions,
    ),
    exposed(
        "learning",
        "apply_learning_suggestion",
        (
            "Aplica uma sugestão pendente de memória (sem sobrescrever memórias manuais/fixadas) ou grava/atualiza SKILL.md válido em .vokia/skills/<slug>/SKILL.md ou global. Parâmetros: id, scope (opcional: project|global).",
            "Applies a pending memory suggestion (without overwriting manual/pinned memories) or writes/updates a valid SKILL.md in .vokia/skills/<slug>/SKILL.md or globally. Parameters: id, scope (optional: project|global).",
        ),
        (
            "Para aprovar e aplicar uma sugestão de memória ou skill.",
            "To approve and apply a memory or skill suggestion.",
        ),
        schema_apply_learning_suggestion,
    ),
    exposed(
        "learning",
        "dismiss_learning_suggestion",
        (
            "Descarta uma sugestão pendente de aprendizado. Parâmetro: id.",
            "Dismisses a pending learning suggestion. Parameter: id.",
        ),
        (
            "Para rejeitar uma sugestão de memória ou skill.",
            "To reject a memory or skill suggestion.",
        ),
        schema_id,
    ),
    exposed(
        "learning",
        "list_project_memories",
        (
            "Lista as memórias registradas de um projeto, incluindo origem (manual/pinned/review/auto). Parâmetro: projectId.",
            "Lists recorded memories for a project, including source (manual/pinned/review/auto). Parameter: projectId.",
        ),
        (
            "Para consultar memórias persistidas do projeto.",
            "To query persisted project memories.",
        ),
        schema_project_id,
    ),
    exposed(
        "learning",
        "save_project_memory",
        (
            "Salva uma memória manual fixada no projeto atual. Parâmetros: projectId, fact, source (opcional).",
            "Saves a pinned manual memory in the current project. Parameters: projectId, fact, source (optional).",
        ),
        (
            "Para registrar um fato permanente na memória do projeto via comando /lembrar ou agente.",
            "To record a permanent fact in project memory via /lembrar or an agent.",
        ),
        empty_object_schema,
    ),
    exposed(
        "learning",
        "get_context_graph",
        (
            "Monta o grafo de contexto do projeto com arquivos ativos/recentes, cards em andamento/revisão, artefatos vinculados, riscos de conflito e otimizações sugeridas. Parâmetro: projectId.",
            "Builds the project context graph with active/recent files, in-progress/review cards, linked artifacts, conflict risks, and suggested optimizations. Parameter: projectId.",
        ),
        (
            "Para visualizar o grafo de contexto e detectar conflitos ou otimizações de fluxo.",
            "To view the context graph and spot workflow conflicts or optimizations.",
        ),
        schema_project_id,
    ),
    exposed(
        "learning",
        "memory_graph_query",
        (
            "Consulta o grafo de memória e mapa de arquivos do projeto (busca memórias, cards, arquivos e conexões 1-hop). Parâmetros: projectId, query, limit (opcional).",
            "Queries the project's memory graph and file map (searches memories, cards, files, and 1-hop links). Parameters: projectId, query, limit (optional).",
        ),
        (
            "Para consultar visão macro, decisões e quais arquivos tocar antes de implementar.",
            "To query macro context, decisions, and which files to touch before implementing.",
        ),
        empty_object_schema,
    ),
    exposed(
        "learning",
        "memory_graph_save",
        (
            "Salva um fato macro, decisão ou mapa de arquivos na memória conectada ao grafo. Parâmetros: projectId, fact, category (macro|mapa-arquivos|decisao), files (opcional), cardId (opcional). Recusa fato que copia plano (#plano-pronto/#lote) ou corpo de artefato: cite o id (plano-<card> ou do artefato) e o título. Devolve a memória salva.",
            "Saves a macro fact, decision, or file map into graph-linked memory. Parameters: projectId, fact, category (macro|mapa-arquivos|decisao), files (optional), cardId (optional). Rejects facts that copy a plan (#plano-pronto/#lote) or artifact body: cite the id (plano-<card> or artifact id) and title instead. Returns the saved memory.",
        ),
        (
            "Para registrar aprendizados macro e conexões entre arquivos e cards.",
            "To record macro learnings and links between files and cards.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_spawn",
        (
            "Abre um subprocesso real de terminal (PTY) invocando a CLI interativa de um provedor/modelo ou shell do sistema. Parâmetros: providerId (ex.: claude|codex|opencode|antigravity|shell), model (opcional), effort (opcional), cwd (opcional), cols (opcional), rows (opcional), title (opcional). Devolve PtySessionInfo.",
            "Spawns a real terminal (PTY) subprocess running a provider/model interactive CLI or system shell. Parameters: providerId (e.g. claude|codex|opencode|antigravity|shell), model (optional), effort (optional), cwd (optional), cols (optional), rows (optional), title (optional). Returns PtySessionInfo.",
        ),
        (
            "Para abrir uma sessão real interativa de terminal para um modelo ou shell.",
            "To open a real interactive terminal session for a model or shell.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_list",
        (
            "Lista os terminais reais (PTY) ativos ou encerrados. Parâmetro opcional: includeReplay (boolean).",
            "Lists active or closed real terminals (PTY). Optional parameter: includeReplay (boolean).",
        ),
        (
            "Para consultar sessões de terminal abertas no workspace split.",
            "To list terminal sessions open in the split workspace.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_load_workspace",
        (
            "Carrega o estado persistido do workspace de terminais (sessões ativas e pendentes de restauração). Parâmetro opcional: includeReplay (boolean).",
            "Loads the persisted terminal workspace state (active sessions and sessions pending restoration). Optional parameter: includeReplay (boolean).",
        ),
        (
            "Para restaurar o estado do workspace de terminais ao iniciar.",
            "To restore terminal workspace state on startup.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_restore_workspace",
        (
            "Reabre e retoma (--resume quando houver sessão salva) os terminais persistidos no workspace que ainda não estão em execução.",
            "Reopens and resumes (--resume when a session is saved) persisted workspace terminals not yet running.",
        ),
        (
            "Para retomar sessões anteriores ao reabrir o workspace de terminais.",
            "To resume previous sessions when reopening the terminal workspace.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_resume",
        (
            "Retoma um terminal encerrado no mesmo painel usando --resume quando houver sessão salva. Parâmetro: id.",
            "Resumes a closed terminal in the same pane using --resume when a saved session exists. Parameter: id.",
        ),
        (
            "Para retomar uma sessão encerrada dentro do painel.",
            "To resume a closed session inside its pane.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_save_workspace_state",
        (
            "Persiste o estado visual do workspace de terminais (workspaceOpen, dockMode, dockFraction, layoutMode, focusedId, zoomedId).",
            "Persists terminal workspace visual state (workspaceOpen, dockMode, dockFraction, layoutMode, focusedId, zoomedId).",
        ),
        (
            "Para lembrar o layout e estado de abertura do workspace de terminais.",
            "To remember the terminal workspace layout and open state.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_set_session_title",
        (
            "Atualiza e persiste o título dinâmico (OSC) de um terminal do workspace. Parâmetros: id, title.",
            "Updates and persists the dynamic (OSC) title of a workspace terminal. Parameters: id, title.",
        ),
        (
            "Para preservar o título resumido pela CLI entre reinícios.",
            "To preserve the CLI-summarized title across restarts.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_write",
        (
            "Envia texto ou teclas para um terminal real (PTY) ativo. Parâmetros: id, data.",
            "Sends text or keystrokes to an active real terminal (PTY). Parameters: id, data.",
        ),
        (
            "Para escrever entrada interativa em um terminal PTY aberto.",
            "To send interactive input to an open PTY terminal.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_resize",
        (
            "Redimensiona um terminal real (PTY) ativo. Parâmetros: id, cols, rows.",
            "Resizes an active real terminal (PTY). Parameters: id, cols, rows.",
        ),
        (
            "Para ajustar colunas e linhas de um terminal PTY.",
            "To adjust columns and rows of a PTY terminal.",
        ),
        empty_object_schema,
    ),
    user_only(
        "pty",
        "pty_kill",
        (
            "Encerra um terminal real (PTY), finaliza o processo filho e remove o painel salvo. Parâmetro: id.",
            "Closes a real terminal (PTY), terminates its child process, and removes the saved pane. Parameter: id.",
        ),
        (
            "Para fechar e encerrar um terminal PTY aberto.",
            "To close and terminate an open PTY terminal.",
        ),
        empty_object_schema,
    ),
];

#[derive(Deserialize, Default)]
struct ConfirmArgs {
    #[serde(default)]
    confirm: bool,
}

enum DispatchError {
    Parse(serde_json::Error),
    Message(String),
    UnknownCommand(String),
}

impl DispatchError {
    fn localized(self, locale: Locale) -> String {
        match self {
            DispatchError::Parse(error) => match locale {
                Locale::PtBr => format!("Argumentos inválidos: {error}"),
                Locale::EnUs => format!("Invalid arguments: {error}"),
            },
            DispatchError::Message(message) => message,
            DispatchError::UnknownCommand(name) => match locale {
                Locale::PtBr => format!("Comando sem despacho registrado: {name}"),
                Locale::EnUs => format!("Command has no registered dispatch handler: {name}"),
            },
        }
    }
}

pub(super) fn catalog() -> &'static [CommandMeta] {
    COMMANDS
}

// Sem chamador interno: o protocolo MCP usa a versão filtrada; mantida como API sem filtro.
#[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
pub fn list_commands() -> Vec<Value> {
    list_commands_for_locale(None, Locale::PtBr)
}

pub fn command_domain(name: &str) -> Option<&'static str> {
    COMMANDS
        .iter()
        .find(|command| command.name == name)
        .map(|command| command.domain)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn list_commands_filtered(domain: Option<&str>) -> Vec<Value> {
    list_commands_for_locale(domain, Locale::PtBr)
}

pub fn list_commands_for_locale(domain: Option<&str>, locale: Locale) -> Vec<Value> {
    COMMANDS
        .iter()
        .filter(|command| command.policy.is_agent_callable())
        .filter(|command| domain.is_none_or(|domain| command.domain == domain))
        .map(|command| {
            json!({
                "name": command.name,
                "domain": command.domain,
                "description": command.description.get(locale),
                "when_to_use": command.when_to_use.get(locale),
                "inputSchema": (command.schema)(locale),
            })
        })
        .collect()
}

// `caller` None é a interface do usuário, com permissão global; agentes passam o próprio id.
#[cfg_attr(not(test), allow(dead_code))]
pub async fn dispatch(
    app: &AppHandle,
    caller: Option<&Agent>,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, String>> {
    dispatch_for_project(app, caller, None, name, arguments).await
}

// Variante usada pelo servidor MCP para impor o `project_id` vinculado ao token do agente chamador.
pub async fn dispatch_for_project(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    mut arguments: Value,
) -> Option<Result<Value, String>> {
    let locale = locale_from_app(app);
    let canonical = name.strip_prefix(APP_PREFIX).unwrap_or(name);
    let command = COMMANDS.iter().find(|command| command.name == canonical)?;
    if command.policy == CommandPolicy::UiOnly {
        return Some(Err(ui_only_error(locale).to_string()));
    }
    if caller.is_some() && command.policy == CommandPolicy::UserOnly {
        return Some(Err(user_only_error(locale).to_string()));
    }
    if let Err(error) = enforce_project_binding(command, bound_project_id, &mut arguments, locale) {
        return Some(Err(error));
    }
    if let Some(agent) = caller {
        if command.policy == CommandPolicy::ConfirmByUser {
            let project_id = bound_project_id
                .or_else(|| arguments.get("projectId").and_then(Value::as_i64))
                .unwrap_or(0);
            let outcome = command_consent::request_confirmation(
                app,
                &app.state::<AppState>(),
                agent,
                project_id,
                canonical,
                arguments,
            )
            .map(|decision_id| {
                json!({
                    "status": "awaiting_user_confirmation",
                    "decisionId": decision_id,
                    "command": canonical,
                    "message": tr(
                        locale,
                        "Ação destrutiva aguardando confirmação do usuário no cartão de decisão.",
                        "Destructive action awaiting user confirmation on the decision card.",
                    ),
                })
            })
            .map_err(|error| error.to_string());
            return Some(outcome);
        }
    }
    Some(run(app, caller, bound_project_id, canonical, arguments).await)
}

pub(crate) async fn run_approved(
    app: &AppHandle,
    project_id: i64,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    run(app, None, Some(project_id), name, arguments).await
}

fn cross_project_error(locale: Locale, command_name: &str, bound: i64, pid: i64) -> String {
    match locale {
        Locale::PtBr => format!(
            "Acesso negado: o comando '{command_name}' só pode operar no projeto vinculado ({bound}), não em {pid}."
        ),
        Locale::EnUs => format!(
            "Access denied: command '{command_name}' can only operate on the bound project ({bound}), not {pid}."
        ),
    }
}

fn enforce_project_binding(
    command: &CommandMeta,
    bound_project_id: Option<i64>,
    arguments: &mut Value,
    locale: Locale,
) -> Result<(), String> {
    let Some(bound) = bound_project_id else {
        return Ok(());
    };
    if arguments.is_null() {
        *arguments = json!({});
    }
    let Some(obj) = arguments.as_object_mut() else {
        return Ok(());
    };
    if let Some(pid) = obj.get("projectId").and_then(Value::as_i64) {
        if pid != bound {
            return Err(cross_project_error(locale, command.name, bound, pid));
        }
    } else if is_project_scoped(command.name) {
        obj.insert("projectId".into(), json!(bound));
    }
    if command.domain == "projects" {
        if let Some(pid) = obj.get("id").and_then(Value::as_i64) {
            if pid != bound {
                return Err(cross_project_error(locale, command.name, bound, pid));
            }
        }
    }
    Ok(())
}

fn parse_args<T: DeserializeOwned>(arguments: Value) -> Result<T, DispatchError> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };
    serde_json::from_value(normalized).map_err(DispatchError::Parse)
}

fn json_ok<T: Serialize>(value: T) -> Result<Value, DispatchError> {
    serde_json::to_value(value).map_err(|error| DispatchError::Message(error.to_string()))
}

fn json_result<T: Serialize, E: ToString>(result: Result<T, E>) -> Result<Value, DispatchError> {
    result
        .map_err(|error| DispatchError::Message(error.to_string()))
        .and_then(json_ok)
}

fn json_project_result<T: Serialize>(result: Result<T, ProjectError>) -> Result<Value, DispatchError> {
    json_result(result.map_err(|error| error.message().to_string()))
}

async fn run(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    let locale = locale_from_app(app);
    run_inner(app, caller, bound_project_id, name, arguments)
        .await
        .map_err(|error| error.localized(locale))
}

async fn run_inner(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, DispatchError> {
    match name {
        "cli_problem" => json_ok(team::cli_problem_exec(app)),
        "recheck_cli" => json_ok(team::recheck_cli_exec(app).await),
        "send_request" => json_result(team::send_request_exec(app, parse_args(arguments)?).await),
        "answer_permission" => {
            json_result(team::answer_permission_exec(app, parse_args(arguments)?))
        }
        "answer_decision" => {
            let args: team::AnswerDecisionArgs = parse_args(arguments)?;
            json_result(team::answer_decision_exec(app, args).await)
        }
        "dismiss_decision" => {
            json_result(team::dismiss_decision_exec(app, parse_args(arguments)?))
        }
        "list_agent_pauses" => json_result(team::list_agent_pauses_exec(app)),
        "list_interrupted_runs" => json_result(team::list_interrupted_runs_exec(app)),
        "resume_interrupted_run" => {
            json_result(team::resume_interrupted_run_exec(app, parse_args(arguments)?).await)
        }
        "discard_interrupted_run" => json_result(team::discard_interrupted_run_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_agent_paused" => json_result(team::set_agent_paused_exec(app, parse_args(arguments)?)),
        "stop_agent_turn" => json_result(team::stop_agent_turn_exec(app, parse_args(arguments)?).await),
        "list_queued_requests" => json_result(team::list_queued_requests_exec(app)),
        "request_target" => json_result(team::request_target_exec(app, parse_args(arguments)?)),
        "enqueue_queued_request" => json_result(team::enqueue_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "ask_btw" => json_result(team::ask_btw_exec(app, parse_args(arguments)?).await),
        "update_queued_request" => json_result(team::update_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "move_queued_request" => json_result(team::move_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "remove_queued_request" => json_result(team::remove_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "check_connection" => json_ok(team::check_connection_exec().await),
        "agent_console" => json_ok(team::agent_console_exec(app, parse_args(arguments)?)),

        "list_projects" => json_result(projects::list_projects_exec(app)),
        "select_project" => json_result(projects::select_project_exec(app, parse_args(arguments)?)),
        "inspect_folder" => {
            json_project_result(projects::inspect_folder_exec(parse_args(arguments)?).await)
        }
        "inspect_github_repo" => {
            json_project_result(projects::inspect_github_repo_exec(parse_args(arguments)?).await)
        }
        "create_project" => {
            json_project_result(projects::create_project_exec(app, parse_args(arguments)?).await)
        }
        "update_project" => {
            json_project_result(projects::update_project_exec(app, parse_args(arguments)?))
        }
        "delete_project" => {
            json_project_result(projects::delete_project_exec(app, parse_args(arguments)?).await)
        }
        "pin_project" => {
            json_project_result(projects::pin_project_exec(app, parse_args(arguments)?))
        }
        "clear_conversation" => {
            json_result(projects::clear_conversation_exec(app, parse_args(arguments)?).await)
        }
        "load_history" => json_result(projects::load_history_exec(app, parse_args(arguments)?)),
        "load_history_page" => json_result(projects::load_history_page_exec(
            app,
            parse_args(arguments)?,
        )),
        "load_thread_summaries" => json_result(projects::load_thread_summaries_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_permission_level" => {
            json_result(projects::set_permission_level_exec(app, parse_args(arguments)?).await)
        }
        "ask_advisor" => json_result(
            advisor::ask_advisor_exec(app, caller, bound_project_id, parse_args(arguments)?).await,
        ),
        "list_mcp_catalog" => json_result(Ok::<_, String>(mcp_connections::list_mcp_catalog_exec())),
        "list_mcp_connections" => json_result(mcp_connections::list_mcp_connections_exec(app)),
        "get_advisor_config" => json_result(advisor::get_advisor_config_exec(app)),
        "set_advisor_config" => {
            json_result(advisor::set_advisor_config_exec(app, parse_args(arguments)?))
        }
        "get_routing_table" => json_result(routing::get_routing_table_exec(app)),
        "set_routing_table" => {
            json_result(routing::set_routing_table_exec(app, parse_args(arguments)?))
        }
        "set_step_model" => json_result(routing::set_step_model_exec(app, parse_args(arguments)?)),
        "get_economy_config" => json_result(Ok::<_, String>(economy::get_economy_config_exec(app))),
        "set_economy_config" => {
            json_result(economy::set_economy_config_exec(app, parse_args(arguments)?))
        }
        "get_economy_level" => json_result(economy::get_economy_level_exec(app)),
        "set_economy_level" => {
            json_result(economy::set_economy_level_exec(app, parse_args(arguments)?))
        }
        "get_execution_mode" => {
            json_result(execution_mode::get_execution_mode_exec(app, parse_args(arguments)?))
        }
        "list_permission_rules" => json_result(projects::list_permission_rules_exec(
            app,
            parse_args(arguments)?,
        )),
        "delete_permission_rule" => json_result(projects::delete_permission_rule_exec(
            app,
            parse_args(arguments)?,
        )),

        "list_channels" => json_result(channels::list_channels_exec(app, parse_args(arguments)?)),
        "create_channel" => json_result(channels::create_channel_exec(app, parse_args(arguments)?)),
        "update_channel" => json_result(channels::update_channel_exec(app, parse_args(arguments)?)),
        "delete_channel" => json_result(channels::delete_channel_exec(app, parse_args(arguments)?)),

        "list_backlog" => json_result(backlog::list_backlog_exec(app, parse_args(arguments)?)),
        "save_backlog_item" => {
            json_result(backlog::save_backlog_item_exec(app, parse_args(arguments)?))
        }
        "create_backlog_item" => json_result(backlog::create_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "create_request_from_proposal" => json_result(backlog::create_request_from_proposal_exec(
            app,
            parse_args(arguments)?,
        )),
        "move_backlog_item" => {
            json_result(backlog::move_backlog_item_exec(app, parse_args(arguments)?))
        }
        "reorder_backlog_column" => json_result(backlog::reorder_backlog_column_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_item_priority" => json_result(backlog::set_item_priority_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_item_effort" => json_result(backlog::set_item_effort_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_item_execution_style" => json_result(backlog::set_item_execution_style_exec(
            app,
            parse_args(arguments)?,
        )),
        "return_task" => json_result(backlog::return_task_exec(app, parse_args(arguments)?).await),
        "get_task_card" => json_result(task_card::get_task_card_exec(app, parse_args(arguments)?)),
        "list_task_cards" => json_result(task_card::list_task_cards_exec(app, parse_args(arguments)?)),
        "pause_task_run" => json_result(task_card::pause_task_run_exec(app, parse_args(arguments)?)),
        "resume_task_run" => json_result(task_card::resume_task_run_exec(app, parse_args(arguments)?)),
        "set_stage_review_gate" => {
            json_result(task_card::set_stage_review_gate_exec(app, parse_args(arguments)?))
        }
        "list_pending_decisions" => {
            json_result(task_card::list_pending_decisions_exec(app, parse_args(arguments)?))
        }
        "list_item_artifacts" => json_result(task_card::list_item_artifacts_exec(app, parse_args(arguments)?)),
        "stop_task_run" => {
            json_result(backlog::stop_task_run_exec(app, parse_args(arguments)?).await)
        }
        "save_item_plan" => json_result(backlog::save_item_plan_exec(app, parse_args(arguments)?)),
        "add_backlog_label" => {
            json_result(backlog::add_backlog_label_exec(app, parse_args(arguments)?))
        }
        "remove_backlog_label" => json_result(backlog::remove_backlog_label_exec(
            app,
            parse_args(arguments)?,
        )),
        "link_git_ref" => json_result(backlog::link_git_ref_exec(app, parse_args(arguments)?)),
        "unlink_git_ref" => json_result(backlog::unlink_git_ref_exec(app, parse_args(arguments)?)),
        "list_git_refs" => {
            json_result(backlog::list_git_refs_exec(app, parse_args(arguments)?).await)
        }
        "set_backlog_responsible" => json_result(backlog::set_backlog_responsible_exec(
            app,
            parse_args(arguments)?,
            caller,
        )),
        "archive_backlog_item" => json_result(backlog::archive_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "restore_backlog_item" => json_result(backlog::restore_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_archived_backlog_items" => json_result(backlog::list_archived_backlog_items_exec(
            app,
            parse_args(arguments)?,
        )),
        "delete_backlog_item" => json_result(backlog::delete_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_sprints" => json_result(sprints::list_sprints_exec(app, parse_args(arguments)?)),
        "create_sprint" => json_result(sprints::create_sprint_exec(app, parse_args(arguments)?)),
        "update_sprint" => json_result(sprints::update_sprint_exec(app, parse_args(arguments)?)),
        "close_sprint" => json_result(sprints::close_sprint_exec(app, parse_args(arguments)?)),
        "delete_sprint" => json_result(sprints::delete_sprint_exec(app, parse_args(arguments)?)),
        "set_item_sprint" => json_result(sprints::set_item_sprint_exec(
            app,
            parse_args(arguments)?,
        )),

        "list_artifact_kinds" => json_ok(artifacts::list_artifact_kinds_exec()),
        "list_artifacts" => json_result(artifacts::list_artifacts_exec(app, parse_args(arguments)?)),
        "get_artifact" => json_result(artifacts::get_artifact_exec(app, parse_args(arguments)?)),
        "create_artifact" => json_result(artifacts::create_artifact_exec(app, parse_args(arguments)?)),
        "update_artifact" => json_result(artifacts::update_artifact_exec(app, parse_args(arguments)?)),
        "delete_artifact" => json_result(artifacts::delete_artifact_exec(app, parse_args(arguments)?)),
        "set_artifact_check" => {
            json_result(artifacts::set_artifact_check_exec(app, parse_args(arguments)?))
        }
        "update_item_plan" => {
            json_result(artifacts::update_item_plan_exec(app, parse_args(arguments)?))
        }
        "import_plan" => json_result(artifacts::import_plan_exec(app, parse_args(arguments)?)),
        "set_artifact_criterion" => {
            json_result(artifacts::set_artifact_criterion_exec(app, parse_args(arguments)?))
        }

        "save_attachment_files" => {
            json_result(attachments::save_attachment_files_exec(app, parse_args(arguments)?).await)
        }
        "discard_attachment" => {
            json_result(attachments::discard_attachment_exec(app, parse_args(arguments)?).await)
        }
        "read_attachment_preview" => json_result(attachments::read_attachment_preview_exec(
            app,
            parse_args(arguments)?,
        )),

        "list_agents" => json_result(agents::list_agents_exec(app)),
        "available_providers" => json_ok(agents::available_providers_exec(app)),
        "create_agent" => json_result(agents::create_agent_exec(app, parse_args(arguments)?)),
        "update_agent" => json_result(agents::update_agent_exec(app, parse_args(arguments)?).await),
        "delete_agent" => json_result(agents::delete_agent_exec(app, parse_args(arguments)?).await),
        "set_agent_instructions" => {
            json_result(agents::set_agent_instructions_exec(app, parse_args(arguments)?).await)
        }
        "list_temporary_overrides" => json_ok(agents::list_temporary_overrides_exec(app)),
        "set_temporary_override" => {
            json_result(agents::set_temporary_override_exec(app, parse_args(arguments)?).await)
        }
        "clear_temporary_override" => {
            json_result(agents::clear_temporary_override_exec(app, parse_args(arguments)?).await)
        }
        "clear_all_temporary_overrides" => {
            json_result(agents::clear_all_temporary_overrides_exec(app).await)
        }
        "update_builtin_llm" => {
            json_result(agents::update_builtin_llm_exec(app, parse_args(arguments)?).await)
        }

        "role_list" => json_result(roles::role_list_exec(app)),
        "role_create" => json_result(roles::role_create_exec(app, parse_args(arguments)?)),
        "role_update" => json_result(roles::role_update_exec(app, parse_args(arguments)?)),
        "role_delete" => json_result(roles::role_delete_exec(app, parse_args(arguments)?)),

        "get_orchestration" => json_result(orchestration::get_orchestration_exec(app)),
        "save_layer" => json_result(orchestration::save_layer_exec(app, parse_args(arguments)?)),
        "delete_layer" => json_result(orchestration::delete_layer_exec(
            app,
            parse_args(arguments)?,
        )),
        "reorder_layers" => json_result(orchestration::reorder_layers_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_team" => json_result(orchestration::save_team_exec(app, parse_args(arguments)?)),
        "delete_team" => json_result(orchestration::delete_team_exec(app, parse_args(arguments)?)),
        "place_agent" => json_result(orchestration::place_agent_exec(app, parse_args(arguments)?)),
        "unplace_agent" => json_result(orchestration::unplace_agent_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_team_flow" => json_result(orchestration::save_team_flow_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_final_validation" => json_result(orchestration::set_final_validation_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_judge_full_flow" => json_result(orchestration::set_judge_full_flow_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_orchestration_settings" => json_result(
            orchestration::save_orchestration_settings_exec(app, parse_args(arguments)?),
        ),
        "list_agent_activity" => json_result(orchestration::list_agent_activity_exec(app)),
        "queue_metrics" => json_result(orchestration::queue_metrics_exec(app)),
        "list_agent_copies" => json_result(orchestration::list_agent_copies_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_orch_events" => json_result(delivery::list_orch_events_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_turn_checkpoints" => json_result(delivery::list_turn_checkpoints_exec(
            app,
            parse_args(arguments)?,
        )),
        "create_turn_checkpoint" => json_result(delivery::create_turn_checkpoint_exec(
            app,
            parse_args(arguments)?,
        )),
        "restore_turn_checkpoint" => json_result(delivery::restore_turn_checkpoint_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_turn_plan" => json_result(turn_plan::get_turn_plan_exec(app, parse_args(arguments)?)),

        "list_providers" => json_result(providers::list_providers_exec(app)),
        "check_provider_status" => {
            json_result(providers::check_provider_status_exec(app, parse_args(arguments)?))
        }
        "get_active_llm" => json_result(providers::get_active_llm_exec(app)),
        "set_active_llm" => {
            json_result(providers::set_active_llm_exec(app, parse_args(arguments)?).await)
        }
        "set_provider_enabled" => {
            json_result(providers::set_provider_enabled_exec(app, parse_args(arguments)?))
        }
        "save_provider" => json_result(providers::save_provider_exec(app, parse_args(arguments)?)),
        "delete_provider" => {
            json_result(providers::delete_provider_exec(app, parse_args(arguments)?))
        }
        "discover_provider_models" => {
            json_result(providers::discover_provider_models_exec(app, parse_args(arguments)?).await)
        }
        "inspect_cli" => json_result(providers::inspect_cli_exec(parse_args(arguments)?).await),
        "build_setup_prompt" => json_ok(providers::build_setup_prompt_exec(parse_args(arguments)?)),
        "test_provider_config" => {
            json_result(providers::test_provider_config_exec(parse_args(arguments)?).await)
        }
        "auto_configure_provider" => {
            json_result(providers::auto_configure_provider_exec(app, parse_args(arguments)?).await)
        }
        "start_provider_login" => {
            json_result(providers::start_provider_login_exec(app, parse_args(arguments)?).await)
        }
        "get_provider_login_state" => {
            json_result(providers::get_provider_login_state_exec(app, parse_args(arguments)?))
        }
        "submit_provider_login_code" => {
            json_result(providers::submit_provider_login_code_exec(app, parse_args(arguments)?).await)
        }
        "cancel_provider_login" => {
            json_result(providers::cancel_provider_login_exec(app, parse_args(arguments)?))
        }
        "logout_provider" => {
            json_result(providers::logout_provider_exec(app, parse_args(arguments)?).await)
        }
        "list_provider_env" => {
            json_result(providers::list_provider_env_exec(app, parse_args(arguments)?))
        }
        "set_provider_env" => {
            json_result(providers::set_provider_env_exec(app, parse_args(arguments)?))
        }
        "delete_provider_env" => {
            json_result(providers::delete_provider_env_exec(app, parse_args(arguments)?))
        }

        "db_problem" => json_ok(settings::db_problem_exec(app)),
        "erase_all_data" => {
            let args: ConfirmArgs = parse_args(arguments)?;
            json_result(settings::erase_all_data_exec(app, args.confirm).await)
        }
        "get_settings" => json_result(settings::get_settings_exec(app)),
        "set_setting" => {
            let args: settings::SetSettingArgs = parse_args(arguments)?;
            json_result(settings::set_setting_exec(app, args).await)
        }
        "get_usage_analytics" => json_result(usage_analytics::get_usage_analytics_exec(
            app,
            parse_args(arguments)?,
        )),

        "get_plan_usage" => {
            json_result(usage::get_plan_usage_exec(app, parse_args(arguments)?).await)
        }
        "refresh_plan_usage" => {
            json_result(usage::refresh_plan_usage_exec(app, parse_args(arguments)?).await)
        }

        "global_search" => json_result(search::global_search_exec(app, parse_args(arguments)?)),
        "command_search" => json_result(command_search::command_search_exec(
            app,
            parse_args(arguments)?,
        )),
        "history_search" => json_result(history::history_search_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "history_read" => json_result(history::history_read_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "list_turn_work_steps" => json_result(history::list_turn_work_steps_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "pty_spawn" => json_result(pty::pty_spawn_exec(app, parse_args(arguments)?)),
        "pty_list" => json_ok(pty::pty_list_exec(app, parse_args(arguments)?)),
        "pty_load_workspace" => json_ok(pty::pty_load_workspace_exec(app, parse_args(arguments)?)),
        "pty_restore_workspace" => json_result(pty::pty_restore_workspace_exec(app)),
        "pty_resume" => json_result(pty::pty_resume_exec(app, parse_args(arguments)?)),
        "pty_save_workspace_state" => {
            json_result(pty::pty_save_workspace_state_exec(app, parse_args(arguments)?))
        }
        "pty_set_session_title" => {
            json_result(pty::pty_set_session_title_exec(app, parse_args(arguments)?))
        }
        "pty_write" => json_result(pty::pty_write_exec(app, parse_args(arguments)?)),
        "pty_resize" => json_result(pty::pty_resize_exec(app, parse_args(arguments)?)),
        "pty_kill" => json_result(pty::pty_kill_exec(app, parse_args(arguments)?)),
        "web_search" => json_result(
            web_search::web_search_exec(app, bound_project_id, parse_args(arguments)?).await,
        ),
        "firecrawl" => json_result(
            firecrawl::firecrawl_exec(app, caller, bound_project_id, parse_args(arguments)?).await,
        ),
        "get_firecrawl_status" => json_result(firecrawl::get_firecrawl_status_exec(app)),

        "run_memory_review" => {
            json_result(learning::run_memory_review_exec(app, parse_args(arguments)?).await)
        }
        "list_learning_suggestions" => json_result(learning::list_learning_suggestions_exec(
            app,
            parse_args(arguments)?,
        )),
        "apply_learning_suggestion" => json_result(learning::apply_learning_suggestion_exec(
            app,
            parse_args(arguments)?,
        )),
        "dismiss_learning_suggestion" => json_result(learning::dismiss_learning_suggestion_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_project_memories" => json_result(learning::list_project_memories_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_project_memory" => json_result(learning::save_project_memory_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_context_graph" => json_result(learning::get_context_graph_exec(
            app,
            parse_args(arguments)?,
        )),
        "memory_graph_query" => json_result(learning::memory_graph_query_exec(
            app,
            parse_args(arguments)?,
        )),
        "memory_graph_save" => json_result(learning::memory_graph_save_exec(
            app,
            parse_args(arguments)?,
        )),

        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}

#[cfg(test)]
#[path = "../../../tests/agent_settings_tests.rs"]
mod agent_settings_tests;

#[cfg(test)]
#[path = "../../../tests/dispatcher_security_tests.rs"]
mod dispatcher_security_tests;
