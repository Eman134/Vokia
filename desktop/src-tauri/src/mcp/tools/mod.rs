use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::db::{
    DbError, AGENT_FORBIDDEN_COLUMNS, ARTIFACT_KINDS, BACKLOG_LABEL_MAX_CHARS, BOARD_COLUMNS,
    REQUEST_KIND_VALUES, WHEN_EVENT_VALUES,
};
use crate::events::DecisionKind;
use crate::i18n::{format, text, Locale, TextKey};
use crate::orchestrator::delegation_brief::{
    DONE_MAX_CHARS, LIMITS_MAX_CHARS, RETURNS_MAX_CHARS, TASK_MAX_CHARS, WHAT_MAX_CHARS,
    WHEN_MAX_CHARS, WHERE_MAX_CHARS, WHY_MAX_CHARS,
};
use crate::plan_proposal::plan_protocol_hint;
use crate::state::{MAX_DELEGATION_PING_SECS, MIN_DELEGATION_PING_SECS};

use super::registry::Binding;

const LIST_BACKLOG: &str = "list_backlog";
const READ_CARD: &str = "read_card";
const CREATE_CARD: &str = "create_card";
const MOVE_CARD: &str = "move_card";
const SUBMIT_FOR_REVIEW: &str = "submit_for_review";
const UPDATE_CARD: &str = "update_card";
const BACKLOG_ADD_LABEL: &str = "backlog_add_label";
const BACKLOG_REMOVE_LABEL: &str = "backlog_remove_label";
const BACKLOG_SET_RESPONSIBLE: &str = "backlog_set_responsible";
const BACKLOG_ARCHIVE_ITEM: &str = "backlog_archive_item";
const BACKLOG_RESTORE_ITEM: &str = "backlog_restore_item";
const BACKLOG_DELETE_ITEM: &str = "backlog_delete_item";
const REQUEST_DECISION: &str = "request_decision";
const PROPOSE_REQUEST: &str = "propose_request";
const DELEGATE: &str = "delegate";
const GET_VARIABLES: &str = "get_variables";
const SET_VARIABLE: &str = "set_variable";
const GET_ORCHESTRATION: &str = "get_orchestration";
const LIST_AGENTS: &str = "list_agents";
const SAVE_ITEM_PLAN: &str = "save_item_plan";
const ARTIFACT_SET_CRITERION: &str = "artifact_set_criterion";
const ARTIFACT: &str = "artifact";
const ARTIFACT_OP_LIST: &str = "list";
const ARTIFACT_OP_READ: &str = "read";
const ARTIFACT_OP_CREATE: &str = "create";
const ARTIFACT_OP_UPDATE: &str = "update";
const ARTIFACT_OP_CHECK: &str = "check";
const ARTIFACT_OPS: [&str; 5] = [
    ARTIFACT_OP_LIST,
    ARTIFACT_OP_READ,
    ARTIFACT_OP_CREATE,
    ARTIFACT_OP_UPDATE,
    ARTIFACT_OP_CHECK,
];
const LIST_MOVEMENTS: &str = "list_movements";
const POST_CHANNEL_MESSAGE: &str = "post_channel_message";
const MEMORY_GRAPH_QUERY: &str = "memory_graph_query";
const MEMORY_GRAPH_SAVE: &str = "memory_graph_save";
const REPORT_PROBLEM: &str = "report_problem";
const FIRECRAWL: &str = "firecrawl";
pub(super) const SHELL: &str = "shell";
const APP_COMMANDS_LIST: &str = "app_commands_list";
pub(super) const APP_COMMAND_CALL: &str = "app_command_call";
const COMMAND_DOMAINS: [&str; 12] = [
    "team",
    "projects",
    "channels",
    "backlog",
    "artifacts",
    "attachments",
    "agents",
    "roles",
    "orchestration",
    "providers",
    "settings",
    "search",
];
// Administração do Vokia e manutenção do mapa ficam com quem coordena: cada definição a menos sai do contexto
// de toda chamada à API dos demais agentes.
const COORDINATION_TOOLS: [&str; 8] = [
    BACKLOG_ARCHIVE_ITEM,
    BACKLOG_RESTORE_ITEM,
    BACKLOG_DELETE_ITEM,
    GET_ORCHESTRATION,
    LIST_AGENTS,
    LIST_MOVEMENTS,
    APP_COMMANDS_LIST,
    APP_COMMAND_CALL,
];
const OP_SET: &str = "set";
const OP_APPEND: &str = "append";

const MAX_TITLE_CHARS: usize = 200;
const PROBLEM_MAX_CHARS: usize = 600;
const TOOL_TEXT_PREFIX: &str = "mcpTools";
const LIST_LIMIT: usize = 50;
const RECENT_ACTIVITY_COUNT: usize = 5;
const DEFAULT_COLUMN: &str = "Backlog";

const TITLE_TOO_LONG: &str = "O título do card passa de 200 caracteres.";
const SYSTEM_FAILURE: &str = "Não foi possível acessar o backlog agora. Tente de novo mais tarde.";
const EMPTY_BACKLOG: &str = "Nenhum card.";
const NO_DESCRIPTION: &str = "sem descrição";
const UPDATE_WITHOUT_FIELDS: &str =
    "Informe o novo título ou a nova descrição: sem nenhum dos dois não há o que atualizar.";

const VARIABLES_FAILURE: &str =
    "Não foi possível acessar as variáveis agora. Tente de novo mais tarde.";
const NO_VARIABLES_IN_EXCHANGE: &str =
    "Esta tarefa não usa variáveis: não há o que registrar. Responda só com texto.";
const INVALID_OP: &str = "Operação inválida. Use set ou append.";
const EMPTY_VALUE: &str = "O valor não pode ser vazio.";
const NON_INTEGER_VALUE: &str = "O valor numérico precisa ser um inteiro.";
const UNSUPPORTED_VALUE: &str = "O valor precisa ser um texto ou um número inteiro.";

pub(crate) const MAX_DELEGATIONS_PER_REPLY: usize = 5;
const DELEGATION_REGISTERED: TextKey = TextKey("mcpResults.delegationRegistered");
const DELEGATION_REPLACED: &str = "mcpResults.delegationReplaced";
const DELEGATIONS_HEADER: &str = "mcpResults.delegationsHeader";
const DELEGATION_CONTINUE: TextKey = TextKey("mcpResults.delegationContinue");
const DELEGATION_LIMIT: &str = "mcpResults.delegationLimit";
const DELEGATION_GENERAL_KIND: TextKey = TextKey("mcpResults.delegationGeneralKind");
const DELEGATION_NO_ITEM: TextKey = TextKey("mcpResults.delegationNoItem");
const DELEGATION_NOTICE_STATUS: TextKey = TextKey("mcpResults.delegationNoticeStatus");
const DELEGATION_PENDING_STATUS: TextKey = TextKey("mcpResults.delegationPendingStatus");
const DELEGATION_NO_PROVIDER: &str = "mcpResults.delegationNoProvider";
const DELEGATION_NO_TOOLS: &str = "mcpResults.delegationNoTools";
const DELEGATION_TO_SELF: &str = "mcpResults.delegationToSelf";

const PROBLEM_EVENT: &str = "harness_problem";
const PROBLEM_RECORDED: TextKey = TextKey("mcpResults.problemRecorded");
const PROBLEM_EMPTY: TextKey = TextKey("mcpResults.problemEmpty");
const PROBLEM_NOTICE: &str = "mcpResults.problemNotice";
const PROBLEM_ACTIVITY: &str = "mcpResults.problemActivity";

const DECISION_REGISTERED: &str = "Decisão registrada. Termine a resposta agora.";
const DECISION_ALREADY_REGISTERED: &str =
    "Já há uma decisão registrada nesta resposta. Termine a resposta agora.";

const PROPOSAL_REGISTERED: &str = "Proposta registrada. Escreva a resposta normalmente.";
const PROPOSAL_ALREADY_REGISTERED: &str = "Já há um pedido proposto nesta resposta.";
const PROPOSAL_EMPTY_TITLE: &str = "O título do pedido não pode ser vazio.";
const CHECKED_MARK: &str = "[x]";
const UNCHECKED_MARK: &str = "[ ]";
const CRITERION_DONE: &str = "marcado";
const CRITERION_UNDONE: &str = "desmarcado";

// Falha de negócio volta ao agente com a frase do banco; falha de sistema não expõe detalhe.
pub(super) type ToolText = Result<String, String>;

mod artifacts;
mod backlog;
mod coordination;
pub(super) mod shell;

pub(crate) use backlog::card_text;
use artifacts::{artifact, save_item_plan, set_artifact_criterion};
use backlog::{
    add_backlog_label, archive_backlog_item, create_card, delete_backlog_item, list_backlog,
    move_card, read_card, remove_backlog_label, restore_backlog_item, set_backlog_responsible,
    submit_for_review, update_card,
};
use coordination::{
    app_commands_list, delegate, get_orchestration, get_variables, list_agents, list_movements,
    post_channel_message, propose_request, report_problem, request_decision, set_variable,
};

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
struct McpMemoryQueryArgs {
    query: String,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    intent: crate::commands::learning::QueryIntent,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
struct McpMemorySaveArgs {
    fact: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    card_id: Option<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    relations: Vec<crate::commands::learning::MemoryRelationInput>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolScope {
    Coordinator,
    Worker,
}

impl ToolScope {
    pub fn allows(self, name: &str) -> bool {
        self == ToolScope::Coordinator || !COORDINATION_TOOLS.contains(&name)
    }
}

pub(crate) fn visible(name: &str, scope: ToolScope, shell: bool) -> bool {
    scope.allows(name) && (shell || name != SHELL)
}

// Teto explícito do payload JSON de `tools/list` (baseline atual: ~13.1 KB Coordinator / ~11.0 KB Worker,
// já com a tool `firecrawl`, que precisa estar à vista para o agente disparar o consentimento, e com os campos
// estruturados do `delegate`, que substituíram o texto livre que os líderes parafraseavam).
// Impede inflação acidental de tokens fixos pagos a cada turno; novos comandos devem entrar em `commands/dispatcher/mod.rs`.
// +360 B para a tool `shell` (só listada no Liberado), que tira da sessão do Claude a definição bem maior do Bash nativo.
// +460 B para `report_problem`, à vista de todo escopo porque agentes sem supervisão precisam relatar falhas do ambiente.
// O teto vale para o idioma mais longo (pt-BR: ~13.8 KB Coordinator / ~11.7 KB Worker).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_COORDINATOR_MAX_BYTES: usize = 13_800;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_WORKER_MAX_BYTES: usize = 11_700;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn definitions_for_scope(scope: ToolScope, locale: Locale) -> Vec<Value> {
    definitions(locale)
        .into_iter()
        .filter(|definition| {
            let name = definition
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            scope.allows(name)
        })
        .collect()
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn tools_list_payload_bytes(definitions: &[Value]) -> usize {
    serde_json::to_vec(&json!({ "tools": definitions }))
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX)
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn check_tools_list_budget(
    scope_label: &str,
    definitions: &[Value],
    max_bytes: usize,
) -> Result<usize, String> {
    let bytes = tools_list_payload_bytes(definitions);
    if bytes > max_bytes {
        Err(format!(
            "Orçamento de contexto de tools/list ({scope_label}) excedido: {bytes} bytes > teto de {max_bytes} bytes. \
             Evite adicionar texto excessivo ou novas ferramentas diretas em tools/list (aumenta tokens fixos por sessão); \
             exponha comandos sob demanda em commands/dispatcher/mod.rs."
        ))
    } else {
        Ok(bytes)
    }
}

// Nomes e schemas não dependem do idioma; só as descrições mudam.
pub(crate) fn is_tool(name: &str) -> bool {
    definitions(Locale::default())
        .iter()
        .any(|definition| definition["name"].as_str() == Some(name))
}

pub fn definitions(locale: Locale) -> Vec<Value> {
    let movable: Vec<&str> = BOARD_COLUMNS
        .iter()
        .copied()
        .filter(|column| !AGENT_FORBIDDEN_COLUMNS.contains(column))
        .collect();
    let decision_kinds = decision_kind_names();
    let artifact_kinds: Vec<&str> = ARTIFACT_KINDS.iter().map(|kind| kind.kind).collect();
    vec![
        tool(
            locale,
            LIST_BACKLOG,
            json!({ "column": { "type": "string", "enum": BOARD_COLUMNS } }),
            &[],
        ),
        tool(
            locale,
            READ_CARD,
            json!({ "id": { "type": "string" } }),
            &["id"],
        ),
        tool(
            locale,
            CREATE_CARD,
            json!({
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "description": { "type": "string" },
                "team": { "type": "string", "description": param(locale, CREATE_CARD, "team") },
            }),
            &["title"],
        ),
        tool(
            locale,
            MOVE_CARD,
            json!({
                "id": { "type": "string" },
                "column": { "type": "string", "enum": movable },
            }),
            &["id", "column"],
        ),
        tool(
            locale,
            UPDATE_CARD,
            json!({
                "id": { "type": "string" },
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "description": { "type": "string" },
                "effort": { "type": "integer", "enum": [1, 2, 3, 5, 8, 13], "description": param(locale, UPDATE_CARD, "effort") },
                "execution_style": { "type": "string", "enum": ["team", "solo"] },
                "completed_stage_ids": { "type": "array", "items": { "type": "string" } },
            }),
            &["id"],
        ),
        tool(
            locale,
            BACKLOG_ADD_LABEL,
            json!({
                "item_id": { "type": "string" },
                "label": { "type": "string", "maxLength": BACKLOG_LABEL_MAX_CHARS },
            }),
            &["item_id", "label"],
        ),
        tool(
            locale,
            BACKLOG_REMOVE_LABEL,
            json!({
                "item_id": { "type": "string" },
                "label": { "type": "string" },
            }),
            &["item_id", "label"],
        ),
        tool(
            locale,
            BACKLOG_SET_RESPONSIBLE,
            json!({
                "item_id": { "type": "string" },
                "agent": { "type": "string" },
                "public_id": { "type": "string", "description": param(locale, BACKLOG_SET_RESPONSIBLE, "public_id") },
                "execution_style": { "type": "string", "enum": ["team", "solo"] },
            }),
            &["item_id", "agent"],
        ),
        tool(
            locale,
            SUBMIT_FOR_REVIEW,
            json!({
                "item_id": { "type": "string", "description": param(locale, SUBMIT_FOR_REVIEW, "item_id") },
                "note": { "type": "string", "description": param(locale, SUBMIT_FOR_REVIEW, "note") },
            }),
            &[],
        ),
        tool(
            locale,
            BACKLOG_ARCHIVE_ITEM,
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            locale,
            BACKLOG_RESTORE_ITEM,
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            locale,
            BACKLOG_DELETE_ITEM,
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            locale,
            REQUEST_DECISION,
            json!({
                "kind": { "type": "string", "enum": decision_kinds },
                "title": { "type": "string" },
                "detail": { "type": "string" },
                "options": { "type": "array", "items": { "type": "string" } },
                "questions": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": { "title": { "type": "string" } },
                    },
                },
            }),
            &["kind", "title"],
        ),
        tool(
            locale,
            PROPOSE_REQUEST,
            json!({
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "detail": { "type": "string" },
            }),
            &["title"],
        ),
        tool(
            locale,
            DELEGATE,
            json!({
                "agent": { "type": "string" },
                "what": { "type": "string", "maxLength": WHAT_MAX_CHARS },
                "why": { "type": "string", "maxLength": WHY_MAX_CHARS },
                "where": { "type": "string", "maxLength": WHERE_MAX_CHARS },
                "when": { "type": "string", "maxLength": WHEN_MAX_CHARS },
                "task": { "type": "string", "maxLength": TASK_MAX_CHARS },
                "done": { "type": "string", "maxLength": DONE_MAX_CHARS },
                "limits": { "type": "string", "maxLength": LIMITS_MAX_CHARS },
                "returns": { "type": "string", "maxLength": RETURNS_MAX_CHARS },
                "kind": { "type": "string", "enum": REQUEST_KIND_VALUES },
                "event": { "type": "string", "enum": WHEN_EVENT_VALUES },
                "item_id": { "type": "string" },
                "ping_seconds": { "type": "integer", "minimum": MIN_DELEGATION_PING_SECS, "maximum": MAX_DELEGATION_PING_SECS },
                "notify": { "type": "boolean" },
            }),
            &["agent", "task"],
        ),
        tool(
            locale,
            GET_VARIABLES,
            json!({}),
            &[],
        ),
        tool(
            locale,
            SET_VARIABLE,
            json!({
                "name": { "type": "string" },
                "op": { "type": "string", "enum": [OP_SET, OP_APPEND] },
                "value": { "type": ["string", "integer"] },
                "share": { "type": "boolean" },
            }),
            &["name", "op", "value"],
        ),
        tool(
            locale,
            GET_ORCHESTRATION,
            json!({}),
            &[],
        ),
        tool(
            locale,
            LIST_AGENTS,
            json!({}),
            &[],
        ),
        tool(
            locale,
            SAVE_ITEM_PLAN,
            json!({
                "item_id": { "type": "string" },
                "state": { "type": "string" },
                "public_id": { "type": "string", "description": param(locale, SAVE_ITEM_PLAN, "public_id") },
                "proposal": { "type": "string", "description": param(locale, SAVE_ITEM_PLAN, "proposal") },
                "plan": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "name": { "type": "string" },
                        "meta": { "type": "string" },
                    },
                },
                "agent": { "type": "string" },
            }),
            &["item_id", "state"],
        ),
        tool(
            locale,
            ARTIFACT_SET_CRITERION,
            json!({
                "artifact_id": { "type": "string" },
                "criterion_id": { "type": "string" },
                "done": { "type": "boolean" },
                "blocked": { "type": "boolean" },
                "blocked_reason": { "type": "string" },
            }),
            &["artifact_id", "criterion_id"],
        ),
        tool(
            locale,
            ARTIFACT,
            json!({
                "op": { "type": "string", "enum": ARTIFACT_OPS },
                "id": { "type": "string" },
                "kind": { "type": "string", "enum": artifact_kinds },
                "title": { "type": "string" },
                "summary": { "type": "string" },
                "body": { "type": "string" },
                "file_path": { "type": "string" },
                "tags": { "type": "array", "items": { "type": "string" } },
                "index": { "type": "integer" },
                "done": { "type": "boolean" },
                "expected_updated_at": { "type": "integer" },
            }),
            &["op"],
        ),
        tool(
            locale,
            LIST_MOVEMENTS,
            json!({}),
            &[],
        ),
        tool(
            locale,
            POST_CHANNEL_MESSAGE,
            json!({
                "channel": { "type": "string" },
                "text": { "type": "string" },
            }),
            &["channel", "text"],
        ),
        tool(
            locale,
            MEMORY_GRAPH_QUERY,
            json!({
                "query": { "type": "string" },
                "limit": { "type": "integer" },
                "intent": { "type": "string", "enum": ["why", "dependencies", "change"] },
            }),
            &["query"],
        ),
        tool(
            locale,
            MEMORY_GRAPH_SAVE,
            json!({
                "fact": { "type": "string" },
                "category": { "type": "string", "description": param(locale, MEMORY_GRAPH_SAVE, "category") },
                "keywords": { "type": "array", "items": { "type": "string" }, "description": param(locale, MEMORY_GRAPH_SAVE, "keywords") },
                "files": { "type": "array", "items": { "type": "string" } },
                "card_id": { "type": "string" },
                "relations": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "to": { "type": "string" },
                            "predicate": { "type": "string", "enum": ["depends_on", "part_of", "contradicts", "decided_for"] },
                        },
                    },
                },
            }),
            &["fact"],
        ),
        tool(
            locale,
            REPORT_PROBLEM,
            json!({
                "problem": { "type": "string", "maxLength": PROBLEM_MAX_CHARS },
                "item_id": { "type": "string" },
            }),
            &["problem"],
        ),
        // Sem execução em `call`: o protocolo repassa ao dispatcher, que pede o consentimento.
        tool(
            locale,
            FIRECRAWL,
            json!({ "tool": { "type": "string" }, "arguments": { "type": "object" } }),
            &["tool"],
        ),
        // Sem execução em `call`: é assíncrona e o protocolo a chama direto, com a pasta e as autorizações do Binding.
        tool(
            locale,
            SHELL,
            json!({
                "commands": { "type": "array", "items": { "type": "string" }, "maxItems": shell::MAX_COMMANDS },
                "timeoutMs": { "type": "integer" },
            }),
            &["commands"],
        ),
        tool(
            locale,
            APP_COMMANDS_LIST,
            json!({ "domain": { "type": "string", "enum": COMMAND_DOMAINS } }),
            &[],
        ),
        tool(
            locale,
            APP_COMMAND_CALL,
            json!({
                "name": { "type": "string" },
                "arguments": { "type": "object" },
            }),
            &["name"],
        ),
    ]
}

fn param(locale: Locale, tool: &str, field: &str) -> &'static str {
    text(locale, &format!("{TOOL_TEXT_PREFIX}.{tool}.params.{field}"))
}

pub(super) fn decision_kind_names() -> Vec<&'static str> {
    DecisionKind::ALL
        .into_iter()
        .map(DecisionKind::as_str)
        .collect()
}

fn tool(locale: Locale, name: &str, properties: Value, required: &[&str]) -> Value {
    let max_delegations = MAX_DELEGATIONS_PER_REPLY.to_string();
    let description = format(
        locale,
        &format!("{TOOL_TEXT_PREFIX}.{name}.description"),
        &[
            ("max", &max_delegations),
            ("planHint", plan_protocol_hint(locale)),
        ],
    );
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    })
}

// None quando o nome não é uma ferramenta deste módulo.
pub fn call(app: &AppHandle, binding: &Binding, name: &str, arguments: &Value) -> Option<Value> {
    let outcome = match name {
        LIST_BACKLOG => parse(name, arguments).and_then(|args| list_backlog(app, binding, args)),
        READ_CARD => parse(name, arguments).and_then(|args| read_card(app, binding, args)),
        CREATE_CARD => parse(name, arguments).and_then(|args| create_card(app, binding, args)),
        MOVE_CARD => parse(name, arguments).and_then(|args| move_card(app, binding, args)),
        SUBMIT_FOR_REVIEW => {
            parse(name, arguments).and_then(|args| submit_for_review(app, binding, args))
        }
        UPDATE_CARD => parse(name, arguments).and_then(|args| update_card(app, binding, args)),
        BACKLOG_ADD_LABEL => parse(name, arguments).and_then(|args| add_backlog_label(app, binding, args)),
        BACKLOG_REMOVE_LABEL => {
            parse(name, arguments).and_then(|args| remove_backlog_label(app, binding, args))
        }
        BACKLOG_SET_RESPONSIBLE => {
            parse(name, arguments).and_then(|args| set_backlog_responsible(app, binding, args))
        }
        BACKLOG_ARCHIVE_ITEM => parse(name, arguments).and_then(|args| archive_backlog_item(app, binding, args)),
        BACKLOG_RESTORE_ITEM => parse(name, arguments).and_then(|args| restore_backlog_item(app, binding, args)),
        BACKLOG_DELETE_ITEM => parse(name, arguments).and_then(|args| delete_backlog_item(app, binding, args)),
        REQUEST_DECISION => parse(name, arguments).and_then(|args| request_decision(app, binding, args)),
        PROPOSE_REQUEST => parse(name, arguments).and_then(|args| propose_request(binding, args)),
        DELEGATE => parse(name, arguments).and_then(|args| delegate(app, binding, args)),
        GET_VARIABLES => get_variables(app, binding),
        SET_VARIABLE => parse(name, arguments).and_then(|args| set_variable(app, binding, args)),
        GET_ORCHESTRATION => get_orchestration(app),
        LIST_AGENTS => list_agents(app),
        SAVE_ITEM_PLAN => parse(name, arguments).and_then(|args| save_item_plan(app, binding, args)),
        ARTIFACT_SET_CRITERION => {
            parse(name, arguments).and_then(|args| set_artifact_criterion(app, binding, args))
        }
        ARTIFACT => parse(name, arguments).and_then(|args| artifact(app, binding, args)),
        LIST_MOVEMENTS => list_movements(app, binding),
        POST_CHANNEL_MESSAGE => {
            parse(name, arguments).and_then(|args| post_channel_message(app, binding, args))
        }
        REPORT_PROBLEM => parse(name, arguments).and_then(|args| report_problem(app, binding, args)),
        MEMORY_GRAPH_QUERY => {
            parse(name, arguments).and_then(|args: McpMemoryQueryArgs| {
                let res = crate::commands::learning::memory_graph_query_exec(
                    app,
                    crate::commands::learning::MemoryGraphQueryArgs {
                        project_id: binding.project_id,
                        query: args.query,
                        limit: args.limit,
                        compact: false,
                        intent: args.intent,
                    },
                )?;
                to_json(&serde_json::json!({ "compactContext": res.compact_context }))
            })
        }
        MEMORY_GRAPH_SAVE => {
            parse(name, arguments).and_then(|args: McpMemorySaveArgs| {
                let res = crate::commands::learning::memory_graph_save_exec(
                    app,
                    crate::commands::learning::MemoryGraphSaveArgs {
                        project_id: binding.project_id,
                        fact: args.fact,
                        category: args.category,
                        files: args.files,
                        card_id: args.card_id,
                        author: Some(binding.agent.as_str().to_string()),
                        wing: None,
                        room: None,
                        supersede_id: None,
                        keywords: args.keywords,
                        relations: args.relations,
                    },
                )?;
                to_json(&res)
            })
        }
        APP_COMMANDS_LIST => parse(name, arguments).and_then(|args| app_commands_list(app, args)),
        _ => return None,
    };
    Some(match outcome {
        Ok(text) => result(&text, false),
        Err(text) => result(&text, true),
    })
}

fn result(text: &str, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

// Campos desconhecidos (inclusive project_id e agent) são ignorados: o projeto e o agente vêm só do Binding.
pub(super) fn parse<T: for<'de> Deserialize<'de>>(tool: &str, arguments: &Value) -> Result<T, String> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };
    serde_json::from_value(normalized.clone()).map_err(|error| {
        let error_text = error.to_string();
        if let Some(hint) = describe_parse_issue(tool, &normalized, &error_text) {
            format!("Argumentos inválidos para {tool} ({error_text}; {hint}): confira o schema da ferramenta.")
        } else {
            format!("Argumentos inválidos para {tool} ({error_text}): confira o schema da ferramenta.")
        }
    })
}

fn describe_parse_issue(tool: &str, arguments: &Value, error_text: &str) -> Option<String> {
    if error_text.starts_with("missing field `") {
        return None;
    }
    let schema = definitions(Locale::default())
        .into_iter()
        .find(|def| def["name"].as_str() == Some(tool))?;
    let properties = schema["inputSchema"]["properties"].as_object()?;
    let Some(obj) = arguments.as_object() else {
        let required: Vec<&str> = schema["inputSchema"]["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        return Some(format!(
            "esperado objeto JSON (obrigatórios: {})",
            if required.is_empty() { "nenhum".to_string() } else { required.join(", ") }
        ));
    };
    let mut issues = Vec::new();
    for (key, value) in obj {
        let Some(prop) = properties.get(key) else {
            continue;
        };
        if !matches_schema_type(value, &prop["type"]) {
            issues.push(format!(
                "campo `{key}` recebeu {}, esperado {}",
                value_kind(value),
                schema_type_label(&prop["type"])
            ));
        }
    }
    if issues.is_empty() {
        None
    } else {
        Some(issues.join("; "))
    }
}

fn value_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn schema_type_label(schema_type: &Value) -> String {
    match schema_type {
        Value::String(s) => s.clone(),
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" | "),
        _ => "valor válido".to_string(),
    }
}

fn matches_schema_type(value: &Value, schema_type: &Value) -> bool {
    if value.is_null() {
        return true;
    }
    match schema_type {
        Value::String(expected) => matches_single_type(value, expected),
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .any(|expected| matches_single_type(value, expected)),
        _ => true,
    }
}

fn matches_single_type(value: &Value, expected: &str) -> bool {
    match expected {
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true,
    }
}

pub(super) fn refusal_or_system(error: &DbError) -> String {
    if error.is_card_refusal() {
        error.to_string()
    } else {
        SYSTEM_FAILURE.to_string()
    }
}


pub(super) fn to_json(value: &impl serde::Serialize) -> ToolText {
    serde_json::to_string(value).map_err(|_| SYSTEM_FAILURE.to_string())
}

#[cfg(test)]
#[path = "../../../tests/mcp_schema_tests.rs"]
mod schema_tests;
