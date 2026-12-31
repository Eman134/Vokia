import type { Ref } from 'vue'
import { t } from '../../i18n'
import type { Attachment } from '../attachments/attachmentsApi'
import { GENERAL_CHANNEL_ID } from '../channels/channelRouting'
import { QUEUE_DISPATCH_DELAY_MS } from '../decisions/queueDecisionGuard'
import { DEFAULT_RECIPIENT } from './agents'
import type { Agent, VokiaRequestSettled } from './events'
import { removeQueuedRequest } from './queueApi'
import { requestTarget, sendRequest, type RequestOutcome } from './teamApi'

// 'started', 'queued' e 'steered' não são desfechos finais: o pedido segue em paralelo/turno ou aguarda request-settled.
export type RunResult = Exclude<RequestOutcome, 'started' | 'queued' | 'steered'> | 'cancelled'

export interface QueuedRequest {
  id: number
  text: string
  to: Agent
  projectId: number
  channelId?: number
  itemId?: string
  attachments: string[]
  attachmentItems?: Attachment[]
  userAuthored?: boolean
  // Worktree escolhido no composer; vazio é a pasta padrão, ausente mantém o da conversa.
  worktreePath?: string
  target?: Agent
  editing: boolean
  // Pedido enviado com agente livre e sem fila na frente sai sem delay; ao esperar na fila, vira false.
  immediate?: boolean
  // Decisões já abertas quando o usuário enviou este pedido (resposta digitada não fica presa por elas).
  acknowledgedDecisionIds?: number[]
  onQueued?: (id: number) => void
  onRejected?: () => void
  onSettled?: (result: RunResult) => void
}

export interface SentRequestInfo {
  id: number
  to: Agent
  projectId: number
  channelId?: number
  itemId?: string
  ahead: number | null
  dispatched: boolean
}

export type QueueMove = 'up' | 'down'
export type QueueMoveScope = 'project' | 'conversation'

export interface QuotedMessage {
  author: string
  text: string
  itemId?: string
}

const BUSY_RECHECK_MS = 3000

// Ember roda em paralelo entre conversas; na mesma conversa (card ou canal) mantém fila sequencial.
export function laneKey(projectId: number, to: Agent, itemId?: string, channelId?: number): string {
  if (to === DEFAULT_RECIPIENT) {
    const scope = itemId !== undefined ? `item:${itemId}` : `ch:${channelId ?? GENERAL_CHANNEL_ID}`
    return `${projectId}:${to}:${scope}`
  }
  return `${projectId}:${to}`
}

function laneOf(request: Pick<QueuedRequest, 'projectId' | 'to' | 'itemId' | 'channelId'>): string {
  return laneKey(request.projectId, request.to, request.itemId, request.channelId)
}

interface RunnerDeps {
  queue: Ref<QueuedRequest[]>
  isLoaded: () => boolean
  isPausesLoaded: () => boolean
  isDecisionsRestored: () => boolean
  isPaused: (agent: Agent, projectId: number) => boolean
  isBlockedByDecision: (request: QueuedRequest) => boolean
  activityOf: (request: QueuedRequest) => string
  pushError: (message: string) => void
  dispatchDelayMs?: number
}

export function createRequestQueueRunner(deps: RunnerDeps) {
  const drainingLanes = new Set<string>()
  const inFlightByLane = new Map<string, QueuedRequest>()
  const inFlightIds = new Set<number>()
  const recheckTimers = new Map<string, ReturnType<typeof setTimeout>>()
  const delayTimers = new Map<string, { state: string; timer: ReturnType<typeof setTimeout> }>()
  const waiting = new Map<number, (result: RunResult) => void>()
  const dispatchDelayMs = deps.dispatchDelayMs ?? QUEUE_DISPATCH_DELAY_MS

  function runCallback(callback: () => void): void {
    try {
      callback()
    } catch (error) {
      deps.pushError(t('team.requests.updateError', { error: String(error) }))
    }
  }

  function applySettled(event: VokiaRequestSettled): void {
    const settle = waiting.get(event.runId)
    waiting.delete(event.runId)
    if (settle !== undefined) runCallback(() => settle(event.outcome))
  }

  async function dispatch(request: QueuedRequest, steer = false): Promise<void> {
    if (request.onSettled !== undefined) {
      waiting.set(request.id, request.onSettled)
    }
    let result: RunResult = 'failed'
    try {
      const outcome = await sendRequest(
        request.text,
        request.to,
        request.projectId,
        request.onSettled !== undefined ? request.id : undefined,
        request.itemId,
        request.channelId,
        request.attachments,
        steer,
        request.userAuthored,
        request.worktreePath,
      )
      if (outcome === 'queued' || outcome === 'started') {
        if (outcome === 'queued' && (request.onSettled === undefined || waiting.has(request.id))) {
          runCallback(() => request.onQueued?.(request.id))
        }
        return
      }
      if (outcome === 'steered') {
        waiting.delete(request.id)
        return
      }
      result = outcome
    } catch (error) {
      deps.pushError(String(error))
      runCallback(() => request.onRejected?.())
    }
    const settle = waiting.get(request.id)
    waiting.delete(request.id)
    if (settle !== undefined) runCallback(() => settle(result))
  }

  function isDispatchable(request: QueuedRequest): boolean {
    return !request.editing && !deps.isPaused(request.to, request.projectId) && !deps.isBlockedByDecision(request)
  }

  function clearDelayTimer(lane: string): void {
    const delay = delayTimers.get(lane)
    if (delay === undefined) return
    clearTimeout(delay.timer)
    delayTimers.delete(lane)
  }

  // A espera recomeça só quando muda o pedido da frente ou o estado do destinatário; se qualquer
  // drain a reiniciasse, a atividade de outros agentes adiaria o envio sem fim.
  function scheduleDelayedDrain(lane: string, head: QueuedRequest): void {
    const state = `${head.id}:${deps.activityOf(head)}`
    if (delayTimers.get(lane)?.state === state) return
    clearDelayTimer(lane)
    const timer = setTimeout(() => {
      delayTimers.delete(lane)
      void drainLane(lane, true)
    }, dispatchDelayMs)
    delayTimers.set(lane, { state, timer })
  }

  function clearRecheckTimer(lane: string): void {
    const timer = recheckTimers.get(lane)
    if (timer === undefined) return
    clearTimeout(timer)
    recheckTimers.delete(lane)
  }

  function scheduleRecheck(lane: string): void {
    if (recheckTimers.has(lane)) return
    recheckTimers.set(
      lane,
      setTimeout(() => {
        recheckTimers.delete(lane)
        void drainLane(lane)
      }, BUSY_RECHECK_MS),
    )
  }

  async function targetIsBusy(request: QueuedRequest): Promise<boolean> {
    try {
      const target = await requestTarget(request.projectId, request.to, request.itemId, request.channelId)
      request.target = target.agent
      return target.busy
    } catch (error) {
      deps.pushError(String(error))
      return false
    }
  }

  function isLaneHeldByEdit(lane: string): boolean {
    return deps.queue.value.some((request) => laneOf(request) === lane && request.editing)
  }

  function laneHead(lane: string): QueuedRequest | undefined {
    if (isLaneHeldByEdit(lane)) return undefined
    return deps.queue.value.find(
      (request) => laneOf(request) === lane && isDispatchable(request) && !inFlightIds.has(request.id),
    )
  }

  function removeDispatched(id: number): void {
    const index = deps.queue.value.findIndex((request) => request.id === id)
    if (index !== -1) deps.queue.value.splice(index, 1)
    void removeQueuedRequest(id).catch((error) => {
      deps.pushError(t('team.requests.removeError', { error: String(error) }))
    })
  }

  async function drainLane(lane: string, afterDelay = false): Promise<void> {
    if (drainingLanes.has(lane) || !deps.isPausesLoaded() || !deps.isLoaded() || !deps.isDecisionsRestored()) {
      clearDelayTimer(lane)
      return
    }
    const initial = laneHead(lane)
    if (initial === undefined) {
      clearDelayTimer(lane)
      return
    }
    if (!afterDelay && !initial.immediate) {
      scheduleDelayedDrain(lane, initial)
      return
    }
    clearDelayTimer(lane)
    clearRecheckTimer(lane)
    drainingLanes.add(lane)
    try {
      const candidate = laneHead(lane)
      if (candidate === undefined) return
      if (await targetIsBusy(candidate)) {
        candidate.immediate = false
        scheduleRecheck(lane)
        return
      }
      const head = laneHead(lane)
      if (head !== candidate) return
      removeDispatched(head.id)
      inFlightIds.add(head.id)
      inFlightByLane.set(lane, head)
      try {
        await dispatch(head)
      } finally {
        inFlightIds.delete(head.id)
        inFlightByLane.delete(lane)
      }
    } finally {
      drainingLanes.delete(lane)
    }
    const next = laneHead(lane)
    if (next !== undefined) {
      scheduleDelayedDrain(lane, next)
    }
  }

  function drain(): void {
    if (!deps.isPausesLoaded() || !deps.isLoaded() || !deps.isDecisionsRestored()) return
    const lanes = new Set<string>()
    for (const request of deps.queue.value) {
      if (isDispatchable(request)) lanes.add(laneOf(request))
    }
    for (const lane of lanes) {
      if (!drainingLanes.has(lane)) void drainLane(lane)
    }
  }

  function dispatchDirect(request: QueuedRequest, steer = false): void {
    const lane = laneOf(request)
    clearDelayTimer(lane)
    clearRecheckTimer(lane)
    const ownsLane = !steer && !drainingLanes.has(lane)
    if (ownsLane) drainingLanes.add(lane)
    inFlightIds.add(request.id)
    if (!steer) inFlightByLane.set(lane, request)
    void dispatch(request, steer).finally(() => {
      if (ownsLane) drainingLanes.delete(lane)
      inFlightIds.delete(request.id)
      if (!steer && inFlightByLane.get(lane)?.id === request.id) {
        inFlightByLane.delete(lane)
      }
      void drain()
    })
  }

  function sendNow(id: number): void {
    if (inFlightIds.has(id)) return
    const request = deps.queue.value.find((entry) => entry.id === id)
    if (request === undefined) return
    const lane = laneOf(request)
    clearDelayTimer(lane)
    clearRecheckTimer(lane)
    const sending = { ...request, editing: false }
    inFlightIds.add(id)
    inFlightByLane.set(lane, sending)
    removeDispatched(id)
    void dispatch(sending, true).finally(() => {
      inFlightIds.delete(id)
      if (inFlightByLane.get(lane)?.id === sending.id) {
        inFlightByLane.delete(lane)
      }
      void drain()
    })
  }

  function isInFlight(id: number): boolean {
    return inFlightIds.has(id)
  }

  function hasRunningLane(projectId: number, to: Agent, itemId?: string, channelId?: number): boolean {
    return inFlightByLane.has(laneKey(projectId, to, itemId, channelId))
  }

  function waitingCountBefore(projectId: number, to: Agent, itemId?: string, channelId?: number): number {
    const lane = laneKey(projectId, to, itemId, channelId)
    return deps.queue.value.filter(
      (request) => laneOf(request) === lane && isDispatchable(request) && !inFlightIds.has(request.id),
    ).length
  }

  return {
    applySettled,
    runCallback,
    dispatch,
    dispatchDirect,
    drain,
    sendNow,
    isInFlight,
    hasRunningLane,
    waitingCountBefore,
  }
}
