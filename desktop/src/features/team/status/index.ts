import { t } from '../../../i18n'
import type { AgentProfile } from '../teamApi'
import { errorSummary } from '../errorSummary'
import { doneRule } from './doneRule'
import { errorRule } from './errorRule'
import { needsYouRule } from './needsYouRule'
import { pausedRule } from './pausedRule'
import { restRule } from './restRule'
import type { StatusCopy, StatusRule, TeamStatus, TeamStatusInput } from './types'
import { workingRule } from './workingRule'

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

export const STATUS_RING: Record<TeamStatus, string> = {
  paused: 'stroke-danger',
  error: 'stroke-danger',
  'needs-you': 'stroke-danger',
  working: 'stroke-ok',
  done: 'stroke-ok',
  rest: 'stroke-faint',
}

export function resolveTeamStatus(input: TeamStatusInput): TeamStatus {
  return STATUS_RULES.find((rule) => rule.applies(input))?.status ?? 'rest'
}

// O erro real vai no título do status; sem mensagem o título fica vazio, sem texto fixo.
export function errorCopy(message: string): StatusCopy {
  return { status: errorSummary(message).title, detail: '', placeholder: t('team.status.errorPlaceholder') }
}

// O contador de decisões já mostra quantas esperam; repetir aqui só polui a barra.
export function needsYouCopy(): StatusCopy {
  return {
    status: t('team.status.needsYou.status'),
    detail: '',
    placeholder: t('team.status.needsYou.placeholder'),
  }
}

export function workingCopy(agents: readonly AgentProfile[], stepLabel?: string): StatusCopy {
  if (agents.length > 1) {
    return {
      status: stepLabel || t('team.status.working.runningTasks'),
      detail: stepLabel ?? '',
      placeholder: t('team.composer.placeholderProjects'),
    }
  }
  const [agent] = agents
  return {
    status: stepLabel ? agent.name : t('team.status.working.agentWorking', { name: agent.name }),
    detail: stepLabel ?? t('team.status.working.oneAgent'),
    placeholder: t('team.status.working.messageTo', { name: agent.name }),
  }
}
