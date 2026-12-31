import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import { agentName } from '../team/agents'
import { onEvent } from '../team/eventRegistry'
import { useFeed } from '../team/useFeed'
import { useQueueCard } from '../team/useQueueCard'
import { useRequests, type SentRequestInfo } from '../team/useRequests'
import type { BalloonItem } from './balloonTypes'
import { afterAgentState, afterMessage, instanceFor, settleOnIdle, type TrackedRequest } from './requestProgress'
import { useBalloons } from './useBalloons'

const SENT_MEMORY_LIMIT = 20

// O backend pode ainda enfileirar um pedido já despachado; aí o balão é corrigido.
interface SentInfo extends SentRequestInfo {
  externalBusy: boolean
  progress: TrackedRequest
}

const sentBalloonId = (id: number) => `request:sent:${id}`

export const useRequestNotices = defineStore('requestNotices', () => {
  const balloons = useBalloons()
  const feed = useFeed()
  const requests = useRequests()
  const navigation = useNavigation()
  const queueCard = useQueueCard()
  const sent = new Map<number, SentInfo>()

  function sentText(info: SentInfo): string {
    if (info.progress.phase === 'working') return t('balloon.request.working', { agent: agentName(info.to) })
    if (info.progress.phase === 'answered' || info.progress.phase === 'failed') return info.progress.reply ?? ''
    if (info.dispatched && !info.externalBusy) return t('balloon.request.sending')
    if (info.dispatched) return t('balloon.request.backendQueued', { agent: agentName(info.to), position: (info.ahead ?? 0) + 1 })
    if (info.ahead === null) return t('balloon.request.paused', { agent: agentName(info.to) })
    return t('balloon.request.queued', { position: info.ahead + 1 })
  }

  function titleOf(info: SentInfo): string {
    const key = { sending: 'sentTitle', working: 'sentTitle', answered: 'answeredTitle', failed: 'failedTitle' }[info.progress.phase]
    const title = t(`balloon.request.${key}`, { agent: agentName(info.progress.instance ?? info.to) })
    const card = queueCard.cardOf(info.itemId)
    return card ? `${title} · ${card.label}` : title
  }

  function buildSentBalloon(info: SentInfo, text: string): BalloonItem {
    const finished = info.progress.phase === 'answered' || info.progress.phase === 'failed'
    const view = { id: 'view', label: t('balloon.request.viewConversation'), primary: true, run: () => navigation.openConversation() }
    return {
      id: sentBalloonId(info.id),
      kind: 'request',
      source: 'conversa',
      title: titleOf(info),
      text,
      sticky: true,
      actions: finished
        ? [view, { id: 'dismiss', label: t('balloon.dismiss') }]
        : [
            view,
            {
              id: 'undo',
              label: t('decisions.undo'),
              disabled: info.dispatched,
              run: () => {
                if (!requests.queue.some((request) => request.id === info.id)) return t('balloon.request.alreadyStarted')
                requests.removeQueued(info.id)
                return t('balloon.request.undone')
              },
            },
          ],
    }
  }

  function refresh(info: SentInfo): void {
    remember(info)
    balloons.replace(sentBalloonId(info.id), buildSentBalloon(info, sentText(info)))
  }

  function remember(info: SentInfo): void {
    sent.set(info.id, info)
    if (sent.size <= SENT_MEMORY_LIMIT) return
    const oldest = sent.keys().next().value
    if (oldest !== undefined) sent.delete(oldest)
  }

  function announceSent(notice: SentRequestInfo): void {
    // Conversas mostra o feed de todos os agentes: o pedido já aparece ali, o balão seria redundante.
    if (navigation.conversationOpen) return
    const progress: TrackedRequest = {
      id: notice.id,
      to: notice.to,
      projectId: notice.projectId,
      channelId: notice.channelId,
      itemId: notice.itemId,
      phase: 'sending',
    }
    const info: SentInfo = { ...notice, externalBusy: false, progress }
    remember(info)
    balloons.enqueue(buildSentBalloon(info, sentText(info)))
  }

  // Cada pedido anunciado acompanha o agente até a resposta: o balão muda de Enviando para Trabalhando e vira o resumo.
  function trackedWhere(update: (info: SentInfo) => SentInfo | null): void {
    for (const info of [...sent.values()]) {
      const next = update(info)
      if (next !== null) refresh(next)
    }
  }

  onEvent('agent-state', (event) =>
    trackedWhere((info) => {
      const settled = settleOnIdle(info.progress, event)
      if (settled !== null) return { ...info, progress: settled }
      const phase = afterAgentState(info.progress, event)
      const instance = instanceFor(info.progress, event)
      if (phase === info.progress.phase && instance === info.progress.instance) return null
      return { ...info, progress: { ...info.progress, phase, instance } }
    }),
  )
  onEvent('message', (message) => {
    const state = feed.stateOf(message.from)
    const agentStillWorking = state === 'thinking' || state === 'sending'
    trackedWhere((info) => {
      const progress = afterMessage(info.progress, message, { agentStillWorking })
      return progress === null ? null : { ...info, progress }
    })
  })

  function markBackendQueued(id: number): void {
    const info = sent.get(id)
    if (info === undefined || !info.dispatched || info.externalBusy) return
    refresh({ ...info, externalBusy: true })
  }

  return { announceSent, markBackendQueued }
})
