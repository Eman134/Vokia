import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import type { Agent } from '../team/events'
import { agentName } from '../team/agents'
import { useRequests } from '../team/useRequests'
import type { BalloonItem } from './balloonTypes'
import { useBalloons } from './useBalloons'

const SENT_MEMORY_LIMIT = 20

interface SentNotice {
  id: number
  to: Agent
  ahead: number | null
  dispatched: boolean
}

// O backend pode ainda enfileirar um pedido já despachado; aí o balão é corrigido.
interface SentInfo extends SentNotice {
  externalBusy: boolean
}

const sentBalloonId = (id: number) => `request:sent:${id}`

export const useRequestNotices = defineStore('requestNotices', () => {
  const balloons = useBalloons()
  const requests = useRequests()
  const navigation = useNavigation()
  const sent = new Map<number, SentInfo>()

  function sentText(info: SentInfo): string {
    if (info.dispatched && !info.externalBusy) return t('balloon.request.started')
    if (info.dispatched) return t('balloon.request.backendQueued', { agent: agentName(info.to), position: (info.ahead ?? 0) + 1 })
    if (info.ahead === null) return t('balloon.request.paused', { agent: agentName(info.to) })
    return t('balloon.request.queued', { position: info.ahead + 1 })
  }

  function buildSentBalloon(info: SentInfo, text: string): BalloonItem {
    return {
      id: sentBalloonId(info.id),
      kind: 'request',
      source: 'conversa',
      title: t('balloon.request.sentTitle', { agent: agentName(info.to) }),
      text,
      actions: [
        { id: 'view', label: t('balloon.request.viewConversation'), primary: true, run: () => navigation.goTo('conversas') },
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

  function remember(info: SentInfo): void {
    sent.set(info.id, info)
    if (sent.size <= SENT_MEMORY_LIMIT) return
    const oldest = sent.keys().next().value
    if (oldest !== undefined) sent.delete(oldest)
  }

  function announceSent(notice: SentNotice): void {
    // Conversas mostra o feed de todos os agentes: o pedido já aparece ali, o balão seria redundante.
    if (navigation.page === 'conversas') return
    const info: SentInfo = { ...notice, externalBusy: false }
    remember(info)
    balloons.enqueue(buildSentBalloon(info, sentText(info)))
  }

  function markBackendQueued(id: number): void {
    const info = sent.get(id)
    if (info === undefined || !info.dispatched || info.externalBusy) return
    const corrected: SentInfo = { ...info, externalBusy: true }
    remember(corrected)
    const text = t('balloon.request.backendQueued', { agent: agentName(info.to), position: (info.ahead ?? 0) + 2 })
    balloons.replace(sentBalloonId(id), buildSentBalloon(corrected, text))
  }

  return { announceSent, markBackendQueued }
})
