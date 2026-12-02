import { i18n } from '../../i18n'

const t = (key: string) => i18n.global.t(key)

export {
  DEFAULT_PROVIDER_LABEL,
  EFFORT_LEVEL_LABEL,
  FALLBACK_PROVIDER_LABEL,
} from './agentFormCopy'

export const PAGE_TITLE = t('agents.pageTitle')
export const PAGE_SUBTITLE = t('agents.pageSubtitle')
export const CONFIGURE_LLMS_LABEL = t('agents.configureLlms')
export const TAB_AGENTS = t('agents.tabAgents')
export const TAB_ROLES = t('agents.tabRoles')
export const SEARCH_LABEL = t('agents.searchLabel')
export const NEW_AGENT_LABEL = t('agents.newAgent')
export const NEW_ROLE_LABEL = t('agents.newRole')
export const EDIT_LABEL = t('common.edit')
export const DELETE_LABEL = t('common.delete')
export const DELETE_CONFIRM_LABEL = t('agents.deleteRoleConfirm')
export const NO_AGENTS_TEXT = t('agents.noAgents')
export const NO_ROLES_TEXT = t('agents.noRoles')
export const BUILTIN_TEXT = t('agents.builtinText')
export const DELETE_AGENT_CONFIRM_LABEL = t('agents.deleteAgentConfirm')
export const DELETE_AGENT_MESSAGE = t('agents.deleteAgentMessage')
export const ROLE_NAME_LABEL = t('agents.roleName')
export const ROLE_DESCRIPTION_LABEL = t('agents.roleDescription')
export const ROLE_INSTRUCTIONS_LABEL = t('agents.roleInstructions')
export const ROLE_DIALOG_NEW_TITLE = t('agents.roleDialogNewTitle')
export const ROLE_DIALOG_EDIT_TITLE = t('agents.roleDialogEditTitle')
export const ROLE_DELETE_MESSAGE = t('agents.roleDeleteMessage')
export const ROLE_EMPTY_INSTRUCTIONS = t('agents.roleEmptyInstructions')
export const ROLE_EMPTY_DESCRIPTION = t('agents.roleEmptyDescription')
export const EXTRA_INSTRUCTIONS_LABEL = t('agents.extraInstructions')
export const EXTRA_INSTRUCTIONS_HINT = t('agents.extraInstructionsHint')
export const EXTRA_INSTRUCTIONS_SAVE_LABEL = t('agents.extraInstructionsSave')
export const COMMAND_LABEL = t('agents.commandLabel')
export const RESTORE_DEFAULT_LABEL = t('agents.restoreDefault')

export const SECTION_BRAIN = t('agents.sectionBrain')
export const SECTION_KNOWS = t('agents.sectionKnows')
export const SECTION_DOES = t('agents.sectionDoes')
export const SECTION_RULES = t('agents.sectionRules')
export const SECTION_NOTIFY = t('agents.sectionNotify')

export const TITLE_PLACEHOLDER = t('agents.titlePlaceholder')
export const DESCRIPTION_PLACEHOLDER = t('agents.descriptionPlaceholder')
export const NOTIFICATION_NOTE = t('agents.notificationNote')

export const AGENTS_COPY = {
  get pageTitle() { return t('agents.pageTitle') },
  get pageSubtitle() { return t('agents.pageSubtitle') },
  get configureLlms() { return t('agents.configureLlms') },
  get tabAgents() { return t('agents.tabAgents') },
  get tabRoles() { return t('agents.tabRoles') },
  get searchLabel() { return t('agents.searchLabel') },
  get newAgent() { return t('agents.newAgent') },
  get newRole() { return t('agents.newRole') },
  get edit() { return t('common.edit') },
  get delete() { return t('common.delete') },
  get deleteConfirm() { return t('agents.deleteRoleConfirm') },
  get noAgents() { return t('agents.noAgents') },
  get noRoles() { return t('agents.noRoles') },
  get builtinText() { return t('agents.builtinText') },
  get deleteAgentConfirm() { return t('agents.deleteAgentConfirm') },
  get deleteAgentMessage() { return t('agents.deleteAgentMessage') },
  get roleName() { return t('agents.roleName') },
  get roleDescription() { return t('agents.roleDescription') },
  get roleInstructions() { return t('agents.roleInstructions') },
  get roleDialogNewTitle() { return t('agents.roleDialogNewTitle') },
  get roleDialogEditTitle() { return t('agents.roleDialogEditTitle') },
  get roleDeleteMessage() { return t('agents.roleDeleteMessage') },
  get roleEmptyInstructions() { return t('agents.roleEmptyInstructions') },
  get roleEmptyDescription() { return t('agents.roleEmptyDescription') },
  get extraInstructions() { return t('agents.extraInstructions') },
  get extraInstructionsHint() { return t('agents.extraInstructionsHint') },
  get extraInstructionsSave() { return t('agents.extraInstructionsSave') },
  get commandLabel() { return t('agents.commandLabel') },
  get restoreDefault() { return t('agents.restoreDefault') },
  get sectionBrain() { return t('agents.sectionBrain') },
  get sectionKnows() { return t('agents.sectionKnows') },
  get sectionDoes() { return t('agents.sectionDoes') },
  get sectionRules() { return t('agents.sectionRules') },
  get sectionNotify() { return t('agents.sectionNotify') },
  get titlePlaceholder() { return t('agents.titlePlaceholder') },
  get descriptionPlaceholder() { return t('agents.descriptionPlaceholder') },
  get notificationNote() { return t('agents.notificationNote') },
}
