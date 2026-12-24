use crate::db::DbError;
use crate::i18n::Locale;
use crate::i18n::TextKey;

pub(super) const MAX_TITLE_CHARS: usize = 200;

pub(super) const PROBLEM_MAX_CHARS: usize = 600;

pub(super) const TOOL_TEXT_PREFIX: &str = "mcpTools";

pub(super) const LIST_LIMIT: usize = 50;

pub(super) const RECENT_ACTIVITY_COUNT: usize = 5;

pub(super) const DEFAULT_COLUMN: &str = "Backlog";

pub(super) const TITLE_TOO_LONG: TextKey = TextKey("mcpResults.titleTooLong");

pub(super) const SYSTEM_FAILURE: TextKey = TextKey("mcpResults.systemFailure");

pub(super) const EMPTY_BACKLOG: TextKey = TextKey("mcpResults.emptyBacklog");

pub(super) const NO_DESCRIPTION: TextKey = TextKey("mcpResults.noDescription");

pub(super) const UPDATE_WITHOUT_FIELDS: TextKey = TextKey("mcpResults.updateWithoutFields");

pub(super) const VARIABLES_FAILURE: TextKey = TextKey("mcpResults.variablesFailure");

pub(super) const NO_VARIABLES_IN_EXCHANGE: TextKey = TextKey("mcpResults.noVariablesInExchange");

pub(super) const INVALID_OP: TextKey = TextKey("mcpResults.invalidOp");

pub(super) const EMPTY_VALUE: TextKey = TextKey("mcpResults.emptyValue");

pub(super) const NON_INTEGER_VALUE: TextKey = TextKey("mcpResults.nonIntegerValue");

pub(super) const UNSUPPORTED_VALUE: TextKey = TextKey("mcpResults.unsupportedValue");

pub(crate) const MAX_DELEGATIONS_PER_REPLY: usize = 5;

pub(super) const DELEGATION_REGISTERED: TextKey = TextKey("mcpResults.delegationRegistered");

pub(super) const DELEGATION_REPLACED: &str = "mcpResults.delegationReplaced";

pub(super) const DELEGATIONS_HEADER: &str = "mcpResults.delegationsHeader";

pub(super) const DELEGATION_CONTINUE: TextKey = TextKey("mcpResults.delegationContinue");

pub(super) const DELEGATION_LIMIT: &str = "mcpResults.delegationLimit";

pub(super) const DELEGATION_GENERAL_KIND: TextKey = TextKey("mcpResults.delegationGeneralKind");

pub(super) const DELEGATION_NO_ITEM: TextKey = TextKey("mcpResults.delegationNoItem");

pub(super) const DELEGATION_NOTICE_STATUS: TextKey = TextKey("mcpResults.delegationNoticeStatus");

pub(super) const DELEGATION_PENDING_STATUS: TextKey = TextKey("mcpResults.delegationPendingStatus");

pub(super) const DELEGATION_NO_PROVIDER: &str = "mcpResults.delegationNoProvider";

pub(super) const DELEGATION_NO_TOOLS: &str = "mcpResults.delegationNoTools";

pub(super) const DELEGATION_TO_SELF: &str = "mcpResults.delegationToSelf";

pub(super) const PROBLEM_EVENT: &str = "harness_problem";

pub(super) const PROBLEM_RECORDED: TextKey = TextKey("mcpResults.problemRecorded");

pub(super) const PROBLEM_EMPTY: TextKey = TextKey("mcpResults.problemEmpty");

pub(super) const PROBLEM_NOTICE: &str = "mcpResults.problemNotice";

pub(super) const PROBLEM_ACTIVITY: &str = "mcpResults.problemActivity";

pub(super) const PROBLEM_DECISION_OPENED: TextKey = TextKey("mcpResults.problemDecisionOpened");

pub(super) const PROBLEM_DECISION_TITLE: &str = "mcpResults.problemDecisionTitle";

pub(super) const PROBLEM_OPTION_SOLVE: TextKey = TextKey("mcpResults.problemOptionSolve");

pub(super) const PROBLEM_OPTION_CONTINUE: TextKey = TextKey("mcpResults.problemOptionContinue");

pub(super) const DECISION_REGISTERED: TextKey = TextKey("mcpResults.decisionRegistered");

pub(super) const DECISION_ALREADY_REGISTERED: TextKey =
    TextKey("mcpResults.decisionAlreadyRegistered");

pub(super) const PLAN_ALREADY_AWAITS_USER: TextKey = TextKey("mcpResults.planAlreadyAwaitsUser");

pub(super) const PROPOSAL_REGISTERED: TextKey = TextKey("mcpResults.proposalRegistered");

pub(super) const PROPOSAL_ALREADY_REGISTERED: TextKey =
    TextKey("mcpResults.proposalAlreadyRegistered");

pub(super) const PROPOSAL_EMPTY_TITLE: TextKey = TextKey("mcpResults.proposalEmptyTitle");

pub(super) const CHECKED_MARK: &str = "[x]";

pub(super) const UNCHECKED_MARK: &str = "[ ]";

pub(super) const CRITERION_DONE: TextKey = TextKey("mcpResults.criterionDone");

pub(super) const CRITERION_UNDONE: TextKey = TextKey("mcpResults.criterionUndone");

// Falha de negócio volta ao agente com a frase do banco; falha de sistema não expõe detalhe.
pub(in crate::mcp) type ToolText = Result<String, String>;

pub(in crate::mcp) fn refusal_or_system(locale: Locale, error: &DbError) -> String {
    if error.is_card_refusal() {
        error.to_string()
    } else {
        SYSTEM_FAILURE.get(locale).to_string()
    }
}

pub(in crate::mcp) fn to_json(locale: Locale, value: &impl serde::Serialize) -> ToolText {
    serde_json::to_string(value).map_err(|_| SYSTEM_FAILURE.get(locale).to_string())
}
