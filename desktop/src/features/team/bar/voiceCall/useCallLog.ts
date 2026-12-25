import { invoke } from '@tauri-apps/api/core'
import { useErrorBalloon } from '../../../balloon/useErrorBalloon'
import type { CallRecap, CallRecapRequest } from '../../message/callRecapBlock'
import type { RunResult } from '../../useRequests'
import { outcomeOf } from './callOutcome'
import { useCallReplies, type ReplyScope } from './callReplies'
import type { VoiceCallTarget } from './voiceCallTarget'

const POST_CALL_RECAP_COMMAND = 'post_call_recap'

export interface LoggedRequest {
  text: string
  sentAt: number
  // null enquanto o agente ainda atende.
  result: RunResult | null
}

export function replyScopeOf(target: VoiceCallTarget): ReplyScope {
  return target.kind === 'room'
    ? { agent: target.agent, roomId: target.roomId }
    : { agent: target.agent, itemId: target.itemId, channelId: target.channelId }
}

// O que foi pedido nesta chamada e, ao desligar, o recap publicado pelo agente na mesma conversa.
export function useCallLog(target: VoiceCallTarget) {
  const { repliesBetween } = useCallReplies()
  const { reportError } = useErrorBalloon()
  const startedAt = Date.now()
  const requests: LoggedRequest[] = []

  function open(text: string): LoggedRequest {
    const request: LoggedRequest = { text, sentAt: Date.now(), result: null }
    requests.push(request)
    return request
  }

  function drop(request: LoggedRequest): void {
    const index = requests.indexOf(request)
    if (index !== -1) requests.splice(index, 1)
  }

  function recapOf(request: LoggedRequest, index: number): CallRecapRequest {
    const { text, sentAt, result } = request
    if (result === null) return { text, sentAt, status: 'running' }
    const answered = outcomeOf(repliesBetween(replyScopeOf(target), sentAt, requests[index + 1]?.sentAt))
    if (result !== 'finished') return { text, sentAt, status: 'failed', outcome: answered?.outcome }
    return { text, sentAt, status: 'done', ...answered }
  }

  async function postRecap(): Promise<void> {
    if (requests.length === 0) return
    const recap: CallRecap = { startedAt, endedAt: Date.now(), requests: requests.map(recapOf) }
    if (target.kind === 'prototype') {
      recap.documentId = target.documentId
      recap.documentTitle = target.title
    }
    const scope =
      target.kind === 'room'
        ? { roomId: target.roomId }
        : { projectId: target.projectId, itemId: target.itemId ?? null, channelId: target.itemId ? null : target.channelId }
    try {
      await invoke(POST_CALL_RECAP_COMMAND, { args: { agent: target.agent, ...scope, recap } })
    } catch (error) {
      reportError(error)
    }
  }

  return { startedAt, requests, open, drop, postRecap }
}
