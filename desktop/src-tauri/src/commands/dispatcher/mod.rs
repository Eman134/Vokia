use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::events::Agent;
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
    pub description: &'static str,
    pub when_to_use: &'static str,
    pub policy: CommandPolicy,
    pub schema: fn() -> Value,
}

const UI_ONLY_ERROR: &str = "Comando exclusivo da interface gráfica (não disponível via MCP/CLI).";
const USER_ONLY_ERROR: &str =
    "Comando restrito ao usuário (não disponível para agentes via MCP/CLI); peça ao usuário pela interface.";
pub(crate) const APP_PREFIX: &str = "app:";

const fn exposed(
    domain: &'static str,
    name: &'static str,
    description: &'static str,
    when_to_use: &'static str,
    schema: fn() -> Value,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description,
        when_to_use,
        policy: default_policy_for(name),
        schema,
    }
}

const fn user_only(
    domain: &'static str,
    name: &'static str,
    description: &'static str,
    when_to_use: &'static str,
    schema: fn() -> Value,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description,
        when_to_use,
        policy: CommandPolicy::UserOnly,
        schema,
    }
}

const fn confirm_by_user(
    domain: &'static str,
    name: &'static str,
    description: &'static str,
    when_to_use: &'static str,
    schema: fn() -> Value,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description,
        when_to_use,
        policy: CommandPolicy::ConfirmByUser,
        schema,
    }
}

const fn ui_only(
    domain: &'static str,
    name: &'static str,
    description: &'static str,
) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        description,
        when_to_use: "",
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
    exposed("team", "cli_problem", "Problema detectado ao localizar a CLI do Claude, se houver.", "Para diagnosticar por que nenhum agente consegue rodar: devolve o problema ao localizar a CLI do Claude, ou nada se estiver tudo certo.", empty_object_schema),
    exposed("team", "recheck_cli", "Localiza de novo a CLI padrão (Claude) sem reiniciar o app e devolve o problema, ou nada se estiver tudo certo. Para o estado de todos os provedores use check_provider_status.", "Depois de instalar ou logar a CLI padrão: reexecuta a localização e devolve { reason, details, fixCommand }, ou nada se a CLI está pronta.", empty_object_schema),
    exposed("team", "send_request", "Envia um pedido de texto a um agente de um projeto. Parâmetros: projectId, to, text; opcionais: itemId, channelId, attachments, steer (boolean para corrigir um turno ativo sem esperar o término), userAuthored (boolean; true só para texto digitado pelo usuário, que vira o pedido literal do card criado ou atualizado no turno).", "Para enviar um pedido a um agente em nome do usuário. Exige o projeto e o agente destino; use depois de conferir o projeto com list_projects.", empty_object_schema),
    user_only("team", "answer_permission", "Responde a um pedido de permissão pendente. Parâmetros: id, allow, always, root (opcional; com always grava a regra do comando raiz \"<raiz> *\" e vale para qualquer argumento), reason (opcional, só na negação).", "Para aprovar ou negar um pedido de permissão pendente de uma ferramenta; precisa do id do pedido.", empty_object_schema),
    user_only("team", "answer_decision", "Responde a uma decisão pendente do fluxo.", "Para responder uma decisão pendente pedida ao usuário; precisa do id da decisão e do texto da resposta.", empty_object_schema),
    user_only("team", "dismiss_decision", "Ignora/descarta uma decisão pendente do fluxo sem enviar resposta ao agente.", "Para descartar uma decisão pendente que não precisa de resposta (id).", schema_dismiss_decision),
    exposed("team", "list_agent_pauses", "Lista os agentes pausados por projeto.", "Para saber quais agentes estão pausados em cada projeto antes de delegar trabalho.", empty_object_schema),
    exposed("team", "list_interrupted_runs", "Lista as execuções interrompidas.", "Para ver execuções interrompidas que ainda podem ser retomadas ou descartadas.", empty_object_schema),
    exposed("team", "resume_interrupted_run", "Retoma uma execução interrompida de onde parou, sem reenviar o pedido: entrega ao agente original (ou ao Ember, se já houve delegações) o estado parcial com delegações, mensagens e ferramentas já registradas. Parâmetro: id (de list_interrupted_runs). Devolve o RequestOutcome.", "Para continuar uma execução interrompida; liste antes com list_interrupted_runs e use o id dela.", empty_object_schema),
    exposed("team", "discard_interrupted_run", "Descarta uma execução interrompida.", "Para abandonar uma execução interrompida que não deve mais continuar.", empty_object_schema),
    exposed("team", "set_agent_paused", "Pausa ou retoma um agente em um projeto.", "Para pausar ou retomar um agente em um projeto sem excluí-lo.", empty_object_schema),
    exposed("team", "stop_agent_turn", "Interrompe o turno em andamento de um agente sem pausá-lo.", "Para parar imediatamente o pensamento/execução atual de um agente (projectId, agent, itemId opcional).", schema_stop_agent_turn),
    exposed("team", "request_target", "Diz qual instância do agente atenderia um pedido agora e se ela está ocupada. Parâmetros: projectId, to; opcional: itemId (o card fica com a instância que já o executa). Devolve { agent, busy }; busy true quer dizer que o pedido entraria na fila dessa instância.", "Para decidir entre enviar já, corrigir o turno ativo (send_request com steer) ou deixar o pedido pendente na fila.", empty_object_schema),
    exposed("team", "list_queued_requests", "Lista os pedidos persistidos na fila de entrada.", "Para consultar os pedidos aguardando envio na fila.", empty_object_schema),
    exposed("team", "enqueue_queued_request", "Adiciona um pedido na fila persistida. Parâmetros: projectId, to, text, channelId (opcional), itemId (opcional), attachments (opcional), userAuthored (opcional, true só para texto digitado pelo usuário).", "Para enfileirar um pedido persistido no banco.", empty_object_schema),
    exposed("team", "ask_btw", "Faz uma pergunta rápida (/btw) sem ferramentas, sem entrar na fila e sem interromper o turno ativo. Parâmetros: question, agent (opcional), projectId (opcional).", "Para responder dúvidas rápidas em paralelo durante uma tarefa.", schema_ask_btw),
    exposed("team", "update_queued_request", "Atualiza o texto de um pedido na fila. Parâmetros: id, text.", "Para editar um pedido ainda na fila.", empty_object_schema),
    exposed("team", "move_queued_request", "Move um pedido na fila para cima ou para baixo. Parâmetros: id, direction ('up' ou 'down').", "Para reordenar a fila de pedidos.", empty_object_schema),
    exposed("team", "remove_queued_request", "Remove um pedido da fila persistida. Parâmetro: id.", "Para cancelar ou remover um pedido da fila.", empty_object_schema),
    exposed("team", "check_connection", "Verifica se o provedor padrão está acessível.", "Para verificar se o provedor padrão responde antes de culpar o agente por uma falha.", empty_object_schema),
    exposed("team", "agent_console", "Devolve o console recente de um agente em um projeto.", "Para inspecionar as últimas linhas do console de um agente em um projeto ao investigar um erro.", empty_object_schema),
    exposed("projects", "list_projects", "Lista os projetos.", "Para descobrir os projetos e seus ids; use antes de qualquer comando que peça projectId.", empty_object_schema),
    user_only("projects", "select_project", "Seleciona o projeto ativo.", "Para trocar o projeto ativo do usuário; use só quando o usuário pedir.", empty_object_schema),
    ui_only("projects", "pick_folder", "Abre o seletor de pasta do sistema."),
    ui_only("permissions", "set_execution_mode", "Define o modo de execução de um projeto: manual, planejamento, auto ou bypass (só a interface)."),
    exposed("usage", "get_economy_level", "Devolve o modo econômico do app inteiro: { level: \"normal\"|\"economic\", auto: \"ask\"|\"on\"|\"off\", engagedByAuto }. Sem parâmetros.", "Para saber se o app está poupando cota (tetos de modelo e esforço, paralelismo, instâncias, worktree e contexto, configuráveis em get_economy_config) e se isso foi ligado automaticamente.", empty_object_schema),
    exposed("usage", "get_economy_config", "Devolve o que o modo Econômico muda: { tierCap, effortCap, agents: { <agentId>: { exempt, tierCap, effortCap } }, maxParallel, maxInstances, turnGapSecs, memoryContextChars, worktreePolicy }. Sem parâmetros.", "Para ver os tetos do modo Econômico antes de alterá-los.", empty_object_schema),
    exposed("usage", "set_economy_config", "Grava a configuração do modo Econômico. Parâmetro: config (o objeto completo de get_economy_config). tierCap: basic|intermediate|advanced ou null; effortCap: low|medium|high|xhigh|max ou null; agents: exceções por agente (exempt ignora o modo); maxParallel e maxInstances: inteiros >= 1 ou null; turnGapSecs: segundos entre turnos; memoryContextChars: 400 a 2200; worktreePolicy: \"paralelo\", \"nunca\" ou null (mantém a política do mapa). Vale só enquanto o nível for Econômico.", "Para ajustar quanto o modo Econômico poupa, em cima do time e do mapa que a pessoa montou.", schema_set_economy_config),
    exposed("usage", "set_economy_level", "Define o modo econômico do app inteiro. Parâmetro: level (\"normal\" ou \"economic\"). Devolve o mesmo que get_economy_level. A escolha manual não volta sozinha a Normal quando a cota renova.", "Para poupar cota quando o limite de um provedor está perto, ou para voltar ao desempenho normal.", schema_set_economy_level),
    exposed("usage", "get_advisor_config", "Devolve a configuração do Advisor: { defaults, projects } com { mode: \"off\"|\"ask\"|\"auto\", triage, review, reevaluate, handoffQa, lightTier, consultTier, maxConsultsPerStep }; projects é indexado pelo id do projeto e herda defaults quando ausente. Sem parâmetros.", "Para ver se o Advisor está ligado num projeto e o que ele faz (triagem, revisão, reavaliação, QA na passagem de etapa).", empty_object_schema),
    exposed("providers", "list_mcp_catalog", "Lista o catálogo embutido de servidores MCP conhecidos: id, name, category, transport (http|stdio), url ou command+args, secrets pedidos, extraArg, local (funciona sem rede), oauthOnly (ainda não conectável) e docs. Sem parâmetros.", "Para saber que servidores MCP de terceiros o Vokia sabe conectar.", empty_object_schema),
    exposed("providers", "list_mcp_connections", "Lista os servidores MCP de terceiros conectados: { servers: [{ id, name, transport, url|command+args, defaultEnabled, consentedAt, secretKeys, secretsSaved }], projects } onde projects[projectId][id] é \"on\" ou \"off\" (ausente herda defaultEnabled). Nunca devolve valores de segredo. Sem parâmetros.", "Para ver quais MCPs de terceiros estão conectados e em quais projetos valem.", empty_object_schema),
    ui_only("providers", "save_mcp_connection", "Conecta ou edita um servidor MCP de terceiros, com segredos e consentimento (só a interface)."),
    ui_only("providers", "remove_mcp_connection", "Remove um servidor MCP de terceiros e seus segredos (só a interface)."),
    ui_only("providers", "set_mcp_project_enabled", "Liga ou desliga um servidor MCP num projeto (só a interface)."),
    ui_only("providers", "test_mcp_connection", "Abre o servidor MCP e lista suas ferramentas (só a interface)."),
    ui_only("providers", "import_mcp_json", "Lê um .mcp.json e devolve rascunhos de conexão (só a interface)."),
    exposed("usage", "set_advisor_config", "Altera a configuração do Advisor. Parâmetros: projectId (omitido altera o padrão do app) e settings (mesmo formato de defaults; omitido com projectId devolve o projeto ao padrão). Devolve a configuração salva.", "Para ligar, desligar ou ajustar o Advisor (perguntar ou automático) num projeto, ou mudar o padrão do app.", schema_set_advisor_config),
    exposed("usage", "ask_advisor", "Consulta o Advisor (parecer curto de um modelo mais forte). Sem descrever o problema: o Vokia envia o card, plano, critérios e atividade. Parâmetros: itemId (card em andamento, recomendado), question (foco opcional) e projectId (opcional para agentes). Devolve o parecer (seguir|ajustar|escalar + passos). É recomendação: pese, mas adapte se a evidência do código divergir; se discordar com um dado novo, consulte de novo. Consulte antes de começar trabalho grande, antes de declarar pronto, quando travar e antes de mudar de abordagem. Há limite de consultas por card; falha se o Advisor estiver desligado no projeto.", "Para pedir orientação ao Advisor em checkpoints da tarefa.", schema_ask_advisor),
    exposed("usage", "get_routing_table", "Devolve a tabela de roteamento de modelo por classe de etapa: { enabled, research, simple, standard, complex }, cada classe com { tier: \"basic\"|\"intermediate\"|\"advanced\"|null, effort: string|null }. Sem parâmetros.", "Para ver que nível de modelo e esforço cada tipo de etapa recebe (pesquisa e etapa simples usam o modelo leve; etapa grande usa o avançado).", empty_object_schema),
    exposed("usage", "set_routing_table", "Substitui a tabela de roteamento de modelo por classe de etapa. Parâmetro: table (mesmo formato de get_routing_table; tier null mantém o modelo configurado no agente). Devolve a tabela salva.", "Para ajustar quanto cada tipo de etapa gasta de cota, ou desligar o roteamento com enabled=false.", schema_set_routing_table),
    exposed("usage", "set_step_model", "Troca o nível de modelo e o esforço de raciocínio de um agente num card até voltar ao automático. Parâmetros: projectId, itemId, agent, tier (\"basic\"|\"intermediate\"|\"advanced\") e effort (\"low\"|\"medium\"|\"high\"|\"xhigh\"|\"max\"); cada um é opcional e, com os dois omitidos ou null, a etapa volta ao roteamento automático.", "Para forçar um modelo mais forte ou mais barato, ou mais ou menos raciocínio, numa etapa específica, sem mexer na configuração do agente.", schema_set_step_model),
    exposed("permissions", "get_execution_mode", "Devolve o modo de execução de um projeto: manual, planejamento, auto ou bypass. Parâmetro: projectId.", "Para saber como o projeto trata os pedidos de permissão dos agentes (perguntando, só lendo, aprovando o seguro ou aprovando tudo).", schema_project_id),
    exposed("projects", "inspect_folder", "Inspeciona uma pasta local para criar um projeto.", "Para ver o que há numa pasta local antes de criar um projeto a partir dela.", empty_object_schema),
    exposed("projects", "inspect_github_repo", "Inspeciona um repositório do GitHub para criar um projeto.", "Para validar um repositório do GitHub antes de criar um projeto a partir dele.", empty_object_schema),
    user_only("projects", "create_project", "Cria um projeto.", "Para criar um projeto novo, depois de inspecionar a pasta ou o repositório.", empty_object_schema),
    user_only("projects", "update_project", "Edita um projeto.", "Para alterar dados de um projeto existente (nome, cor, ícone etc.); precisa do id.", empty_object_schema),
    user_only("projects", "delete_project", "Exclui um projeto.", "Para excluir um projeto e seus dados; ação destrutiva, confirme com o usuário antes.", empty_object_schema),
    user_only("projects", "pin_project", "Fixa ou desafixa um projeto.", "Para fixar um projeto como padrão do orquestrador ou desafixar.", empty_object_schema),
    confirm_by_user("projects", "clear_conversation", "Apaga a conversa de um projeto.", "Para apagar a conversa de um projeto; ação destrutiva, exige confirmação do usuário.", empty_object_schema),
    exposed("projects", "load_history", "Carrega o histórico de eventos de um projeto (mensagens incluem channelId e itemId quando vinculados).", "Para ler o histórico de eventos de um projeto ao reconstruir o contexto.", empty_object_schema),
    exposed("projects", "load_history_page", "Carrega uma página do histórico de um projeto filtrada por escopo (all|general|channel|thread|agent) com cursor beforeId e limit.", "Para paginar mensagens antigas de um canal, thread ou DM sem perder mensagens além do limite global.", empty_object_schema),
    exposed("projects", "load_thread_summaries", "Devolve o resumo de atividade das threads de um projeto (itemId, lastActivity, messageCount, exchangeCount, participants). Parâmetro: projectId.", "Para listar e ordenar threads recentes sem carregar o texto completo do histórico.", schema_project_id),
    user_only("projects", "set_permission_level", "Define o nível de permissão de um projeto.", "Para mudar o nível de permissão dos agentes em um projeto; recusa se houver fluxo em andamento.", empty_object_schema),
    exposed("projects", "list_permission_rules", "Lista as regras de permissão de um projeto.", "Para ver as regras de permissão já gravadas em um projeto.", empty_object_schema),
    user_only("projects", "delete_permission_rule", "Remove uma regra de permissão de um projeto.", "Para remover uma regra de permissão gravada; precisa da ferramenta e do comando exatos.", empty_object_schema),
    exposed("channels", "list_channels", "Lista os canais de um projeto.", "Para ver os canais de um projeto e seus membros.", schema_project_id),
    exposed("channels", "create_channel", "Cria um canal em um projeto.", "Para criar um canal com pelo menos 2 agentes; o nome usa 2 a 32 letras minúsculas, números ou hífen.", schema_create_channel),
    exposed("channels", "update_channel", "Edita o nome e os agentes de um canal.", "Para renomear um canal ou mudar seus membros; precisa do projectId e do id do canal.", schema_update_channel),
    confirm_by_user("channels", "delete_channel", "Exclui um canal de um projeto.", "Para excluir um canal de um projeto; ação destrutiva, exige confirmação do usuário.", schema_delete_channel),
    exposed("backlog", "list_backlog", "Lista o backlog de um projeto.", "Para ver todos os cards de um projeto com as colunas; use projectId de list_projects.", empty_object_schema),
    exposed("backlog", "save_backlog_item", "Grava um item do backlog.", "Para gravar um card completo já existente; prefira create_backlog_item para criar.", empty_object_schema),
    exposed("backlog", "create_backlog_item", "Cria um card no backlog.", "Para criar um card no backlog de um projeto com título e descrição.", empty_object_schema),
    exposed("backlog", "create_request_from_proposal", "Cria um card de origem agente a partir de uma proposta.", "Para transformar uma proposta de um agente em card de origem agente; título repetido é recusado.", empty_object_schema),
    exposed("backlog", "move_backlog_item", "Move um item do backlog para outra coluna.", "Para mover um card de coluna; as colunas válidas são as do quadro, e Done só o usuário conclui.", empty_object_schema),
    exposed("backlog", "reorder_backlog_column", "Reordena os cards de uma coluna do backlog.", "Para definir a ordem dos cards dentro de uma coluna (projectId, column, itemIds).", empty_object_schema),
    exposed("backlog", "set_item_priority", "Define ou limpa a prioridade de um item do backlog.", "Para definir a prioridade de um card (projectId, itemId, priority: Baixa|Média|Alta|Urgente ou vazio para limpar).", empty_object_schema),
    exposed("backlog", "set_item_effort", "Define ou limpa o esforço Fibonacci de um item do backlog.", "Para definir o esforço de um card (projectId, itemId, effort: 1|2|3|5|8|13 ou null para limpar).", empty_object_schema),
    exposed("tasks", "get_task_card", "Devolve o card vivo de uma execução de card: { execution { id, startedAt, endedAt, outcome, pauseRequested, error }, phase (fila|executando|pausando|pausada|aguardando_voce|revisao|concluida|parada|falhou), title, column, criteriaDone, criteriaTotal, stages [{ id, title, who, column, state, reviewGate }], active [{ agent, itemId, state }], decisions (pedidas ao usuário na execução, com resolvedAt/answer), artifacts, milestones [{ itemId, text, at }] } ou null se o card nunca executou. Parâmetros: projectId, itemId (card ou etapa; a etapa resolve para o card pai), executionId (opcional; padrão: a mais recente).", "Para acompanhar em que pé está a execução de um card, o que espera o usuário e o que já foi entregue.", schema_task_card),
    exposed("tasks", "list_task_cards", "Lista os cards vivos de todas as execuções de um card, da mais antiga à mais recente (mesmo formato de get_task_card). Parâmetros: projectId, itemId.", "Para ver o histórico de execuções de um card.", schema_task_run),
    exposed("tasks", "pause_task_run", "Pede pausa na execução em andamento de um card: o turno atual termina, e a próxima etapa, delegação ou junção fica segurada até resume_task_run. Parâmetros: projectId, itemId. Devolve a execução. Falha se o card não está em andamento.", "Para segurar a execução de um card depois do passo atual, sem perder o progresso.", schema_task_run),
    exposed("tasks", "resume_task_run", "Retoma a execução pausada de um card, reenviando o que ficou segurado. Parâmetros: projectId, itemId. Devolve a execução.", "Para continuar um card pausado com pause_task_run.", schema_task_run),
    exposed("tasks", "set_stage_review_gate", "Liga ou desliga o ponto de revisão de uma etapa de plano (id plano-<card>.<n>): ao concluir, a etapa espera o usuário aprovar (\"Aprovar\") ou pedir ajuste (\"Ajustar: <motivo>\") via answer_decision antes de liberar as próximas. Parâmetros: projectId, stageId, enabled. Devolve o card da etapa.", "Para o usuário revisar um entregável intermediário (roteiro, layout) antes de o plano seguir.", schema_stage_review_gate),
    exposed("tasks", "list_pending_decisions", "Lista as decisões pendentes pedidas ao usuário (sobrevivem ao reinício do app): [{ id, agent, kind, title, detail, options, projectId, itemId, channelId }]. Parâmetro opcional: projectId. Responda com answer_decision.", "Para saber o que está esperando o usuário antes de responder com answer_decision.", schema_optional_project_id),
    exposed("tasks", "list_item_artifacts", "Lista os artefatos gerados durante as execuções de um card: [{ id, kind, title, summary, filePath, author, itemId, executionId, createdAt, updatedAt }]. Parâmetros: projectId, itemId, executionId (opcional).", "Para ver o que um card já entregou (documentos, vídeos, PDFs).", schema_task_card),
    exposed("backlog", "return_task", "Devolve uma task concluída ao líder com um motivo.", "Para devolver ao líder uma task concluída com um motivo obrigatório; o card volta a In progress.", empty_object_schema),
    exposed("backlog", "stop_task_run", "Interrompe a execução, fila ou delegação ativa de um card.", "Para parar imediatamente uma task em andamento (projectId, itemId) e devolvê-la para Ready.", empty_object_schema),
    exposed("backlog", "save_item_plan", "Grava o plano de um item do backlog (proposal no protocolo #plano-pronto com #lote, que é o formato recomendado; qualquer texto é aceito).", "Para gravar o plano de execução de um card.", schema_save_item_plan),
    exposed("backlog", "add_backlog_label", "Adiciona um rótulo a um item do backlog.", "Para marcar um card com um rótulo.", empty_object_schema),
    exposed("backlog", "remove_backlog_label", "Remove um rótulo de um item do backlog.", "Para tirar um rótulo de um card.", empty_object_schema),
    exposed("backlog", "link_git_ref", "Vincula um commit, branch ou PR a um card do backlog. Parâmetros: projectId, itemId, kind (commit|branch|pr), refId, label (opcional), url (opcional). Devolve o Link criado.", "Para associar um commit, branch ou PR a um card sem duplicar vínculos.", schema_link_git_ref),
    exposed("backlog", "unlink_git_ref", "Remove um vínculo Git de um card do backlog. Parâmetros: projectId, itemId, linkId.", "Para desvincular um commit, branch ou PR de um card pelo linkId (ex.: commit:abc1234).", schema_unlink_git_ref),
    exposed("backlog", "list_git_refs", "Lista branches e commits recentes do repositório Git do projeto. Parâmetros: projectId, limit (opcional, padrão 20, máx 100).", "Para consultar referências Git disponíveis no projeto antes de vincular a um card.", schema_list_git_refs),
    exposed("backlog", "set_backlog_responsible", "Define ou troca o agente responsável por um item do backlog.", "Para definir ou trocar o responsável de um card (projectId, itemId, agent); o agente precisa existir no elenco. Trocar um responsável já definido cabe ao Ember ou ao responsável atual; indicar o próprio responsável não faz nada.", empty_object_schema),
    exposed("backlog", "archive_backlog_item", "Arquiva um item do backlog.", "Para arquivar um card que saiu de uso sem apagá-lo.", empty_object_schema),
    exposed("backlog", "restore_backlog_item", "Restaura um item arquivado do backlog.", "Para trazer de volta um card arquivado.", empty_object_schema),
    exposed("backlog", "list_archived_backlog_items", "Lista os itens arquivados de um projeto.", "Para consultar os cards arquivados de um projeto; parâmetro projectId.", schema_project_id),
    confirm_by_user("backlog", "delete_backlog_item", "Exclui um item do backlog.", "Para excluir um card definitivamente; ação destrutiva, exige confirmação do usuário.", empty_object_schema),
    exposed("backlog", "list_sprints", "Lista as sprints/milestones de um projeto com totalItems e doneItems.", "Para consultar as sprints planejadas, ativa e encerradas de um projeto; parâmetro projectId.", schema_project_id),
    exposed("backlog", "create_sprint", "Cria uma sprint/milestone no projeto. Parâmetros: projectId, name (1..120), goal (opcional), startsAt/endsAt (epoch ms opcionais), status (planejada|ativa|encerrada, padrão planejada).", "Para criar uma sprint ou milestone no projeto; apenas uma sprint pode ficar ativa por projeto.", schema_create_sprint),
    exposed("backlog", "update_sprint", "Atualiza uma sprint/milestone existente. Parâmetros: projectId, id, e campos opcionais name, goal, startsAt, endsAt, status.", "Para renomear, ajustar período/objetivo ou ativar uma sprint.", schema_update_sprint),
    exposed("backlog", "close_sprint", "Encerra uma sprint/milestone e opcionalmente migra cards pendentes. Parâmetros: projectId, id, movePendingToSprintId (opcional).", "Para encerrar uma sprint; se movePendingToSprintId for informado, move os cards top-level não concluídos e não arquivados para outra sprint não encerrada.", schema_close_sprint),
    confirm_by_user("backlog", "delete_sprint", "Exclui uma sprint/milestone e desvincula seus cards. Parâmetros: projectId, id.", "Para excluir uma sprint do projeto limpando sprintId dos cards vinculados; exige confirmação do usuário.", schema_delete_sprint),
    exposed("backlog", "set_item_sprint", "Vincula ou desvincula um card do backlog a uma sprint. Parâmetros: projectId, itemId, sprintId (vazio ou null desvincula).", "Para associar um card a uma sprint planejada/ativa ou removê-lo da sprint.", schema_set_item_sprint),
    exposed("artifacts", "list_artifact_kinds", "Lista os tipos de artefato livre com rótulo, descrição e template Markdown.", "Para descobrir os tipos válidos e o template de cada um antes de criar um artefato.", empty_object_schema),
    exposed("artifacts", "list_artifacts", "Lista os artefatos de um projeto (planos, documentos e arquivos). Parâmetro: projectId. Devolve id, kind, title, summary, filePath, tags, author, itemId e updatedAt.", "Para ver tudo o que existe de artefato num projeto, sem o corpo; leia um deles com get_artifact.", schema_project_id),
    exposed("artifacts", "get_artifact", "Lê um artefato por id. Parâmetros: projectId, id. Devolve o plano com critérios (id plano-*) ou o documento/arquivo com filePath e corpo em Markdown.", "Para ler o conteúdo completo de um artefato antes de editá-lo ou de usá-lo como contexto.", schema_artifact_ref),
    exposed("artifacts", "create_artifact", "Cria um artefato livre. kind: documento|especificacao|checklist|arquitetura|decisao|arquivo; body em Markdown; filePath para referenciar qualquer arquivo local (obrigatório em kind='arquivo'). Devolve o artefato com id <kind>-<n>.", "Para registrar uma especificação, decisão, checklist, arquitetura, documento ou arquivo gerado (vídeo, imagem, áudio, PDF, etc.) como artefato do projeto.", schema_artifact_create),
    exposed("artifacts", "update_artifact", "Edita título, resumo, corpo, filePath ou tags de um artefato livre. Parâmetros: projectId, id e ao menos um campo; expectedUpdatedAt recusa a gravação se outro alterou antes. Planos (plano-*) são só leitura.", "Para corrigir ou completar um artefato existente; leia antes com get_artifact e envie expectedUpdatedAt para não sobrescrever uma edição alheia.", schema_artifact_update),
    confirm_by_user("artifacts", "delete_artifact", "Exclui um artefato livre ou um plano. Parâmetros: projectId, id. Plano (plano-*) é excluído com cascade: apaga também as etapas (cards plano-*.n) e os vínculos do card com o plano.", "Para remover um artefato ou plano que não serve mais; ação destrutiva e irreversível, exige confirmação do usuário.", schema_artifact_ref),
    exposed("artifacts", "set_artifact_check", "Marca ou desmarca um item de checklist do corpo de um artefato. Parâmetros: projectId, id, index (0 é o primeiro \"- [ ]\" fora de blocos de código), done. Devolve o artefato.", "Para acompanhar a entrega de um checklist item a item sem reescrever o corpo inteiro.", schema_artifact_check),
    exposed("artifacts", "set_artifact_criterion", "Marca ou desmarca um critério de aceite de um plano. Parâmetros: projectId, artifactId, criterionId, done.", "Para marcar um critério de aceite de um plano (artefato plano-*) como cumprido ou pendente.", schema_set_artifact_criterion),
    exposed("artifacts", "update_item_plan", "Reescreve o texto de um plano proposto ou aceito (protocolo #plano-pronto, #lote, #roteiro...). Parâmetros: projectId, itemId, proposal e expectedUpdatedAt opcional. Mantém os critérios já marcados e, no plano aceito, atualiza, cria ou arquiva as etapas. Devolve o plano.", "Para corrigir um plano sem refazê-lo: leia antes com get_artifact (id plano-<card>), envie o texto completo e o updatedAt lido em expectedUpdatedAt. Recusa remover etapa já iniciada.", schema_update_item_plan),
    exposed("artifacts", "import_plan", "Importa um plano pronto no protocolo do Vokia como um card novo com plano proposto. Parâmetros: projectId, title, proposal (qualquer texto; com #lote vira etapas) e author opcional. Devolve o card criado.", "Para trazer para o Vokia um plano já escrito (por exemplo, exportado de outro projeto). Texto livre é aceito como está; para ganhar etapas, escreva no protocolo do Vokia.", schema_import_plan),
    ui_only("artifacts", "save_plan_markdown", "Salva o plano em Markdown num arquivo escolhido pelo usuário."),
    ui_only("artifacts", "pick_plan_file", "Abre o seletor de arquivo para importar um plano em Markdown ou texto."),
    ui_only("artifacts", "pick_artifact_file", "Abre o seletor de arquivo para vincular um arquivo local a um artefato."),
    ui_only("artifacts", "open_artifact_file", "Abre o arquivo local referenciado por um artefato no aplicativo padrão do sistema."),
    ui_only("artifacts", "reveal_artifact_file", "Mostra o arquivo local referenciado por um artefato no gerenciador de arquivos."),
    ui_only("attachments", "pick_attachment_files", "Abre o seletor de arquivos para anexos."),
    exposed("attachments", "save_attachment_files", "Salva arquivos locais como anexos de um projeto.", "Para anexar arquivos locais a um projeto a partir de caminhos no disco.", empty_object_schema),
    ui_only("attachments", "save_attachment_bytes", "Salva anexo enviado como bytes pela interface."),
    exposed("attachments", "discard_attachment", "Descarta um anexo de um projeto.", "Para remover um anexo que não será enviado.", empty_object_schema),
    exposed("attachments", "read_attachment_preview", "Lê uma imagem da pasta de anexos do Vokia e devolve como data URL (base64). Parâmetro: path.", "Para carregar a miniatura de uma imagem anexada validando que o caminho pertence à pasta de anexos.", schema_read_attachment_preview),
    exposed("agents", "list_agents", "Lista o elenco de agentes.", "Para ver o elenco completo de agentes com papel, título, descrição, provedor, modelo, cor do chat, pastas extras e modo de notificação.", empty_object_schema),
    exposed("agents", "available_providers", "Lista os provedores instalados na máquina.", "Para saber quais provedores têm a CLI instalada na máquina antes de configurar um agente.", empty_object_schema),
    user_only("agents", "create_agent", "Cria um agente.", "Para criar um agente novo (draft aceita cli, model, modelTier, reasoningEffort, followDefaultLlm, fallback, title, description, chatColor, extraDirs, notificationMode, backupMode); o papel precisa existir (veja role_list) e o provedor, estar configurado.", schema_draft),
    user_only("agents", "update_agent", "Edita um agente.", "Para alterar nome, papel, provedor, modelo, esforço de raciocínio (reasoningEffort), title, description, chatColor, extraDirs, notificationMode ou backupMode de um agente existente.", schema_id_draft),
    user_only("agents", "delete_agent", "Exclui um agente.", "Para excluir um agente; os cards dele passam ao Ember. Confirme com o usuário.", schema_id),
    user_only("agents", "set_agent_instructions", "Define as instruções de um agente.", "Para trocar as instruções extras de um agente; a sessão dele é reiniciada.", schema_set_agent_instructions),
    exposed("agents", "list_temporary_overrides", "Lista as trocas temporárias de LLM.", "Para ver as trocas temporárias de LLM em vigor.", empty_object_schema),
    exposed("agents", "set_temporary_override", "Aplica uma troca temporária de LLM a um agente.", "Para forçar um agente a usar outro provedor ou modelo por um tempo, por exemplo ao bater limite de uso.", schema_set_temporary_override),
    exposed("agents", "clear_temporary_override", "Remove a troca temporária de LLM de um agente.", "Para devolver um agente ao provedor e modelo originais.", schema_agent),
    exposed("agents", "clear_all_temporary_overrides", "Remove todas as trocas temporárias de LLM.", "Para desfazer todas as trocas temporárias de LLM de uma vez.", empty_object_schema),
    user_only("agents", "update_builtin_llm", "Atualiza o LLM de um agente embutido. Parâmetros: agent (\"ember\"|\"advisor\"), cli, modelTier, model, reasoningEffort, fallback, followDefaultLlm (true segue o provedor principal).", "Para mudar o LLM do Ember ou do Advisor e a lista de fallback; o Ember exige provedor com ferramentas.", schema_update_builtin_llm),
    exposed("roles", "role_list", "Lista os papéis.", "Para ver os papéis disponíveis antes de criar ou editar um agente.", empty_object_schema),
    exposed("roles", "role_create", "Cria um papel.", "Para criar um papel novo com nome, descrição e instruções.", schema_role_create),
    exposed("roles", "role_update", "Edita um papel.", "Para editar um papel existente; precisa do id.", schema_id_edit),
    user_only("roles", "role_delete", "Exclui um papel.", "Para excluir um papel; recusado se algum agente ainda o usa.", schema_id),
    exposed("orchestration", "get_orchestration", "Devolve a orquestração (camadas, times e posições).", "Para ler camadas, times, líderes e posições da orquestração antes de alterá-la.", empty_object_schema),
    exposed("orchestration", "save_layer", "Grava uma camada da orquestração.", "Para criar ou editar uma camada da orquestração.", schema_draft),
    user_only("orchestration", "delete_layer", "Exclui uma camada da orquestração.", "Para excluir uma camada da orquestração.", schema_id),
    exposed("orchestration", "reorder_layers", "Reordena as camadas da orquestração.", "Para mudar a ordem das camadas; passe todos os ids na nova ordem.", schema_reorder_layers),
    exposed("orchestration", "save_team", "Grava um time da orquestração.", "Para criar ou editar um time, com líder opcional que precisa estar no elenco.", schema_save_team),
    user_only("orchestration", "delete_team", "Exclui um time da orquestração.", "Para excluir um time; os cards dos agentes dele passam ao Ember.", schema_id),
    exposed("orchestration", "place_agent", "Posiciona um agente na orquestração.", "Para posicionar um agente em uma camada ou time da orquestração.", schema_draft),
    exposed("orchestration", "unplace_agent", "Remove a posição de um agente na orquestração.", "Para tirar um agente da orquestração sem excluí-lo.", schema_unplace_agent),
    exposed("orchestration", "save_team_flow", "Grava o fluxo de um time.", "Para gravar de uma vez a estrutura do fluxo de um time (agentes, gateways e ligações); fluxo inválido volta com a lista de problemas.", schema_save_team_flow),
    exposed("orchestration", "set_final_validation", "Define o modo de validação final de um time.", "Para definir como o time faz a validação final de uma task.", schema_set_final_validation),
    exposed("orchestration", "set_judge_full_flow", "Liga ou desliga o julgamento de fluxo do líder de um time (args: teamId, enabled). Ligado, o líder escreve #fluxo completo|motivo ou #fluxo reduzido|motivo antes de delegar uma task nova, e o reduzido pula a camada de Revisão.", "Para deixar o líder do time escolher entre o fluxo completo e o reduzido em cada task.", schema_set_judge_full_flow),
    exposed("orchestration", "save_orchestration_settings", "Grava as configurações da orquestração.", "Para gravar os limites e opções gerais da orquestração.", schema_save_orchestration_settings),
    exposed("orchestration", "list_agent_activity", "Lista as execuções em andamento por agente.", "Para ver o que cada agente está executando agora em todos os projetos.", empty_object_schema),
    exposed("orchestration", "queue_metrics", "Devolve métricas em tempo real de instâncias ativas, filas por agente e delegações aguardando vaga/worktree/pausa.", "Para diagnosticar gargalos, tempos de espera (waitMs) e filas da orquestração.", empty_object_schema),
    exposed("orchestration", "list_agent_copies", "Lista as réplicas de agentes em execução em um projeto.", "Para ver as réplicas de agentes em execução em um projeto e os cards delas.", schema_project_id),
    exposed("orchestration", "list_orch_events", "Lista os eventos append-only da orquestração de um projeto (filtráveis por itemId, beforeId e limit).", "Para auditar transições de fluxo, decisões e encerramentos registrados no banco.", schema_project_id),
    exposed("orchestration", "list_turn_checkpoints", "Lista os checkpoints Git ocultos (refs/vokia/<card>/<turno>) gravados no repositório do projeto.", "Para inspecionar pontos de restauração gravados antes de turnos dos agentes.", schema_project_id),
    exposed("orchestration", "create_turn_checkpoint", "Grava um checkpoint Git oculto (refs/vokia/<card>/<turno>) com o estado atual do working tree sem alterar HEAD.", "Para criar um ponto de restauração antes de mudanças arriscadas em um card.", empty_object_schema),
    confirm_by_user("orchestration", "restore_turn_checkpoint", "Restaura o working tree do projeto para um checkpoint refs/vokia/... (salva backup antes); exige confirmação do usuário.", "Para desfazer mudanças de um turno voltando ao checkpoint salvo.", empty_object_schema),
    exposed("orchestration", "get_turn_plan", "Devolve o plano vivo de etapas do turno atual (ou mais recente) de um agente. Parâmetros: agent (obrigatório), projectId (opcional), cardId (opcional).", "Para consultar o checklist de etapas em execução de um agente ou o último plano registrado para um card.", schema_get_turn_plan),
    exposed("providers", "list_providers", "Lista os provedores configurados.", "Para ver os provedores configurados, capacidades de esforço, instalação e estado de conexão de cada um.", empty_object_schema),
    exposed("providers", "check_provider_status", "Verifica instalação e autenticação de provedores.", "Para consultar o estado de conexão (connected, signed-out, missing, error) de todos os provedores ou de um id específico.", schema_optional_id),
    exposed("providers", "get_active_llm", "Lê o LLM ativo global.", "Para consultar o provedor, modelo, tier e reasoningEffort ativos globalmente.", empty_object_schema),
    user_only("providers", "set_active_llm", "Define o LLM ativo global.", "Para alterar provedor (cli), modelo, modelTier e reasoningEffort ativos globalmente.", schema_set_active_llm),
    user_only("providers", "set_provider_enabled", "Ativa ou desativa um provedor.", "Para habilitar ou desabilitar um provedor sem removê-lo do catálogo.", schema_set_provider_enabled),
    user_only("providers", "save_provider", "Grava a configuração de um provedor.", "Para criar ou atualizar a configuração de um provedor; o id usa letras, números, hífen ou sublinhado.", schema_save_provider),
    user_only("providers", "delete_provider", "Remove um provedor.", "Para remover um provedor; recusado quando estiver em uso por agentes.", schema_id),
    exposed("providers", "discover_provider_models", "Descobre os modelos disponíveis de um provedor.", "Para descobrir os modelos de um provedor antes de escolher um modelo para um agente.", schema_id),
    user_only("providers", "inspect_cli", "Inspeciona uma CLI e devolve seu texto de ajuda.", "Para ler o --help de uma CLI nova antes de configurá-la como provedor.", schema_inspect_cli),
    exposed("providers", "build_setup_prompt", "Monta o prompt para configurar uma CLI como provedor.", "Para montar o prompt que pede a um agente o JSON de configuração de uma CLI.", empty_object_schema),
    user_only("providers", "test_provider_config", "Testa a configuração de um provedor.", "Para testar uma configuração de provedor com uma chamada real antes de salvá-la.", schema_test_provider_config),
    user_only("providers", "auto_configure_provider", "Configura um provedor automaticamente com um agente.", "Para gerar a configuração de um provedor automaticamente a partir da ajuda da CLI.", empty_object_schema),
    user_only("providers", "start_provider_login", "Inicia o fluxo de autenticação nativo de um provedor (browser, device-code, paste-code, api-key, free-no-login). Parâmetros: id, flowId (opcional), apiKey (opcional).", "Para iniciar login assistido ou salvar chave API de um provedor.", empty_object_schema),
    exposed("providers", "get_provider_login_state", "Consulta o estado atual do fluxo de login assistido de um provedor (fase, URL, código curto). Parâmetro: id.", "Para acompanhar o progresso de login em navegador ou device-code.", schema_id),
    user_only("providers", "submit_provider_login_code", "Envia o código de autenticação via stdin ao processo de login do provedor sem registrar em logs. Parâmetros: id, code.", "Para concluir fluxo paste-code.", empty_object_schema),
    user_only("providers", "cancel_provider_login", "Cancela um login em andamento e encerra o processo auxiliar da CLI. Parâmetro: id.", "Para interromper autenticação em progresso.", schema_id),
    user_only("providers", "logout_provider", "Desconecta um provedor executando o comando oficial de logout e limpando chaves salvas. Parâmetro: id.", "Para encerrar a sessão de um provedor.", schema_id),
    exposed("providers", "list_provider_env", "Lista variáveis de ambiente configuradas de um provedor sem expor valores sensíveis (retorna stored: true). Parâmetro: id.", "Para inspecionar variáveis e gateways configurados de um provedor.", schema_id),
    user_only("providers", "set_provider_env", "Configura variável de ambiente ou gateway opcional de um provedor (bloqueia nomes reservados e protege sensíveis no cofre do SO). Parâmetros: id, key, value, sensitive.", "Para configurar BASE_URL, gateway ou chave opcional de um provedor.", empty_object_schema),
    user_only("providers", "delete_provider_env", "Remove uma variável de ambiente configurada de um provedor. Parâmetros: id, key.", "Para remover variável de ambiente ou gateway de um provedor.", empty_object_schema),
    exposed("settings", "db_problem", "Problema detectado ao abrir o banco, se houver.", "Para diagnosticar falha ao abrir o banco: devolve o problema, ou nada se estiver tudo certo.", empty_object_schema),
    user_only("settings", "erase_all_data", "Apaga todos os dados; exige { \"confirm\": true }.", "Para apagar todos os dados do Vokia; ação irreversível que só roda com confirm true, e só depois de o usuário pedir.", schema_erase_all_data),
    exposed("settings", "get_settings", "Devolve as configurações gravadas (inclui continuationEnabled e continuationMaxCount).", "Para ler as configurações gravadas antes de alterar alguma (incluindo continuação automática de turnos).", empty_object_schema),
    user_only("settings", "set_setting", "Grava uma configuração por chave e valor. Chaves suportadas incluem active_llm, auto_pause_on_limit, permission_grant, continuationEnabled (\"true\"|\"false\", padrão \"true\") e continuationMaxCount (inteiro 0..50, padrão \"5\").", "Para gravar uma configuração por chave e valor; aceita continuationEnabled e continuationMaxCount para o motor de continuação automática.", schema_set_setting),
    exposed("usage", "get_plan_usage", "Devolve o snapshot unificado de cotas de uso por provedor (janelas 5h, diária, semanal, mensal, grupos de modelos, limites ativos e retornos pendentes). Parâmetro opcional: providerId.", "Para consultar a cota atual de uso dos planos conectados, limites ativos por modelo e quando cada janela renova.", schema_plan_usage),
    exposed("usage", "refresh_plan_usage", "Atualiza e devolve as cotas de uso por provedor respeitando o UsageReadGate (single-flight, cache de 4 min e backoff exponencial em erro). Parâmetro opcional: providerId.", "Para atualizar a leitura de cotas dos provedores sob demanda sem exceder limites de requisição.", schema_plan_usage),
    exposed("analytics", "get_usage_analytics", "Consulta estatísticas desacopladas de uso de tokens, custo USD equivalente à API e tempo por período. Parâmetros opcionais: days (1..367; ex.: 7, 14, 30, 90), from/to (YYYY-MM-DD ou RFC3339, teto 367 dias), timezone (IANA ex.: America/Sao_Paulo ou ±HH:MM), projectId, agentId, providerId. Devolve totais, série diária por (dia, provedor), breakdown por provedor, agente e modelo, e estimativa de economia com cache/tiers leves.", "Para consultar histórico de consumo de tokens, custo equivalente à API e uso por provedor, agente, modelo ou período.", schema_get_usage_analytics),
    exposed("search", "global_search", "Busca global full-text (FTS5) no workspace cobrindo projetos, agentes, cards do backlog, planos, artefatos, memórias e mensagens. Parâmetros: query, projectId (opcional), kinds (opcional: projects|agents|cards|plans|artifacts|memories|messages), limit (opcional, padrão 20, máx 100), cursor/offset (opcional). Devolve resultados agrupados por tipo com snippet destacado, score BM25 + recência e nextCursor.", "Para localizar rapidamente cards, mensagens antigas, planos, artefatos, projetos ou agentes por palavra-chave sem listar tudo.", schema_global_search),
    exposed("search", "command_search", "Busca sob demanda no catálogo de comandos do Vokia por nome exato ou palavras-chave. Parâmetros: query ou queries (camelCase), domain (opcional), limit (padrão 5, máx 10). Devolve até 3 resultados fortes já com inputSchema, parameters e exampleCall embutidos.", "Para descobrir qual comando chamar e seus parâmetros exatos sem carregar o catálogo inteiro nem gastar um turno extra de inspeção.", schema_command_search),
    exposed("search", "history_search", "Busca no histórico local de mensagens do projeto atual (FTS5 com fallback LIKE), respeitando o último marcador de reset de contexto. Parâmetros: projectId (no MCP usa o projeto vinculado), query, agent (opcional), channelId (opcional), cardId/itemId (opcional), limit (padrão 5, máx 10). Excertos de até 400 chars e resposta total até 8.000 chars com messageId e timestamp.", "Para recuperar decisões ou detalhes discutidos em turnos antigos da própria conversa ou card após compactação ou troca de provedor.", schema_history_search),
    exposed("search", "history_read", "Lê mensagens recentes, uma mensagem específica por messageId ou página anterior a um cursor/beforeMessageId dentro do projeto atual. Parâmetros: projectId, messageId, beforeMessageId/cursor, limit (padrão 10, máx 20), offset, agent, channelId, cardId/itemId, includeWorkSteps, workStepsOffset. Respeita teto de 16.000 chars serializados e devolve nextOffset, nextCursor e nextWorkStepsOffset.", "Para ler na íntegra uma mensagem antiga encontrada por history_search, paginar turnos anteriores ou inspecionar blocos [work steps] sob demanda.", schema_history_read),
    exposed("search", "list_turn_work_steps", "Lista blocos [work steps] recentes de um projeto (filtráveis por agent e cardId/itemId) com paginação por limit (padrão 10, máx 50) e offset. Devolve workSteps, hasMore e nextOffset.", "Para consultar de forma leve as etapas compactas executadas por um agente ou card sem carregar mensagens.", schema_list_turn_work_steps),
    exposed("search", "web_search", "Pesquisa na web via provedor auxiliar com busca nativa ou conector MCP configurado em Configurações › Pesquisa. Parâmetros: query (obrigatório), projectId (opcional). Devolve summary conciso, lista de sources com URLs verificáveis, backend utilizado e stepLabel.", "Para provedores sem busca web nativa (ex.: OpenCode ou CLI customizada) pesquisarem documentação e referências atualizadas na web.", schema_web_search),
    exposed("search", "firecrawl", "Lê páginas e documentos em Markdown. Rodam no próprio Vokia, sem consentimento: firecrawl_scrape {url, onlyMainContent} (HTML, PDF ou Office servido pela URL; sem JavaScript) e firecrawl_parse {filePath} para PDF/Word/Excel/PowerPoint/ODT/RTF/EPUB/CSV/HTML da pasta do projeto, anexos ou worktrees (até 50 MB). Usam a nuvem da Firecrawl: firecrawl_search {query, limit}, firecrawl_map {url}, firecrawl_crawl {url, limit}, firecrawl_check_crawl_status {id} (map e crawl exigem Firecrawl Local ou chave), e a reserva de scrape/parse quando a leitura local não basta (página que exige JavaScript, site que bloqueia robôs, PDF escaneado). O uso da nuvem abre uma decisão de consentimento para o usuário e falha até ele responder. Parâmetros: tool, arguments (objeto da ferramenta), projectId (opcional). Devolve engine (vokia|firecrawl), backend (api_key|local|keyless, só na nuvem), tool, text (Markdown com front matter source/title) e truncated.", "Para extrair o conteúdo de páginas, rastrear sites ou converter documentos do projeto (PDF, Office) em Markdown; em projetos Somente leitura só o parse funciona.", schema_firecrawl),
    exposed("search", "get_firecrawl_status", "Devolve o estado do Firecrawl: consent (pending|granted|declined), backend (api_key|local|keyless), hasApiKey, localAvailable (Firecrawl Local em localhost:3002) e npxAvailable.", "Para saber se o Firecrawl está ativado e qual backend será usado antes de chamar firecrawl.", empty_object_schema),
    ui_only("search", "save_firecrawl_settings", "Grava o consentimento e a chave de API do Firecrawl (só o usuário, pela interface)."),
    exposed("learning", "run_memory_review", "Dispara revisão assíncrona de memórias e sugestão de skills para um projeto usando ModelTier::Basic, respeitando limites de uso (75%) e modo configurado. Parâmetros: projectId, agent (opcional), cardId (opcional), trigger (opcional).", "Para revisar aprendizados duráveis e sugerir memórias ou SKILL.md após entrega de card ou sob demanda.", schema_run_memory_review),
    exposed("learning", "list_learning_suggestions", "Lista sugestões de memória e SKILL.md geradas pela revisão assíncrona. Parâmetros opcionais: projectId, status (pending|applied|dismissed).", "Para consultar sugestões pendentes ou histórico de aprendizados.", schema_list_learning_suggestions),
    exposed("learning", "apply_learning_suggestion", "Aplica uma sugestão pendente de memória (sem sobrescrever memórias manuais/fixadas) ou grava/atualiza SKILL.md válido em .vokia/skills/<slug>/SKILL.md ou global. Parâmetros: id, scope (opcional: project|global).", "Para aprovar e aplicar uma sugestão de memória ou skill.", schema_apply_learning_suggestion),
    exposed("learning", "dismiss_learning_suggestion", "Descarta uma sugestão pendente de aprendizado. Parâmetro: id.", "Para rejeitar uma sugestão de memória ou skill.", schema_id),
    exposed("learning", "list_project_memories", "Lista as memórias registradas de um projeto, incluindo origem (manual/pinned/review/auto). Parâmetro: projectId.", "Para consultar memórias persistidas do projeto.", schema_project_id),
    exposed("learning", "save_project_memory", "Salva uma memória manual fixada no projeto atual. Parâmetros: projectId, fact, source (opcional).", "Para registrar um fato permanente na memória do projeto via comando /lembrar ou agente.", empty_object_schema),
    exposed("learning", "get_context_graph", "Monta o grafo de contexto do projeto com arquivos ativos/recentes, cards em andamento/revisão, artefatos vinculados, riscos de conflito e otimizações sugeridas. Parâmetro: projectId.", "Para visualizar o grafo de contexto e detectar conflitos ou otimizações de fluxo.", schema_project_id),
    exposed("learning", "memory_graph_query", "Consulta o grafo de memória e mapa de arquivos do projeto (busca memórias, cards, arquivos e conexões 1-hop). Parâmetros: projectId, query, limit (opcional).", "Para consultar visão macro, decisões e quais arquivos tocar antes de implementar.", empty_object_schema),
    exposed("learning", "memory_graph_save", "Salva um fato macro, decisão ou mapa de arquivos na memória conectada ao grafo. Parâmetros: projectId, fact, category (macro|mapa-arquivos|decisao), files (opcional), cardId (opcional). Recusa fato que copia plano (#plano-pronto/#lote) ou corpo de artefato: cite o id (plano-<card> ou do artefato) e o título. Devolve a memória salva.", "Para registrar aprendizados macro e conexões entre arquivos e cards.", empty_object_schema),
    user_only("pty", "pty_spawn", "Abre um subprocesso real de terminal (PTY) invocando a CLI interativa de um provedor/modelo ou shell do sistema. Parâmetros: providerId (ex.: claude|codex|opencode|antigravity|shell), model (opcional), effort (opcional), cwd (opcional), cols (opcional), rows (opcional), title (opcional). Devolve PtySessionInfo.", "Para abrir uma sessão real interativa de terminal para um modelo ou shell.", empty_object_schema),
    user_only("pty", "pty_list", "Lista os terminais reais (PTY) ativos ou encerrados. Parâmetro opcional: includeReplay (boolean).", "Para consultar sessões de terminal abertas no workspace split.", empty_object_schema),
    user_only("pty", "pty_load_workspace", "Carrega o estado persistido do workspace de terminais (sessões ativas e pendentes de restauração). Parâmetro opcional: includeReplay (boolean).", "Para restaurar o estado do workspace de terminais ao iniciar.", empty_object_schema),
    user_only("pty", "pty_restore_workspace", "Reabre e retoma (--resume quando houver sessão salva) os terminais persistidos no workspace que ainda não estão em execução.", "Para retomar sessões anteriores ao reabrir o workspace de terminais.", empty_object_schema),
    user_only("pty", "pty_resume", "Retoma um terminal encerrado no mesmo painel usando --resume quando houver sessão salva. Parâmetro: id.", "Para retomar uma sessão encerrada dentro do painel.", empty_object_schema),
    user_only("pty", "pty_save_workspace_state", "Persiste o estado visual do workspace de terminais (workspaceOpen, dockMode, dockFraction, layoutMode, focusedId, zoomedId).", "Para lembrar o layout e estado de abertura do workspace de terminais.", empty_object_schema),
    user_only("pty", "pty_set_session_title", "Atualiza e persiste o título dinâmico (OSC) de um terminal do workspace. Parâmetros: id, title.", "Para preservar o título resumido pela CLI entre reinícios.", empty_object_schema),
    user_only("pty", "pty_write", "Envia texto ou teclas para um terminal real (PTY) ativo. Parâmetros: id, data.", "Para escrever entrada interativa em um terminal PTY aberto.", empty_object_schema),
    user_only("pty", "pty_resize", "Redimensiona um terminal real (PTY) ativo. Parâmetros: id, cols, rows.", "Para ajustar colunas e linhas de um terminal PTY.", empty_object_schema),
    user_only("pty", "pty_kill", "Encerra um terminal real (PTY), finaliza o processo filho e remove o painel salvo. Parâmetro: id.", "Para fechar e encerrar um terminal PTY aberto.", empty_object_schema),
];

#[derive(Deserialize, Default)]
struct ConfirmArgs {
    #[serde(default)]
    confirm: bool,
}

pub(super) fn catalog() -> &'static [CommandMeta] {
    COMMANDS
}

// Sem chamador interno: o protocolo MCP usa a versão filtrada; mantida como API sem filtro.
#[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
pub fn list_commands() -> Vec<Value> {
    list_commands_filtered(None)
}

pub fn command_domain(name: &str) -> Option<&'static str> {
    COMMANDS
        .iter()
        .find(|command| command.name == name)
        .map(|command| command.domain)
}

pub fn list_commands_filtered(domain: Option<&str>) -> Vec<Value> {
    COMMANDS
        .iter()
        .filter(|command| command.policy.is_agent_callable())
        .filter(|command| domain.is_none_or(|domain| command.domain == domain))
        .map(|command| {
            json!({
                "name": command.name,
                "domain": command.domain,
                "description": command.description,
                "when_to_use": command.when_to_use,
                "inputSchema": (command.schema)(),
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
    let canonical = name.strip_prefix(APP_PREFIX).unwrap_or(name);
    let command = COMMANDS.iter().find(|command| command.name == canonical)?;
    if command.policy == CommandPolicy::UiOnly {
        return Some(Err(UI_ONLY_ERROR.to_string()));
    }
    if caller.is_some() && command.policy == CommandPolicy::UserOnly {
        return Some(Err(USER_ONLY_ERROR.to_string()));
    }
    if let Err(error) = enforce_project_binding(command, bound_project_id, &mut arguments) {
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
                    "message": "Ação destrutiva aguardando confirmação do usuário no cartão de decisão.",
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

fn enforce_project_binding(
    command: &CommandMeta,
    bound_project_id: Option<i64>,
    arguments: &mut Value,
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
            return Err(format!(
                "Acesso negado: o comando '{}' só pode operar no projeto vinculado ({bound}), não em {pid}.",
                command.name
            ));
        }
    } else if is_project_scoped(command.name) {
        obj.insert("projectId".into(), json!(bound));
    }
    if command.domain == "projects" {
        if let Some(pid) = obj.get("id").and_then(Value::as_i64) {
            if pid != bound {
                return Err(format!(
                    "Acesso negado: o comando '{}' só pode operar no projeto vinculado ({bound}), não em {pid}.",
                    command.name
                ));
            }
        }
    }
    Ok(())
}

fn parse_args<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };
    serde_json::from_value(normalized).map_err(|error| format!("Argumentos inválidos: {error}"))
}

fn json_ok<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

fn json_result<T: Serialize, E: ToString>(result: Result<T, E>) -> Result<Value, String> {
    result.map_err(|error| error.to_string()).and_then(json_ok)
}

fn json_project_result<T: Serialize>(result: Result<T, ProjectError>) -> Result<Value, String> {
    json_result(result.map_err(|error| error.message().to_string()))
}

async fn run(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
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
        "command_search" => json_result(command_search::command_search_exec(parse_args(
            arguments,
        )?)),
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

        _ => Err(format!("Comando sem despacho registrado: {name}")),
    }
}

#[cfg(test)]
#[path = "../../../tests/agent_settings_tests.rs"]
mod agent_settings_tests;

#[cfg(test)]
#[path = "../../../tests/dispatcher_security_tests.rs"]
mod dispatcher_security_tests;
