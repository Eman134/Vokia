import { GENERAL_CHANNEL_ID } from '../channels/channelRouting'
import type { Agent, VokiaDecision } from '../team/events'
import type { ResolvedEntry } from './useDecisions'

// Espera curta após o fim do turno para o evento de decisão pendente chegar antes de drenar a fila.
export const QUEUE_DISPATCH_DELAY_MS = 350

export interface DecisionScope {
  projectId: number
  to: Agent
  target?: Agent
  itemId?: string
  channelId?: number
}

interface DecisionTargetFields {
  projectId: number | null
  agent: Agent
  itemId?: string | null
  channelId?: number | null
  roomId?: string | null
}

function decisionMatchesRequest(
  decision: DecisionTargetFields,
  request: DecisionScope,
): boolean {
  if (decision.roomId) return false
  if (decision.projectId !== null && decision.projectId !== request.projectId) return false
  if (request.itemId !== undefined) {
    return decision.itemId === request.itemId
  }
  if (decision.itemId) return false
  // Sem card, decisão do mesmo agente em qualquer canal também pode ser fechada por resolve_from_user_reply.
  if (decision.agent === request.to || (request.target !== undefined && decision.agent === request.target)) {
    return true
  }
  return (decision.channelId ?? GENERAL_CHANNEL_ID) === (request.channelId ?? GENERAL_CHANNEL_ID)
}

export function openDecisionIdsForRequest(
  pending: readonly VokiaDecision[],
  resolved: readonly ResolvedEntry[],
  request: DecisionScope,
): number[] {
  const ids = new Set<number>()
  for (const decision of pending) {
    if (decisionMatchesRequest(decision, request)) ids.add(decision.id)
  }
  for (const entry of resolved) {
    if (!entry.sent && entry.decisionId !== null && entry.card && decisionMatchesRequest(entry.card, request)) {
      ids.add(entry.decisionId)
    }
  }
  return [...ids]
}

export function hasBlockingDecisionForRequest(
  pending: readonly VokiaDecision[],
  resolved: readonly ResolvedEntry[],
  request: DecisionScope,
  acknowledgedDecisionIds?: readonly number[],
): boolean {
  const ack = acknowledgedDecisionIds?.length ? new Set(acknowledgedDecisionIds) : null
  for (const id of openDecisionIdsForRequest(pending, resolved, request)) {
    if (!ack?.has(id)) return true
  }
  return false
}

export function openDecisionIdsForRoom(
  pending: readonly VokiaDecision[],
  resolved: readonly ResolvedEntry[],
  roomId: string,
): number[] {
  const ids = new Set<number>()
  for (const decision of pending) {
    if (decision.roomId === roomId) ids.add(decision.id)
  }
  for (const entry of resolved) {
    if (!entry.sent && entry.decisionId !== null && entry.card?.roomId === roomId) {
      ids.add(entry.decisionId)
    }
  }
  return [...ids]
}

export function hasBlockingDecisionForRoom(
  pending: readonly VokiaDecision[],
  resolved: readonly ResolvedEntry[],
  roomId: string,
  acknowledgedDecisionIds?: readonly number[],
): boolean {
  const ack = acknowledgedDecisionIds?.length ? new Set(acknowledgedDecisionIds) : null
  for (const id of openDecisionIdsForRoom(pending, resolved, roomId)) {
    if (!ack?.has(id)) return true
  }
  return false
}
