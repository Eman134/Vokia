import { t } from '../../i18n'
import type { StateGlyphTone } from '../../ui/stateGlyphs'
import { resolveAgentVisualState } from './agentVisualState'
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

const TONE_DOT_CLASSES: Record<StateGlyphTone, string> = {
  accent: 'bg-accent',
  ok: 'bg-ok',
  warn: 'bg-warn',
  danger: 'bg-danger',
  muted: 'bg-muted',
}

function dotClassFor(state: AgentState, paused: boolean): string {
  const visual = resolveAgentVisualState({ state, paused })
  const base = TONE_DOT_CLASSES[visual.tone]
  return !visual.still && (state === 'sending' || state === 'thinking') ? `motion-safe:animate-pulse ${base}` : base
}

export function pausedLabel(): string {
  return t('team.agentState.paused')
}
export const PAUSED_LABEL = 'pausado'
export const PAUSED_DOT_CLASS = TONE_DOT_CLASSES[resolveAgentVisualState({ state: 'idle', paused: true }).tone]

export function presenceOf(state: AgentState, paused: boolean): { label: string; dot: string } {
  return paused
    ? { label: pausedLabel(), dot: PAUSED_DOT_CLASS }
    : { label: STATE_LABELS[state], dot: dotClassFor(state, false) }
}
