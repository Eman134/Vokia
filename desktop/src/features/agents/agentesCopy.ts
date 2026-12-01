import { i18n } from '../../i18n'

const t = (key: string) => i18n.global.t(key)

export {
  DEFAULT_PROVIDER_LABEL,
  EFFORT_LEVEL_LABEL,
  FALLBACK_PROVIDER_LABEL,
} from './agentFormCopy'

export const PAGE_TITLE = 'Agentes'
export const PAGE_SUBTITLE = 'Quem trabalha no seu time e os papéis que eles assumem.'
export const CONFIGURE_LLMS_LABEL = 'Configurar LLMs'
export const TAB_AGENTS = 'Agentes'
export const TAB_ROLES = 'Papéis'
export const SEARCH_LABEL = 'Buscar por nome ou papel'
export const NEW_AGENT_LABEL = 'Novo agente'
export const NEW_ROLE_LABEL = 'Novo papel'
export const EDIT_LABEL = 'Editar'
export const DELETE_LABEL = 'Excluir'
export const DELETE_CONFIRM_LABEL = 'Excluir papel'
export const NO_AGENTS_TEXT = 'Nenhum agente encontrado.'
export const NO_ROLES_TEXT = 'Nenhum papel cadastrado ainda.'
export const BUILTIN_TEXT = 'Agente embutido: nome, papel, avatar e provedor principal são fixos.'
export const DELETE_AGENT_CONFIRM_LABEL = 'Excluir agente'
export const DELETE_AGENT_MESSAGE = 'Tira o agente do elenco. Os cards dele passam ao Ember; o histórico fica.'
export const ROLE_NAME_LABEL = 'Nome'
export const ROLE_DESCRIPTION_LABEL = 'Descrição'
export const ROLE_INSTRUCTIONS_LABEL = 'Instruções'
export const ROLE_DIALOG_NEW_TITLE = 'Novo papel'
export const ROLE_DIALOG_EDIT_TITLE = 'Editar papel'
export const ROLE_DELETE_MESSAGE = 'Remove o papel. Os agentes que usam o papel precisam trocar antes.'
export const ROLE_EMPTY_INSTRUCTIONS = 'Sem instruções.'
export const ROLE_EMPTY_DESCRIPTION = 'Sem descrição.'
export const EXTRA_INSTRUCTIONS_LABEL = 'Instruções extras'
export const EXTRA_INSTRUCTIONS_HINT = 'Texto livre, lido no prompt deste agente depois das instruções da camada.'
export const EXTRA_INSTRUCTIONS_SAVE_LABEL = 'Salvar instruções'
export const COMMAND_LABEL = 'Comando de invocação'
export const RESTORE_DEFAULT_LABEL = 'Restaurar padrão'

export const SECTION_BRAIN = 'Cérebro'
export const SECTION_KNOWS = 'Sabe'
export const SECTION_DOES = 'Faz'
export const SECTION_RULES = 'Regras'
export const SECTION_NOTIFY = 'Me notificar'

export const TITLE_PLACEHOLDER = 'Descreva o que seu agente faz'
export const DESCRIPTION_PLACEHOLDER = 'Escopo e responsabilidades usadas na delegação'
export const NOTIFICATION_NOTE = 'Silenciar globalmente o app também silencia o agente.'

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
