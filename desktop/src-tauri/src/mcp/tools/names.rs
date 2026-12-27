pub(super) const LIST_BACKLOG: &str = "list_backlog";

pub(super) const READ_CARD: &str = "read_card";

pub(super) const CREATE_CARD: &str = "create_card";

pub(super) const MOVE_CARD: &str = "move_card";

pub(super) const SUBMIT_FOR_REVIEW: &str = "submit_for_review";

pub(super) const UPDATE_CARD: &str = "update_card";

pub(super) const BACKLOG_ADD_LABEL: &str = "backlog_add_label";

pub(super) const BACKLOG_REMOVE_LABEL: &str = "backlog_remove_label";

pub(super) const BACKLOG_SET_RESPONSIBLE: &str = "backlog_set_responsible";

pub(super) const BACKLOG_ARCHIVE_ITEM: &str = "backlog_archive_item";

pub(super) const BACKLOG_RESTORE_ITEM: &str = "backlog_restore_item";

pub(super) const BACKLOG_DELETE_ITEM: &str = "backlog_delete_item";

pub(super) const REQUEST_DECISION: &str = "request_decision";

pub(super) const PROPOSE_REQUEST: &str = "propose_request";

pub(super) const DELEGATE: &str = "delegate";

pub(super) const GET_VARIABLES: &str = "get_variables";

pub(super) const SET_VARIABLE: &str = "set_variable";

pub(super) const GET_ORCHESTRATION: &str = "get_orchestration";


pub(super) const SAVE_ITEM_PLAN: &str = "save_item_plan";

pub(super) const ARTIFACT_SET_CRITERION: &str = "artifact_set_criterion";

pub(super) const ARTIFACT: &str = "artifact";

pub(super) const ARTIFACT_OP_LIST: &str = "list";

pub(super) const ARTIFACT_OP_READ: &str = "read";

pub(super) const ARTIFACT_OP_CREATE: &str = "create";

pub(super) const ARTIFACT_OP_UPDATE: &str = "update";

pub(super) const ARTIFACT_OP_CHECK: &str = "check";

pub(super) const ARTIFACT_OPS: [&str; 5] = [
    ARTIFACT_OP_LIST,
    ARTIFACT_OP_READ,
    ARTIFACT_OP_CREATE,
    ARTIFACT_OP_UPDATE,
    ARTIFACT_OP_CHECK,
];

pub(super) const LIST_MOVEMENTS: &str = "list_movements";

pub(super) const POST_CHANNEL_MESSAGE: &str = "post_channel_message";

pub(super) const MEMORY_GRAPH_QUERY: &str = "memory_graph_query";

pub(super) const MEMORY_GRAPH_SAVE: &str = "memory_graph_save";

pub(super) const REPORT_PROBLEM: &str = "report_problem";

pub(super) const FIRECRAWL: &str = "firecrawl";

pub(in crate::mcp) const SHELL: &str = "shell";

pub(super) const APP_COMMANDS_LIST: &str = "app_commands_list";

pub(in crate::mcp) const APP_COMMAND_CALL: &str = "app_command_call";

pub(super) const COMMAND_DOMAINS: [&str; 21] = [
    "team",
    "projects",
    "permissions",
    "usage",
    "inbox",
    "channels",
    "backlog",
    "tasks",
    "artifacts",
    "attachments",
    "agents",
    "roles",
    "orchestration",
    "providers",
    "settings",
    "workspace",
    "analytics",
    "search",
    "transcription",
    "learning",
    "pty",
];

// Administração do Vokia e manutenção do mapa ficam com quem coordena: cada definição a menos sai do contexto
// de toda chamada à API dos demais agentes.
pub(super) const COORDINATION_TOOLS: [&str; 4] = [
    BACKLOG_ARCHIVE_ITEM,
    BACKLOG_RESTORE_ITEM,
    BACKLOG_DELETE_ITEM,
    LIST_MOVEMENTS,
];

// Comandos do app que quem executa uma etapa alcança por app_command_call: conteúdo do projeto (protótipos
// e documentos, anexos, busca), sem administração do Vokia. Ações destrutivas seguem pedindo decisão ao usuário.
// Leitura avulsa que quem planeja precisa: o mapa do flow fica fora de tools/list e vem por app_command_call.
pub(in crate::mcp) const WORKER_COMMANDS: [&str; 1] = [GET_ORCHESTRATION];

pub(in crate::mcp) const WORKER_COMMAND_DOMAINS: [&str; 3] = ["artifacts", "attachments", "search"];

pub(super) const OP_SET: &str = "set";

pub(super) const OP_APPEND: &str = "append";
