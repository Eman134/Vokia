import type UiBadge from '../../ui/UiBadge.vue'
import { currentLocale, i18n } from '../../i18n'
import { COLUMN_LABEL, type TaskCardAction, type BacklogColumn, type BacklogOrigin, type BacklogState } from './backlogTypes'
import type { TaskStageState } from '../orchestration/orchestrationTypes'
import type { BreakdownStatus } from './planBreakdown'

const t = (key: string) => i18n.global.t(key)

type BadgeStatus = InstanceType<typeof UiBadge>['$props']['status']
export type ActionLabel = 'Triar' | 'Revisar' | 'Iniciar'

export const STATE_CHIP: Record<BacklogState, string> = {
  get vazio() { return t('backlog.stateChip.vazio') },
  get triagem() { return t('backlog.stateChip.triagem') },
  get gerando() { return t('backlog.stateChip.gerando') },
  get proposto() { return t('backlog.stateChip.proposto') },
  get vinculado() { return t('backlog.stateChip.vinculado') },
}
export const PLAN_DIALOG_CHIP: Record<BacklogState, string> = {
  get vazio() { return t('backlog.planDialogChip.vazio') },
  get triagem() { return t('backlog.planDialogChip.triagem') },
  get gerando() { return t('backlog.planDialogChip.gerando') },
  get proposto() { return t('backlog.planDialogChip.proposto') },
  get vinculado() { return t('backlog.planDialogChip.vinculado') },
}
export const STATE_BADGE: Record<BacklogState, BadgeStatus> = {
  vazio: 'backlog',
  triagem: 'lote',
  gerando: 'lote',
  proposto: 'precisa de você',
  vinculado: 'trabalhando',
}
export const MICRO_STATUS_BADGE: Record<BreakdownStatus, BadgeStatus> = {
  proposta: 'precisa de você',
  pronto: 'lote',
  'em andamento': 'lote',
  'em revisão': 'precisa de você',
  concluído: 'trabalhando',
}
export const FLOW_STATE_LABEL: Record<TaskStageState, string> = {
  get em_andamento() { return t('backlog.flowState.em_andamento') },
  get aguardando() { return t('backlog.flowState.aguardando') },
  get escalada() { return t('backlog.flowState.escalada') },
  get concluida() { return t('backlog.flowState.concluida') },
}
export const BADGE_DOT: Record<BadgeStatus, string> = {
  trabalhando: 'bg-ok',
  'precisa de você': 'bg-warn',
  livre: 'bg-faint',
  erro: 'bg-danger',
  backlog: 'bg-muted',
  lote: 'bg-accent',
}
export function autoClosedLabel(): string {
  return t('backlog.autoClosed')
}
export const AUTO_CLOSED_LABEL = t('backlog.autoClosed')
export function reopenLabel(): string {
  return t('backlog.reopen')
}
export const REOPEN_LABEL = t('backlog.reopen')
export function reopenMotivePlaceholder(): string {
  return t('backlog.reopenMotivePlaceholder')
}
export const REOPEN_MOTIVE_PLACEHOLDER = t('backlog.reopenMotivePlaceholder')
export const DONE_COLUMN_NAME = 'Done'
export const CLOSED_BY_AUTOMATIC = 'automatico'

function chipLabel(column: BacklogColumn): string {
  return COLUMN_LABEL[column].toLocaleLowerCase(currentLocale())
}

export const COLUMN_CHIP: Partial<Record<BacklogColumn, { label: string; status: BadgeStatus }>> = {
  Ready: { label: chipLabel('Ready'), status: 'lote' },
  'In progress': { label: chipLabel('In progress'), status: 'lote' },
  'In review': { label: chipLabel('In review'), status: 'precisa de você' },
  Done: { label: chipLabel('Done'), status: 'trabalhando' },
}

export const ORIGIN_LABEL: Record<BacklogOrigin, string> = {
  get usuario() { return t('backlog.origin.usuario') },
  get conversa() { return t('backlog.origin.conversa') },
  get agente() { return t('backlog.origin.agente') },
}

export const STATE_ACTION: Partial<Record<BacklogState, ActionLabel>> = {
  vazio: 'Triar',
  proposto: 'Revisar',
}
export const ACTION_ID: Record<ActionLabel, TaskCardAction> = {
  Triar: 'triar',
  Revisar: 'revisar',
  Iniciar: 'iniciar',
}
export const ACTION_TITLE: Record<TaskCardAction, string> = {
  get triar() { return t('backlog.actionTitle.triar') },
  get revisar() { return t('backlog.actionTitle.revisar') },
  get vincular() { return t('backlog.actionTitle.vincular') },
  get iniciar() { return t('backlog.actionTitle.iniciar') },
}

export const FEATURE_COLOR: Record<string, string> = {
  'Pagamento via Pix': 'feature-blue',
  'Painel administrativo': 'feature-green',
  Checkout: 'feature-orange',
  'Cartão parcelado': 'feature-purple',
}
export const DEFAULT_FEATURE_COLOR = 'accent'

export const TRIAGE_STEP_COUNT = 3

export function colorVar(token: string): string {
  return `var(--color-${token})`
}
