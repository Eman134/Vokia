import { t } from '../../i18n'

export type BacklogState = 'vazio' | 'triagem' | 'gerando' | 'proposto' | 'vinculado'

export type KanbanStage = 'ready' | 'progress' | 'review' | 'done'

export type BacklogTag = string


export type TaskCardAction = 'triar' | 'revisar' | 'vincular' | 'iniciar'

export type BacklogOrigin = 'usuario' | 'conversa' | 'agente'

export type TaskExecutionStyle = 'team' | 'solo'

// Onde o card roda; 'auto' segue a política de worktree do mapa e não é gravado no card.
export type WorkspaceMode = 'auto' | 'worktree' | 'local'

export type BacklogColumn = 'Backlog' | 'Ready' | 'In progress' | 'In review' | 'Done'

export type SprintStatus = 'planejada' | 'ativa' | 'encerrada'

export interface Sprint {
  id: string
  name: string
  goal: string
  startsAt?: number | null
  endsAt?: number | null
  status: SprintStatus
  totalItems: number
  doneItems: number
  createdAt: number
  updatedAt: number
}

export interface SprintDraft {
  name: string
  goal?: string
  startsAt?: number | null
  endsAt?: number | null
  status?: SprintStatus
}

export interface SprintPatch {
  name?: string
  goal?: string
  startsAt?: number | null
  endsAt?: number | null
  status?: SprintStatus
}

export interface TriageQuestion {
  id: string
  text: string
  detail?: string
  options: string[]
  selected?: string
}

export interface ScriptBlock {
  context: string
  files: string[]
  steps: string[]
  done: string[]
  limits: string[]
}

export interface BacklogCriterion {
  id: string
  text: string
  done: boolean
  blocked?: boolean
  blockedReason?: string | null
}

export interface BacklogActivity {
  id: string
  text: string
  at: string
}

export type BacklogLinkKind = 'commit' | 'branch' | 'pr' | 'issue'

export interface BacklogLink {
  id: string
  label: string
  kind?: BacklogLinkKind
  url?: string
}

// Rótulo na tela; o valor interno (API, MCP, vokia-cli) continua o de BacklogColumn.
export const COLUMN_LABEL: Record<BacklogColumn, string> = {
  get Backlog() { return t('backlog.columns.backlog') },
  get Ready() { return t('backlog.columns.ready') },
  get 'In progress'() { return t('backlog.columns.inProgress') },
  get 'In review'() { return t('backlog.columns.inReview') },
  get Done() { return t('backlog.columns.done') },
}

export const MOVABLE_COLUMNS: readonly BacklogColumn[] = ['Backlog', 'Ready', 'In progress', 'In review', 'Done']
export const DEFAULT_COLUMN: BacklogColumn = 'Backlog'
// O dono "voce" é o padrão de card criado pelo usuário; o backend só troca o responsável quando ele é esse.
export const USER_OWNER = 'voce'
export const UNASSIGNED_TEXT = t('backlog.unassigned')
export const isUnassigned = (item: BacklogItem): boolean => item.who === USER_OWNER || item.who === ''
export const AUTO_COLUMNS_HINT = t('backlog.autoColumnsHint', {
  inProgress: COLUMN_LABEL['In progress'],
  inReview: COLUMN_LABEL['In review'],
})
export const READY_COLUMN: BacklogColumn = 'Ready'
export const READY_BLOCKED_HINT = t('backlog.readyBlockedHint', { ready: COLUMN_LABEL.Ready })
export const DELEGATE_LABEL = t('backlog.delegateTo')
// Fora daqui o card já está em execução ou encerrado: não se triam, vinculam nem desvinculam planos.
export const PLANNABLE_COLUMNS: readonly BacklogColumn[] = ['Backlog', 'Ready']
export const OTHER_OPTION = t('backlog.otherOption')
export const QUESTIONS_TITLE = (leader: string): string => t('backlog.questionsTitle', { leader })
export const OTHER_PLACEHOLDER = (leader: string): string => t('backlog.otherPlaceholder', { leader })
export const OTHER_INPUT_LABEL = t('backlog.otherInputLabel')
export const MICRO_SUMMARY = (total: number, done: number): string => t('backlog.microSummary', { total, done })
export const MICRO_EXPLANATION = (leader: string): string => t('backlog.microExplanation', { leader })
export const CONVERSATIONS_LABEL = t('backlog.openConversations')
export const DECISION_QUESTION_PREFIX = 'dec-'
export const MAIN_ACTION_LABEL = t('backlog.action.iniciar')
export const MODAL_STATE_CHIP: Record<BacklogState, string> = {
  get triagem() { return t('backlog.modalStateChip.triagem') },
  get vazio() { return t('backlog.modalStateChip.vazio') },
  get gerando() { return t('backlog.modalStateChip.gerando') },
  get proposto() { return t('backlog.modalStateChip.proposto') },
  get vinculado() { return COLUMN_LABEL.Ready },
}
export const PLAN_HINT: Record<BacklogState, string> = {
  get triagem() { return t('backlog.planHint.triagem') },
  get vazio() { return t('backlog.planHint.vazio') },
  get gerando() { return t('backlog.planHint.gerando') },
  get proposto() { return t('backlog.planHint.proposto') },
  get vinculado() { return t('backlog.planHint.vinculado') },
}

export interface BacklogItem {
  id: string
  publicId?: string
  title: string
  type: 'task' | 'feature'
  state: BacklogState
  stage?: KanbanStage
  triageStep?: 1 | 2 | 3
  parent?: string
  feature?: string
  tags: BacklogTag[]
  description?: string
  plan?: string
  planNote?: string
  // Mensagens literais do usuário sobre o card; só o backend escreve.
  userRequest?: string
  children?: { total: number; done: number }
  who: 'voce' | string
  by: string
  origin: BacklogOrigin
  branch: string | null
  worktreePath: string | null
  // Quem concluiu o card (a validação automática ou o usuário) e quantas devoluções automáticas ele já teve.
  closedBy?: 'usuario' | 'automatico' | null
  autoAttempts?: number
  isNew?: boolean
  column?: BacklogColumn
  priority?: string
  estimate?: string
  effort?: number | null
  executionStyle?: TaskExecutionStyle | null
  workspaceMode?: Exclude<WorkspaceMode, 'auto'> | null
  sprintId?: string | null
  lastActivityAt?: number | null
  closedAt?: number | null
  interactionCount?: number
  questions?: TriageQuestion[]
  criteria?: BacklogCriterion[]
  activity?: BacklogActivity[]
  links?: BacklogLink[]
  error?: BacklogItemError
}

export type RequestOrigin = Exclude<BacklogOrigin, 'agente'>

export const ORIGIN_USER: RequestOrigin = 'usuario'

export interface NewRequestDraft {
  title: string
  description: string
  origin: RequestOrigin
  links: BacklogLink[]
}

export interface BacklogItemError {
  reason: string
}
