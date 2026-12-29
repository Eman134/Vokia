import type { Ref } from 'vue'
import { t } from '../../i18n'
import type { Agent, VokiaRequestSettled } from './events'
import { removeQueuedRequest, requestTarget, sendRequest, type RequestOutcome } from './teamApi'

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
  userAuthored?: boolean
  // Worktree escolhido no composer; vazio é a pasta padrão, ausente mantém o da conversa.
  worktreePath?: string
  target?: Agent
  editing: boolean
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

export interface QuotedMessage {
  author: string
  text: string
  itemId?: string
}

const BUSY_RECHECK_MS = 3000

export function laneKey(projectId: number, to: Agent): string {
  return `${projectId}:${to}`
}

interface RunnerDeps {
  queue: Ref<QueuedRequest[]>
  isLoaded: () => boolean
  isPausesLoaded: () => boolean
  isPaused: (agent: Agent, projectId: number) => boolean
  pushError: (message: string) => void
}

export function createRequestQueueRunner(deps: RunnerDeps) {
  const drainingLanes = new Set<string>()
  const inFlightByLane = new Map<string, QueuedRequest>()
  const inFlightIds = new Set<number>()
  const recheckTimers = new Map<string, ReturnType<typeof setTimeout>>()
  const waiting = new Map<number, (result: RunResult) => void>()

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
    return !request.editing && !deps.isPaused(request.to, request.projectId)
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
      const target = await requestTarget(request.projectId, request.to, request.itemId)
      request.target = target.agent
      return target.busy
    } catch (error) {
      deps.pushError(String(error))
      return false
    }
  }

  function laneHead(lane: string): QueuedRequest | undefined {
    return deps.queue.value.find(
      (request) => laneKey(request.projectId, request.to) === lane && isDispatchable(request) && !inFlightIds.has(request.id),
    )
  }

  function removeDispatched(id: number): void {
    const index = deps.queue.value.findIndex((request) => request.id === id)
    if (index !== -1) deps.queue.value.splice(index, 1)
    void removeQueuedRequest(id).catch((error) => {
      deps.pushError(t('team.requests.removeError', { error: String(error) }))
    })
  }

  async function drainLane(lane: string): Promise<void> {
    if (drainingLanes.has(lane) || !deps.isPausesLoaded() || !deps.isLoaded()) {
      return
    }
    drainingLanes.add(lane)
    try {
      for (;;) {
        const candidate = laneHead(lane)
        if (candidate === undefined) break
        if (await targetIsBusy(candidate)) {
          scheduleRecheck(lane)
          break
        }
        const head = laneHead(lane)
        if (head !== candidate) continue
        removeDispatched(head.id)
        inFlightIds.add(head.id)
        inFlightByLane.set(lane, head)
        try {
          await dispatch(head)
        } finally {
          inFlightIds.delete(head.id)
          inFlightByLane.delete(lane)
        }
      }
    } finally {
      drainingLanes.delete(lane)
    }
  }

  function drain(): void {
    if (!deps.isPausesLoaded() || !deps.isLoaded()) return
    const lanes = new Set<string>()
    for (const request of deps.queue.value) {
      if (isDispatchable(request)) lanes.add(laneKey(request.projectId, request.to))
    }
    for (const lane of lanes) {
      if (!drainingLanes.has(lane)) void drainLane(lane)
    }
  }

  function sendNow(id: number): void {
    if (inFlightIds.has(id)) return
    const request = deps.queue.value.find((entry) => entry.id === id)
    if (request === undefined) return
    const lane = laneKey(request.projectId, request.to)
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

  function hasRunningLane(projectId: number, to: Agent): boolean {
    return inFlightByLane.has(laneKey(projectId, to))
  }

  function waitingCountBefore(projectId: number, to: Agent): number {
    return deps.queue.value.filter(
      (request) =>
        request.projectId === projectId &&
        request.to === to &&
        isDispatchable(request) &&
        !inFlightIds.has(request.id),
    ).length
  }

  return {
    applySettled,
    runCallback,
    dispatch,
    drain,
    sendNow,
    isInFlight,
    hasRunningLane,
    waitingCountBefore,
  }
}
