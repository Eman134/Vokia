import { i18n } from '../../i18n'

const t = (key: string) => i18n.global.t(key)

export const PROJECTS_COPY = {
  get title() { return t('projects.title') },
  get newProject() { return t('projects.newProject') },
  get open() { return t('projects.open') },
  get edit() { return t('common.edit') },
  get save() { return t('common.save') },
  get emptyPath() { return t('projects.emptyPath') },
  get previewHeading() { return t('projects.wizard.previewHeading') },
  get teamNextHeading() { return t('projects.wizard.teamNextHeading') },
  get createsHeading() { return t('projects.wizard.createsHeading') },
  get createsNote() { return t('projects.wizard.createsNote') },
  get linkedRepo() { return t('projects.wizard.linkedRepo') },
  get cliNote() { return t('projects.wizard.cliNote') },
  get teamFooterHint() { return t('projects.wizard.teamFooterHint') },
  get continueToRequest() { return t('projects.wizard.continueToRequest') },
  get mapPreviewHeading() { return t('projects.wizard.mapPreviewHeading') },
  get mapPreviewNote() { return t('projects.wizard.mapPreviewNote') },
  get sharedHeading() { return t('projects.wizard.sharedHeading') },
  get sharedNote() { return t('projects.wizard.sharedNote') },
  get back() { return t('common.back') },
  get cancel() { return t('common.cancel') },
  get choose() { return t('projects.wizard.choose') },
  get pickFolder() { return t('projects.wizard.pickFolder') },
  get createWithoutRequest() { return t('projects.wizard.createWithoutRequest') },
  get summaryHeading() { return t('projects.wizard.summaryHeading') },
}

export const PROJECTS_TITLE = 'Seus projetos'
export const NEW_PROJECT_LABEL = 'Novo projeto'
export const OPEN_LABEL = 'Abrir'
export const EDIT_LABEL = 'Editar'
export const SAVE_LABEL = 'Salvar'
export const EMPTY_PATH_TEXT = 'Sem pasta definida'

export function getStepTitles(): readonly string[] {
  return [t('projects.steps.newProject'), t('projects.steps.buildTeam'), t('projects.steps.gettingStarted')]
}
export const STEP_TITLES = ['Novo projeto', 'Montar o time', 'Primeiro pedido'] as const
export const PREVIEW_HEADING = 'Prévia em Projetos'
export const TEAM_NEXT_HEADING = 'Time no próximo passo'
export const CREATES_HEADING = 'O que a Vokia cria'
export function getCreatesItems(): readonly { name: string; text: string }[] {
  return [
    { name: '.vokia/', text: t('projects.wizard.createsVokia') },
    { name: 'worktrees/', text: t('projects.wizard.createsWorktrees') },
  ]
}
export const CREATES_ITEMS = [
  { name: '.vokia/', text: 'memória, plano e camadas do projeto' },
  { name: 'worktrees/', text: 'um por feature, fora da sua branch' },
] as const
export const CREATES_NOTE = 'Nada é enviado ao GitHub sem a sua aprovação.'
export const LINKED_REPO_LABEL = 'Vinculado ao GitHub'
export const CLI_NOTE = 'Claude Code e Codex logados'
export const SAMPLE_TEAM_PREVIEW = ['Ember', 'Davi', 'Nina'] as const

export const TEAM_FOOTER_HINT = 'dá para mudar o time a qualquer momento'
export const CONTINUE_TO_REQUEST_LABEL = 'Continuar para o pedido'
export const MAP_PREVIEW_HEADING = 'Prévia do mapa'
export const MAP_PREVIEW_NOTE = '3 agentes · líder distribui'
export const SHARED_HEADING = 'Agentes compartilhados'
export const SHARED_NOTE =
  'Os pedidos deste projeto entram na mesma fila de cada agente. A memória de cada projeto continua separada. O agente leva só o que aprendeu sobre o próprio jeito de trabalhar.'

export const BACK_LABEL = 'Voltar'
export const CANCEL_LABEL = 'Cancelar'
export const CHOOSE_LABEL = 'Escolher'
export const PICK_FOLDER_LABEL = 'Escolher pasta'
export const CREATE_WITHOUT_REQUEST_LABEL = 'Criar sem pedido'

export const SUMMARY_HEADING = 'Resumo do projeto'
