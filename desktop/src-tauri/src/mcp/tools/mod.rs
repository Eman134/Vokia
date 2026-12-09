use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::db::{
    DbError, AGENT_FORBIDDEN_COLUMNS, ARTIFACT_KINDS, BACKLOG_LABEL_MAX_CHARS, BOARD_COLUMNS,
    REQUEST_KIND_VALUES, WHEN_EVENT_VALUES,
};
use crate::events::DecisionKind;
use crate::orchestrator::delegation_brief::{
    DONE_MAX_CHARS, LIMITS_MAX_CHARS, RETURNS_MAX_CHARS, TASK_MAX_CHARS, WHAT_MAX_CHARS,
    WHEN_MAX_CHARS, WHERE_MAX_CHARS, WHY_MAX_CHARS,
};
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

const MAX_DELEGATIONS_PER_REPLY: usize = 5;
const DELEGATION_REGISTERED: &str = "Delegação registrada.";
const DELEGATION_CONTINUE: &str =
    "Pode registrar outra delegação; quando não houver mais pedidos, termine a resposta.";
const DELEGATION_LIMIT: &str = "Limite de delegações por resposta atingido.";
const DELEGATION_GENERAL_KIND: &str = "geral";
const DELEGATION_NO_ITEM: &str = "sem item";
const DELEGATION_NOTICE_STATUS: &str = "aviso, com retorno a você";
const DELEGATION_PENDING_STATUS: &str = "pendente";
const DELEGATION_TO_SELF: &str = "Você não pode delegar a si mesmo.";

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
    post_channel_message, propose_request, request_decision, set_variable,
};

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
struct McpMemoryQueryArgs {
    query: String,
    #[serde(default)]
    limit: Option<usize>,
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
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_COORDINATOR_MAX_BYTES: usize = 13_470;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_WORKER_MAX_BYTES: usize = 11_360;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn definitions_for_scope(scope: ToolScope) -> Vec<Value> {
    definitions()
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

pub(crate) fn is_tool(name: &str) -> bool {
    definitions()
        .iter()
        .any(|definition| definition["name"].as_str() == Some(name))
}

pub fn definitions() -> Vec<Value> {
    let movable: Vec<&str> = BOARD_COLUMNS
        .iter()
        .copied()
        .filter(|column| !AGENT_FORBIDDEN_COLUMNS.contains(column))
        .collect();
    let decision_kinds = decision_kind_names();
    let artifact_kinds: Vec<&str> = ARTIFACT_KINDS.iter().map(|kind| kind.kind).collect();
    vec![
        tool(
            LIST_BACKLOG,
            "Lista os cards do backlog do projeto (até 50, os mais recentes).",
            json!({ "column": { "type": "string", "enum": BOARD_COLUMNS } }),
            &[],
        ),
        tool(
            READ_CARD,
            "Lê um card do backlog: coluna, dono, origem, descrição e atividades recentes.",
            json!({ "id": { "type": "string" } }),
            &["id"],
        ),
        tool(
            CREATE_CARD,
            "Cria um card no backlog já em triagem (leia o código, pergunte via request_decision se faltar definição e grave o plano via save_item_plan antes de delegar a implementação); o título não pode repetir o de outro card.",
            json!({
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "description": { "type": "string" },
                "team": { "type": "string", "description": "Id ou nome do time responsável; só o Ember usa, e o líder disponível do time passa a ser o responsável do card." },
            }),
            &["title"],
        ),
        tool(
            MOVE_CARD,
            "Move um card seu, ou o da conversa atual, para outra coluna.",
            json!({
                "id": { "type": "string" },
                "column": { "type": "string", "enum": movable },
            }),
            &["id", "column"],
        ),
        tool(
            UPDATE_CARD,
            "Edita título/descrição/esforço/modo de execução de um card, marca etapas concluídas (completed_stage_ids) e retorna a próxima etapa pendente.",
            json!({
                "id": { "type": "string" },
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "description": { "type": "string" },
                "effort": { "type": "integer", "enum": [1, 2, 3, 5, 8, 13], "description": "Esforço Fibonacci (1, 2, 3, 5, 8 ou 13)." },
                "execution_style": { "type": "string", "enum": ["team", "solo"] },
                "completed_stage_ids": { "type": "array", "items": { "type": "string" } },
            }),
            &["id"],
        ),
        tool(
            BACKLOG_ADD_LABEL,
            "Adiciona uma etiqueta a um card do backlog; a etiqueta não pode repetir uma que o card já tem, sem diferença de maiúsculas.",
            json!({
                "item_id": { "type": "string" },
                "label": { "type": "string", "maxLength": BACKLOG_LABEL_MAX_CHARS },
            }),
            &["item_id", "label"],
        ),
        tool(
            BACKLOG_REMOVE_LABEL,
            "Remove uma etiqueta de um card do backlog.",
            json!({
                "item_id": { "type": "string" },
                "label": { "type": "string" },
            }),
            &["item_id", "label"],
        ),
        tool(
            BACKLOG_SET_RESPONSIBLE,
            "Define ou troca o agente responsável por um card do backlog (opcionalmente public_id curto e execution_style team|solo).",
            json!({
                "item_id": { "type": "string" },
                "agent": { "type": "string" },
                "public_id": { "type": "string", "description": "Código curto do card (ex: FIL01, ANIM01)." },
                "execution_style": { "type": "string", "enum": ["team", "solo"] },
            }),
            &["item_id", "agent"],
        ),
        tool(
            SUBMIT_FOR_REVIEW,
            "Envia o card para In review e abre o popup de validação final para o usuário concluir ou devolver a task. Chame somente quando toda a implementação e validação estiverem concluídas.",
            json!({
                "item_id": { "type": "string", "description": "ID do card (opcional dentro de um turno de card)." },
                "note": { "type": "string", "description": "Resumo curto do que foi entregue/validado." },
            }),
            &[],
        ),
        tool(
            BACKLOG_ARCHIVE_ITEM,
            "Arquiva um card do backlog: ele sai do quadro e das listagens, mas pode ser restaurado.",
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            BACKLOG_RESTORE_ITEM,
            "Restaura um card arquivado do backlog.",
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            BACKLOG_DELETE_ITEM,
            "Remove um card do backlog de vez. Não remove card em andamento nem card com plano.",
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            REQUEST_DECISION,
            "Pede uma decisão ao usuário com pergunta direta e curta (title). Use detail apenas para contexto breve, NUNCA cole planos completos ou listas de passos aqui (para planos use save_item_plan). Depois de chamar, termine a resposta.",
            json!({
                "kind": { "type": "string", "enum": decision_kinds },
                "title": { "type": "string" },
                "detail": { "type": "string" },
                "options": { "type": "array", "items": { "type": "string" } },
            }),
            &["kind", "title"],
        ),
        tool(
            PROPOSE_REQUEST,
            "Indica que esta resposta merece virar um pedido no backlog; o usuário decide com um botão. Não espera resposta: continue e escreva o texto normalmente.",
            json!({
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "detail": { "type": "string" },
            }),
            &["title"],
        ),
        tool(
            DELEGATE,
            "Delega a outro agente (até 5 por resposta; sem notify:true, informe agent, task, what, why, done e returns; com notify:true, informe só agent e task). Não parafraseie o pedido do usuário: o card o traz literal.",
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
            GET_VARIABLES,
            "Lista as variáveis da tarefa que você pode ver, com tipo, escopo e valor.",
            json!({}),
            &[],
        ),
        tool(
            SET_VARIABLE,
            "Grava uma variável da tarefa. Variáveis da tarefa são compartilhadas por padrão: todos os agentes leem e alteram. Use share false só para rascunho pessoal, visível apenas a você; share só vale ao criar a variável. op set troca o valor; op append acrescenta um item a uma lista.",
            json!({
                "name": { "type": "string" },
                "op": { "type": "string", "enum": [OP_SET, OP_APPEND] },
                "value": { "type": ["string", "integer"] },
                "share": { "type": "boolean" },
            }),
            &["name", "op", "value"],
        ),
        tool(
            GET_ORCHESTRATION,
            "Lê os times, as camadas e as regras de passagem do Vokia, com a posição de cada agente.",
            json!({}),
            &[],
        ),
        tool(
            LIST_AGENTS,
            "Lista os agentes do elenco, com nome, papel e instruções.",
            json!({}),
            &[],
        ),
        tool(
            SAVE_ITEM_PLAN,
            &format!(
                "Grava o plano de um card do backlog. state vazio limpa o plano; proposto exige proposal; vinculado exige plan com id (ID público curto), name (título bem resumido) e meta (estimativa para execução por LLM em minutos, ex: '~5min', '~15min'). Defina public_id bem curto (ex: FIL01, ANIM01) na triagem. {}",
                crate::plan_proposal::PLAN_PROTOCOL_HINT
            ),
            json!({
                "item_id": { "type": "string" },
                "state": { "type": "string" },
                "public_id": { "type": "string", "description": "Identificador público curto do card (ex: FIL01, ANIM01)." },
                "proposal": { "type": "string", "description": "Texto do plano no formato #plano-pronto." },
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
            ARTIFACT_SET_CRITERION,
            "Marca ou desmarca um critério do plano de um card. artifact_id é plano-<id do card>; criterion_id é c<n>, onde n é o número da etapa do plano.",
            json!({
                "artifact_id": { "type": "string" },
                "criterion_id": { "type": "string" },
                "done": { "type": "boolean" },
            }),
            &["artifact_id", "criterion_id", "done"],
        ),
        tool(
            ARTIFACT,
            "Gerencia artefatos do projeto (documentos, especificações, checklists, decisões, arquiteturas e arquivos locais como vídeo, imagem, áudio ou PDF). Opções de op: list, read, create, update, check.",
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
            LIST_MOVEMENTS,
            "Lista as passagens de trabalho recentes entre agentes do projeto.",
            json!({}),
            &[],
        ),
        tool(
            POST_CHANNEL_MESSAGE,
            "Escreve uma mensagem num canal do projeto do qual você é membro.",
            json!({
                "channel": { "type": "string" },
                "text": { "type": "string" },
            }),
            &["channel", "text"],
        ),
        tool(
            MEMORY_GRAPH_QUERY,
            "Consulta o grafo de memória do projeto (decisões, palavras-chave, memórias, arquivos e cards conectados em 2-hop). Use ANTES de editar ou planejar passando palavras-chave ou o ID da task (ex: 'item-123') para obter contexto enxuto e relevante.",
            json!({
                "query": { "type": "string", "description": "Palavras-chave, ID da task (ex: item-123), arquivo ou conceito para buscar no grafo." },
                "limit": { "type": "integer" },
            }),
            &["query"],
        ),
        tool(
            MEMORY_GRAPH_SAVE,
            "Salva decisão arquitetural, visão macro ou mapa de arquivos no grafo (palavras-chave, arquivos, task). Plano/artefato: só id e título, sem copiar o conteúdo.",
            json!({
                "fact": { "type": "string" },
                "category": { "type": "string", "description": "decisao | macro | mapa-arquivos | padrao" },
                "keywords": { "type": "array", "items": { "type": "string" }, "description": "Palavras-chave de domínio para conectar no grafo." },
                "files": { "type": "array", "items": { "type": "string" } },
                "card_id": { "type": "string" },
            }),
            &["fact"],
        ),
        // Sem execução em `call`: o protocolo repassa ao dispatcher, que pede o consentimento.
        tool(
            FIRECRAWL,
            "Lê no Vokia: firecrawl_scrape {url}, firecrawl_parse {filePath} (PDF/Office). firecrawl_search {query} usa a nuvem e pede consentimento.",
            json!({ "tool": { "type": "string" }, "arguments": { "type": "object" } }),
            &["tool"],
        ),
        // Sem execução em `call`: é assíncrona e o protocolo a chama direto, com a pasta e as autorizações do Binding.
        tool(
            SHELL,
            "Roda comandos bash na pasta do projeto, em paralelo. Fora da allowlist pede autorização. Devolve exit, stdout e stderr.",
            json!({
                "commands": { "type": "array", "items": { "type": "string" }, "maxItems": shell::MAX_COMMANDS },
                "timeoutMs": { "type": "integer" },
            }),
            &["commands"],
        ),
        tool(
            APP_COMMANDS_LIST,
            "Lista os comandos administrativos do Vokia (papéis, agentes, orquestração, provedores, canais, projetos, configurações) com o schema de cada um.",
            json!({ "domain": { "type": "string", "enum": COMMAND_DOMAINS } }),
            &[],
        ),
        tool(
            APP_COMMAND_CALL,
            "Executa um comando administrativo do Vokia pelo nome, com os argumentos do schema listado por app_commands_list.",
            json!({
                "name": { "type": "string" },
                "arguments": { "type": "object" },
            }),
            &["name"],
        ),
    ]
}

pub(super) fn decision_kind_names() -> Vec<&'static str> {
    DecisionKind::ALL
        .into_iter()
        .map(DecisionKind::as_str)
        .collect()
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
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
        REQUEST_DECISION => parse(name, arguments).and_then(|args| request_decision(binding, args)),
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
        MEMORY_GRAPH_QUERY => {
            parse(name, arguments).and_then(|args: McpMemoryQueryArgs| {
                let res = crate::commands::learning::memory_graph_query_exec(
                    app,
                    crate::commands::learning::MemoryGraphQueryArgs {
                        project_id: binding.project_id,
                        query: args.query,
                        limit: args.limit,
                        compact: false,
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
    let schema = definitions()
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
