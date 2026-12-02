import { i18n, t } from '../../i18n'
import type { Agent } from '../team/events'

export type NowTab = 'todos' | Agent
export type AgentStatus = 'trabalhando' | 'precisa de você' | 'pausado' | 'livre'

export const NOW_TAB_LABEL = t('panel.nowTab')
export const ALL_TAB_LABEL = t('panel.allTab')
export const PAUSE_LABEL = t('panel.pause')
export const RESUME_LABEL = t('panel.resume')
export const OPEN_CHAT_LABEL = t('panel.openChat')
export const INTERRUPTED_TITLE = t('panel.interruptedTitle')
export const INTERRUPTED_NOTE = t('panel.interruptedNote')
export const RESUME_LEADER_LABEL = t('panel.resumeLeader')
export const RESUME_REQUEST_LABEL = t('panel.resume')
export const DISCARD_LABEL = t('panel.discard')
export const PAUSED_STEP = t('panel.pausedStep')
export const NOW_TITLE = t('panel.nowTitle')
export const RECENT_TITLE = t('panel.recentTitle')
export const QUEUE_TITLE = t('panel.queueTitle')
export const DONE_TODAY_LABEL = t('panel.doneToday')
export const YOU_LABEL = t('panel.you')
export const NO_TASK_TEXT = t('panel.noTask')
export const NO_RECENT_TEXT = t('panel.noRecent')
export const MINUTE_MS = 60000

export function agentTabLabel(name: string, queued: number): string {
  return queued > 0 ? t('panel.agentTabQueued', { name, queued }) : name
}

export function PAUSED_BADGE(count: number): string {
  return i18n.global.t('panel.pausedBadge', { count }, count)
}

export function pausedEntryLabel(agentName: string, projectName: string | undefined): string {
  return `${agentName} · ${projectName ?? t('panel.pausedProjectFallback')}`
}

export function pauseNotice(agentName: string, paused: boolean): string {
  return paused
    ? t('panel.pausedNotice', { agent: agentName })
    : t('panel.resumedNotice', { agent: agentName })
}

export function elapsedLabel(since: number, now: number): string {
  return t('panel.elapsedMinutes', { count: Math.max(0, Math.floor((now - since) / MINUTE_MS)) })
}

export function messageFieldLabel(name: string): string {
  return t('panel.messageFieldLabel', { name })
}

export const BADGE_BY_STATUS: Record<AgentStatus, 'trabalhando' | 'precisa de você' | 'livre' | 'backlog'> = {
  trabalhando: 'trabalhando',
  'precisa de você': 'precisa de você',
  pausado: 'backlog',
  livre: 'livre',
}
