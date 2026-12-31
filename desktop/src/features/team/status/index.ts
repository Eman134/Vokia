import { t } from '../../../i18n'
import type { StateGlyphTone } from '../../../ui/stateGlyphs'
import {
  formatVisualStateText,
  resolveAgentVisualState,
  resolveTeamStatusVisual,
  type AgentVisualState,
} from '../agentVisualState'
import { textNamesAgent } from '../agentVisualText'
import type { AgentProfile } from '../teamApi'
import { errorSummary } from '../errorSummary'
import { doneRule } from './doneRule'
import { errorRule } from './errorRule'
import { needsYouRule } from './needsYouRule'
import { pausedRule } from './pausedRule'
import { restRule } from './restRule'
import type { StatusCopy, StatusRule, TeamStatus, TeamStatusInput } from './types'
import { workingRule } from './workingRule'

export { resolveAgentVisualState, resolveTeamStatusVisual }
export type { StatusCopy, StatusRule, TeamStatus, TeamStatusInput } from './types'

export const STATUS_RULES: readonly StatusRule[] = [
  pausedRule,
  errorRule,
  needsYouRule,
  workingRule,
  doneRule,
  restRule,
]
export const STATUS_PRIORITY: readonly TeamStatus[] = STATUS_RULES.map((rule) => rule.status)
export const DONE_HOLD_MS = 15000

export const STATUS_COPY: Record<Exclude<TeamStatus, 'working' | 'needs-you' | 'error'>, StatusCopy> = {
  paused: {
    get status() {
      return t('team.status.paused.status')
    },
    get detail() {
      return t('team.status.paused.detail')
    },
    get placeholder() {
      return t('team.status.paused.placeholder')
    },
  },
  done: {
    get status() {
      return t('team.status.done.status')
    },
    get detail() {
      return t('team.status.done.detail')
    },
    get placeholder() {
      return t('team.status.done.placeholder')
    },
  },
  rest: {
    get status() {
      return t('team.status.rest.status')
    },
    get detail() {
      return t('team.status.rest.detail')
    },
    get placeholder() {
      return t('team.status.rest.placeholder')
    },
  },
}

const TONE_RING: Record<StateGlyphTone, string> = {
  accent: 'stroke-accent',
  ok: 'stroke-ok',
  warn: 'stroke-warn',
  danger: 'stroke-danger',
  muted: 'stroke-muted',
}

export const STATUS_RING: Record<TeamStatus, string> = {
  paused: TONE_RING[resolveTeamStatusVisual('paused').tone],
  error: TONE_RING[resolveTeamStatusVisual('error').tone],
  'needs-you': TONE_RING[resolveTeamStatusVisual('needs-you').tone],
  working: TONE_RING[resolveTeamStatusVisual('working').tone],
  done: TONE_RING[resolveTeamStatusVisual('done').tone],
  rest: TONE_RING[resolveTeamStatusVisual('rest').tone],
}

export function resolveTeamStatus(input: TeamStatusInput): TeamStatus {
  return STATUS_RULES.find((rule) => rule.applies(input))?.status ?? 'rest'
}

// O erro real vai no título do status; sem mensagem o título fica vazio, sem texto fixo.
export function errorCopy(message: string): StatusCopy {
  return { status: errorSummary(message).title, detail: '', placeholder: t('team.status.errorPlaceholder') }
}

// O contador de decisões já mostra quantas esperam; repetir aqui só polui a barra.
export function needsYouCopy(visual: AgentVisualState): StatusCopy {
  return {
    status: formatVisualStateText(visual, t),
    detail: '',
    placeholder: t('team.status.needsYou.placeholder'),
  }
}

export function workingCopy(agents: readonly AgentProfile[], stepLabel?: string, visual?: AgentVisualState): StatusCopy {
  if (agents.length > 1) {
    return {
      status: stepLabel || t('team.status.working.runningTasks'),
      detail: stepLabel ?? '',
      placeholder: t('team.composer.placeholderProjects'),
    }
  }
  const [agent] = agents
  const placeholder = t('team.status.working.messageTo', { name: agent.name })
  if (stepLabel && visual && textNamesAgent(visual, agent.name)) return { status: stepLabel, detail: '', placeholder }
  return {
    status: stepLabel ? agent.name : t('team.status.working.agentWorking', { name: agent.name }),
    detail: stepLabel ?? t('team.status.working.oneAgent'),
    placeholder,
  }
}
