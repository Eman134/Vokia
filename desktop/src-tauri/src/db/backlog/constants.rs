
pub const BACKLOG_LABEL_MAX_CHARS: usize = 32;
pub const GIT_REF_KINDS: &[&str] = &["commit", "branch", "pr", "issue"];
pub(super) const DEFAULT_COLUMN: &str = "Backlog";
pub(super) const IN_PROGRESS_COLUMN: &str = "In progress";
pub(super) const IN_REVIEW_COLUMN: &str = "In review";
pub const BOARD_COLUMNS: &[&str] = &["Backlog", "Ready", IN_PROGRESS_COLUMN, "In review", "Done"];
pub(super) const MOVABLE_COLUMNS: &[&str] = BOARD_COLUMNS;
pub const BACKLOG_PRIORITIES: &[&str] = &["Baixa", "Média", "Alta", "Urgente"];
pub const EXECUTION_STYLES: &[&str] = &["team", "solo"];
pub(super) const ITEM_TYPES: &[&str] = &["task", "feature"];
pub(super) const ITEM_STATES: &[&str] = &["vazio", "triagem", "gerando", "proposto", "vinculado"];
pub(super) const MICRO_TASK_STATUSES: &[&str] = &["proposta", "ready", "em andamento", "em revisão", "feito"];
pub(super) const EMPTY_PLAN: &str = "vazio";
pub(super) const PROPOSED_PLAN: &str = "proposto";
pub(super) const LINKED_PLAN: &str = "vinculado";
pub const PLAN_STATES: &[&str] = &[EMPTY_PLAN, PROPOSED_PLAN, LINKED_PLAN];
pub(super) const PROPOSAL_REQUIRED: &str = "A proposta do plano não pode ser vazia.";
pub(super) const LINKED_PLAN_REQUIRED: &str = "O plano vinculado precisa de id e nome.";
pub(super) const ROTEIRO_REFUSED_NOTE: &str = "Plano vinculado sem criar as etapas";
pub(super) const LINKED_PLAN_INCOMPLETE: &str = "os dados do plano vinculado estão incompletos.";
pub(super) const CHILDREN_INCOMPLETE: &str = "o total e os feitos dos filhos precisam vir juntos.";
pub(super) const ITEM_WITH_ERROR: &str = "o item tem erro de leitura e não pode ser gravado de novo.";
pub(super) const FALLBACK_ITEM_TYPE: &str = "task";
pub(super) const FALLBACK_ITEM_STATE: &str = "vazio";
pub(super) const ORIGIN_USER: &str = "usuario";
pub(super) const ORIGIN_CONVERSATION: &str = "conversa";
pub(super) const ORIGIN_AGENT: &str = "agente";
pub(super) const ORIGINS: &[&str] = &[ORIGIN_USER, ORIGIN_CONVERSATION, ORIGIN_AGENT];
pub(super) const DONE_COLUMN: &str = "Done";
pub(super) const READY_COLUMN: &str = "Ready";
// Done é do usuário ou da validação final: o agente não move o card para lá nem para Ready.
pub const AGENT_FORBIDDEN_COLUMNS: &[&str] = &[READY_COLUMN, DONE_COLUMN];
// Etiqueta de andamento entra quando a execução começa; as de planejamento saem nesse momento.
pub(super) const IN_PROGRESS_LABEL: &str = "em andamento";
pub(super) const PLANNING_LABELS: &[&str] = &["triagem", "plano-pronto"];
pub(super) const CLOSED_BY_USER: &str = "usuario";
pub(super) const CLOSED_BY_AUTOMATIC: &str = "automatico";
pub(super) const CLOSERS: &[&str] = &[CLOSED_BY_USER, CLOSED_BY_AUTOMATIC];
pub(super) const USER_OWNER: &str = "voce";
pub(super) const USER_ACTOR_NAME: &str = "Você";
pub(super) const USER_CARD_TYPE: &str = "feature";
pub(super) const AGENT_CARD_TYPE: &str = "task";
pub(super) const NEW_CARD_STATE: &str = "vazio";
pub(super) const TRIAGE_CARD_STATE: &str = "triagem";
pub(super) const USER_CREATED_TEXT: &str = "Pedido criado por você.";
pub(super) const CONVERSATION_CREATED_TEXT: &str = "Pedido criado a partir de uma mensagem da conversa.";
pub(super) const ACTIVITY_TIME_FORMAT: &str = "%d/%m/%Y, %H:%M:%S";
pub(super) const PLAN_CARD_CREATED_TEXT: &str = "Etapa criada pelo plano aceito do item";
pub(super) const PLAN_IMPORTED_TEXT: &str = "Plano importado";
pub(super) const USER_REQUEST_SEPARATOR: &str = "\n\n---\n";
pub(super) const USER_REQUEST_EDIT_LABEL: &str = "o pedido do usuário";

// Só pontuação de frase: `+` e `#` no fim mudam o sentido (C, C++, C#).
pub(super) const SENTENCE_PUNCTUATION: &[char] = &['.', '!', '?', ':', ';', ',', '…'];

pub(super) const TEAM_WORD: &str = "time";
