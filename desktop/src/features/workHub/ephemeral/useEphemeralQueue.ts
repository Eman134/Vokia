import { ref, watch, type Ref } from 'vue'
import type { Attachment } from '../../attachments/attachmentsApi'
import {
  hasBlockingDecisionForRoom,
  openDecisionIdsForRoom,
  QUEUE_DISPATCH_DELAY_MS,
} from '../../decisions/queueDecisionGuard'
import { useDecisions } from '../../decisions/useDecisions'
import type { QueueMove } from '../../team/requestQueueRunner'
import { useRoster } from '../../team/useRoster'
import {
  steerEphemeralTurn,
  type EphemeralMessage,
  type EphemeralRoom,
  type EphemeralTurnOptions,
  type EphemeralTurnResult,
} from './ephemeralApi'
import type { EphemeralQueueGuard } from './ephemeralQueueGuard'
import {
  createQueuedMessage,
  mergeEphemeralMessages,
  type PendingTurnTarget,
  type QueuedEphemeralMessage,
} from './ephemeralTurnState'
import { roomTurnTarget } from './roomTurnTarget'

interface EphemeralQueueDeps {
  rooms: Ref<EphemeralRoom[]>
  messagesByRoom: Ref<Record<string, EphemeralMessage[]>>
  queueGuard: EphemeralQueueGuard
  isSending: (roomId: string) => boolean
  fallbackTargetFor: (roomId: string) => PendingTurnTarget
  sendTurn: (
    roomId: string,
    text: string,
    options?: EphemeralTurnOptions,
    target?: PendingTurnTarget,
  ) => Promise<EphemeralTurnResult>
}

export function useEphemeralQueue(deps: EphemeralQueueDeps) {
  const queuedByRoom = ref<Record<string, QueuedEphemeralMessage[]>>({})
  const decisions = useDecisions()
  const drainTimers = new Map<string, ReturnType<typeof setTimeout>>()

  function queuedOf(roomId: string): QueuedEphemeralMessage[] {
    return queuedByRoom.value[roomId] ?? []
  }

  function clearDrainTimer(roomId: string): void {
    const timer = drainTimers.get(roomId)
    if (timer === undefined) return
    clearTimeout(timer)
    drainTimers.delete(roomId)
  }

  function isBlockedByDecision(roomId: string, item: QueuedEphemeralMessage): boolean {
    return hasBlockingDecisionForRoom(
      decisions.pending,
      decisions.resolved,
      roomId,
      item.acknowledgedDecisionIds,
    )
  }

  function dropQueuedMessage(roomId: string, id: number): boolean {
    const list = queuedByRoom.value[roomId]
    if (!list) return false
    const nextList = list.filter((item) => item.id !== id)
    if (nextList.length === list.length) return false
    if (nextList.length === 0) {
      const next = { ...queuedByRoom.value }
      delete next[roomId]
      queuedByRoom.value = next
    } else {
      queuedByRoom.value = { ...queuedByRoom.value, [roomId]: nextList }
    }
    return true
  }

  function flushDrain(roomId: string): void {
    if (!decisions.restored) return
    const next = deps.queueGuard.dequeueIfIdle(
      roomId,
      deps.isSending(roomId),
      queuedByRoom.value,
      (item) => isBlockedByDecision(roomId, item),
    )
    if (!next) return
    queuedByRoom.value = next.nextQueue
    // sendTurn chama startPendingTurn de forma síncrona antes do primeiro await: sem hiato entre fila e pending.
    void deps.sendTurn(roomId, next.item.text, next.item.options, next.item.target).catch(() => {})
  }

  function drainQueue(roomId: string): void {
    if (deps.isSending(roomId) || !decisions.restored) {
      clearDrainTimer(roomId)
      return
    }
    const list = queuedByRoom.value[roomId]
    if (!list || list.length === 0 || list.some((entry) => entry.editing)) {
      clearDrainTimer(roomId)
      return
    }
    const head = list.find((entry) => !deps.queueGuard.isSteering(entry.id) && !isBlockedByDecision(roomId, entry))
    if (!head) {
      clearDrainTimer(roomId)
      return
    }
    clearDrainTimer(roomId)
    drainTimers.set(
      roomId,
      setTimeout(() => {
        drainTimers.delete(roomId)
        flushDrain(roomId)
      }, QUEUE_DISPATCH_DELAY_MS),
    )
  }

  watch(
    [() => decisions.restored, () => decisions.pending, () => decisions.resolved],
    () => {
      for (const roomId of Object.keys(queuedByRoom.value)) {
        drainQueue(roomId)
      }
    },
    { deep: true },
  )

  function enqueueMessage(
    roomId: string,
    text: string,
    target: PendingTurnTarget,
    options?: EphemeralTurnOptions,
    attachments?: Attachment[],
  ): void {
    const acknowledgedDecisionIds = openDecisionIdsForRoom(decisions.pending, decisions.resolved, roomId)
    const item = createQueuedMessage(text, target, options, Date.now(), {
      attachments: attachments?.length ? [...attachments] : undefined,
      acknowledgedDecisionIds,
    })
    queuedByRoom.value = {
      ...queuedByRoom.value,
      [roomId]: [...(queuedByRoom.value[roomId] ?? []), item],
    }
  }

  function startEditQueuedMessage(roomId: string, id: number): boolean {
    if (deps.queueGuard.isSteering(id)) return false
    const list = queuedByRoom.value[roomId]
    if (!list?.some((item) => item.id === id)) return false
    clearDrainTimer(roomId)
    queuedByRoom.value = {
      ...queuedByRoom.value,
      [roomId]: list.map((item) => ({ ...item, editing: item.id === id })),
    }
    return true
  }

  function cancelEditQueuedMessage(roomId: string, id: number): void {
    const list = queuedByRoom.value[roomId]
    if (!list) return
    let changed = false
    const nextList = list.map((item) => {
      if (item.id !== id || !item.editing) return item
      changed = true
      return { ...item, editing: false }
    })
    if (changed) {
      queuedByRoom.value = { ...queuedByRoom.value, [roomId]: nextList }
    }
    drainQueue(roomId)
  }

  function resolveEditedTarget(
    roomId: string,
    text: string,
    fallback: PendingTurnTarget,
    explicitTarget?: PendingTurnTarget,
  ): PendingTurnTarget {
    if (explicitTarget) return explicitTarget
    const room = deps.rooms.value.find((r) => r.id === roomId)
    if (!room) return fallback
    return roomTurnTarget(text, room, useRoster())
  }

  function editQueuedMessage(
    roomId: string,
    id: number,
    text: string,
    target?: PendingTurnTarget,
    attachments?: Attachment[],
  ): boolean {
    if (deps.queueGuard.isSteering(id) || text.trim() === '') return false
    const list = queuedByRoom.value[roomId]
    if (!list) return false
    let updated = false
    const nextList = list.map((item) => {
      if (item.id !== id) return item
      updated = true
      return {
        ...item,
        text,
        target: resolveEditedTarget(roomId, text, item.target, target),
        ...(attachments !== undefined ? { attachments: [...attachments] } : {}),
        editing: false,
      }
    })
    if (!updated) return false
    queuedByRoom.value = { ...queuedByRoom.value, [roomId]: nextList }
    drainQueue(roomId)
    return true
  }

  function moveQueuedMessage(roomId: string, id: number, direction: QueueMove): boolean {
    if (deps.queueGuard.isSteering(id)) return false
    const list = queuedByRoom.value[roomId]
    if (!list || list.length < 2) return false
    const index = list.findIndex((item) => item.id === id)
    const neighbor = direction === 'up' ? index - 1 : index + 1
    if (index === -1 || neighbor < 0 || neighbor >= list.length) return false
    if (deps.queueGuard.isSteering(list[neighbor]!.id)) return false
    const nextList = [...list]
    const moved = nextList[index]!
    nextList[index] = nextList[neighbor]!
    nextList[neighbor] = moved
    queuedByRoom.value = { ...queuedByRoom.value, [roomId]: nextList }
    return true
  }

  function removeQueuedMessage(roomId: string, id: number): void {
    if (dropQueuedMessage(roomId, id)) {
      drainQueue(roomId)
    }
  }

  function transferQueued(fromRoomId: string, toRoomId: string): void {
    if (fromRoomId === toRoomId) return
    clearDrainTimer(fromRoomId)
    const queued = queuedByRoom.value[fromRoomId]
    if (!queued || queued.length === 0) return
    const nextQueued = {
      ...queuedByRoom.value,
      [toRoomId]: [...(queuedByRoom.value[toRoomId] ?? []), ...queued],
    }
    delete nextQueued[fromRoomId]
    queuedByRoom.value = nextQueued
  }

  function clearQueued(roomId: string): void {
    clearDrainTimer(roomId)
    if (!(roomId in queuedByRoom.value)) return
    const nextQueued = { ...queuedByRoom.value }
    delete nextQueued[roomId]
    queuedByRoom.value = nextQueued
  }

  async function sendDirectNow(
    roomId: string,
    text: string,
    target?: PendingTurnTarget,
  ): Promise<boolean> {
    const clean = text.trim()
    if (!clean) return false
    const resolvedTarget = target ?? deps.fallbackTargetFor(roomId)
    if (!deps.isSending(roomId)) {
      void deps.sendTurn(roomId, clean, undefined, resolvedTarget)
      return true
    }
    try {
      const result = await steerEphemeralTurn(roomId, clean)
      if (result.delivered) {
        if (result.userMessage) {
          deps.messagesByRoom.value = {
            ...deps.messagesByRoom.value,
            [roomId]: mergeEphemeralMessages(deps.messagesByRoom.value[roomId] ?? [], [result.userMessage]),
          }
        }
        return true
      }
    } catch {
      // Se o steering falhar, entra como próximo pedido na fila sem perder a pergunta.
    }
    if (!deps.isSending(roomId)) {
      void deps.sendTurn(roomId, clean, undefined, resolvedTarget)
      return true
    }
    const item = createQueuedMessage(clean, resolvedTarget)
    queuedByRoom.value = {
      ...queuedByRoom.value,
      [roomId]: [item, ...(queuedByRoom.value[roomId] ?? [])],
    }
    return false
  }

  async function sendQueuedNow(roomId: string, id: number): Promise<boolean> {
    const list = queuedByRoom.value[roomId]
    const item = list?.find((entry) => entry.id === id)
    if (!item || !deps.queueGuard.beginSteering(id)) return false
    clearDrainTimer(roomId)
    if (!deps.isSending(roomId)) {
      deps.queueGuard.endSteering(id)
      dropQueuedMessage(roomId, id)
      void deps.sendTurn(roomId, item.text, item.options, item.target)
      return true
    }
    try {
      const result = await steerEphemeralTurn(roomId, item.text)
      if (result.delivered) {
        dropQueuedMessage(roomId, id)
        if (result.userMessage) {
          deps.messagesByRoom.value = {
            ...deps.messagesByRoom.value,
            [roomId]: mergeEphemeralMessages(deps.messagesByRoom.value[roomId] ?? [], [result.userMessage]),
          }
        }
        return true
      }
    } catch {
      // Se o steering não estiver disponível ou falhar, prioriza o item na fila sem perder a mensagem.
    } finally {
      deps.queueGuard.endSteering(id)
    }
    // O turno pode ter terminado e drenado este item durante o await de steering.
    const stillQueued = queuedByRoom.value[roomId]?.find((entry) => entry.id === id)
    if (!stillQueued) return false
    if (!deps.isSending(roomId)) {
      dropQueuedMessage(roomId, id)
      void deps.sendTurn(roomId, stillQueued.text, stillQueued.options, stillQueued.target)
      return true
    }
    const current = queuedByRoom.value[roomId]
    if (current && current.length > 1 && current[0]?.id !== id) {
      queuedByRoom.value = {
        ...queuedByRoom.value,
        [roomId]: [stillQueued, ...current.filter((entry) => entry.id !== id)],
      }
    }
    return false
  }

  return {
    queuedByRoom,
    queuedOf,
    enqueueMessage,
    startEditQueuedMessage,
    cancelEditQueuedMessage,
    editQueuedMessage,
    moveQueuedMessage,
    removeQueuedMessage,
    sendDirectNow,
    sendQueuedNow,
    drainQueue,
    transferQueued,
    clearQueued,
  }
}
