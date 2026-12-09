import { t } from '../../i18n'
import type { AgentState } from './events'

export const STATE_LABELS: Record<AgentState, string> = {
  get sending() {
    return t('team.agentState.sending')
  },
  get thinking() {
    return t('team.agentState.thinking')
  },
  get waiting() {
    return t('team.agentState.waiting')
  },
  get idle() {
    return t('team.agentState.idle')
  },
}

const DOT_CLASSES: Record<AgentState, string> = {
  sending: 'motion-safe:animate-pulse bg-muted',
  thinking: 'motion-safe:animate-pulse bg-ok',
  waiting: 'bg-warn',
  idle: 'bg-faint',
}

export function pausedLabel(): string {
  return t('team.agentState.paused')
}
export const PAUSED_LABEL = 'pausado'
export const PAUSED_DOT_CLASS = 'bg-muted'

export function presenceOf(state: AgentState, paused: boolean): { label: string; dot: string } {
  return paused
    ? { label: pausedLabel(), dot: PAUSED_DOT_CLASS }
    : { label: STATE_LABELS[state], dot: DOT_CLASSES[state] }
}
