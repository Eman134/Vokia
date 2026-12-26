import { onScopeDispose, ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import {
  clearEphemeralMessages,
  createEphemeralRoom,
  discardEphemeralInterruptedTurn,
  discardEphemeralRoom,
  EPHEMERAL_ACTIVITY_EVENT,
  EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
  EPHEMERAL_TURN_AGENT_EVENT,
  EPHEMERAL_TURN_FINISHED_EVENT,
  EPHEMERAL_USER_MESSAGE_EVENT,
  listActiveEphemeralTurns,
  listEphemeralMessages,
  listEphemeralRooms,
  listInterruptedEphemeralTurns,
  promoteEphemeralRoom,
  renameEphemeralRoom,
  resumeEphemeralTurn,
  saveEphemeralRoom,
  sendEphemeralTurn,
  setEphemeralRoomTemporary,
  stopEphemeralTurn,
  updateEphemeralRoomMembers,
  updateEphemeralRoomModel,
  updateEphemeralRoomProject,
  type EphemeralActivityEvent,
  type EphemeralAssistantMessageEvent,
  type EphemeralMessage,
  type EphemeralRoom,
  type EphemeralRuntimeTurn,
  type EphemeralTurnAgentEvent,
  type EphemeralTurnFinishedEvent,
  type EphemeralTurnOptions,
  type EphemeralTurnResult,
  type EphemeralUserMessageEvent,
  type NewEphemeralRoom,
  type PromoteEphemeralResult,
} from './ephemeralApi'
import {
  buildDisplayMessages,
  completeTurnMessages,
  confirmPendingUserMessage,
  createPendingTurn,
  createQueuedMessage,
  hydratePendingTurn,
  mergeEphemeralMessages,
  updatePendingActivity,
  updatePendingAgent,
  type DisplayEphemeralMessage,
  type PendingEphemeralTurn,
  type PendingTurnTarget,
  type QueuedEphemeralMessage,
} from './ephemeralTurnState'

// A tela inicial mostra uma conversa que só vai para o banco no primeiro envio.
export const DRAFT_ROOM_ID = 'draft'

const DEFAULT_PENDING_TARGET: PendingTurnTarget = {
  targetAgentId: 'ember',
  targetAgentName: 'Ember',
  providerId: 'claude',
  model: null,
}

export const useEphemeral = defineStore('ephemeral', () => {
  const rooms = ref<EphemeralRoom[]>([])
  const messagesByRoom = ref<Record<string, EphemeralMessage[]>>({})
  const pendingByRoom = ref<Record<string, PendingEphemeralTurn>>({})
  const interruptedByRoom = ref<Record<string, EphemeralRuntimeTurn>>({})
  const queuedByRoom = ref<Record<string, QueuedEphemeralMessage[]>>({})
  const errorByRoom = ref<Record<string, string | null>>({})
  const loading = ref(false)
  const draftChanges = ref<Partial<EphemeralRoom>>({})

  function fallbackTargetFor(roomId: string): PendingTurnTarget {
    const room = rooms.value.find((r) => r.id === roomId)
    if (!room) return DEFAULT_PENDING_TARGET
    const member = room.members[0]
    if (member) {
      return {
        targetAgentId: member.agentId,
        targetAgentName: member.agentName || member.agentId,
        providerId: room.providerId,
        model: room.model,
      }
    }
    const providerId = room.providerId ?? DEFAULT_PENDING_TARGET.providerId
    return {
      targetAgentId: providerId ?? DEFAULT_PENDING_TARGET.targetAgentId,
      targetAgentName: providerId ?? DEFAULT_PENDING_TARGET.targetAgentName,
      providerId,
      model: room.model,
    }
  }

  function clearInterruptedTurn(roomId: string): void {
    if (!(roomId in interruptedByRoom.value)) return
    const next = { ...interruptedByRoom.value }
    delete next[roomId]
    interruptedByRoom.value = next
  }

  const unlisteners: UnlistenFn[] = []
  let disposed = false

  function registerListener<T>(event: string, handler: (payload: T) => void): void {
    void listen<T>(event, (ev) => handler(ev.payload))
      .then((fn) => {
        if (disposed) fn()
        else unlisteners.push(fn)
      })
      .catch(() => {
        // Ambiente sem runtime Tauri (ex.: testes unitários).
      })
  }

  registerListener<EphemeralUserMessageEvent>(EPHEMERAL_USER_MESSAGE_EVENT, ({ roomId, userMessage }) => {
    const current = messagesByRoom.value[roomId] ?? []
    const updated = confirmPendingUserMessage(current, pendingByRoom.value[roomId], userMessage)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: updated.messages }
    if (updated.pending) {
      pendingByRoom.value = { ...pendingByRoom.value, [roomId]: updated.pending }
    }
    rooms.value = rooms.value.map((r) =>
      r.id === roomId ? { ...r, lastActivityAt: userMessage.createdAt } : r,
    )
  })

  registerListener<EphemeralAssistantMessageEvent>(
    EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
    ({ roomId, assistantMessage }) => {
      const current = messagesByRoom.value[roomId] ?? []
      messagesByRoom.value = {
        ...messagesByRoom.value,
        [roomId]: mergeEphemeralMessages(current, [assistantMessage]),
      }
      rooms.value = rooms.value.map((r) =>
        r.id === roomId ? { ...r, lastActivityAt: assistantMessage.createdAt } : r,
      )
    },
  )

  registerListener<EphemeralTurnAgentEvent>(EPHEMERAL_TURN_AGENT_EVENT, (payload) => {
    clearInterruptedTurn(payload.roomId)
    const nextPending = updatePendingAgent(pendingByRoom.value[payload.roomId], {
      targetAgentId: payload.agentId,
      targetAgentName: payload.agentName,
      providerId: payload.providerId,
      model: payload.model,
    })
    pendingByRoom.value = { ...pendingByRoom.value, [payload.roomId]: nextPending }
    if (payload.providerId || payload.model) {
      rooms.value = rooms.value.map((r) =>
        r.id === payload.roomId && r.members.length === 0
          ? { ...r, providerId: payload.providerId ?? r.providerId, model: payload.model ?? r.model }
          : r,
      )
    }
  })

  registerListener<EphemeralActivityEvent>(EPHEMERAL_ACTIVITY_EVENT, ({ roomId, activity }) => {
    clearInterruptedTurn(roomId)
    const nextPending = updatePendingActivity(
      pendingByRoom.value[roomId],
      activity,
      fallbackTargetFor(roomId),
    )
    if (nextPending) {
      pendingByRoom.value = { ...pendingByRoom.value, [roomId]: nextPending }
    }
  })

  registerListener<EphemeralTurnFinishedEvent>(EPHEMERAL_TURN_FINISHED_EVENT, ({ roomId, error, interrupted }) => {
    clearPendingTurn(roomId)
    if (interrupted) {
      interruptedByRoom.value = { ...interruptedByRoom.value, [roomId]: interrupted }
    }
    if (error) {
      errorByRoom.value = { ...errorByRoom.value, [roomId]: error }
    }
    drainQueue(roomId)
  })

  onScopeDispose(() => {
    disposed = true
    while (unlisteners.length > 0) unlisteners.pop()?.()
  })

  function changeDraft(changes: Partial<EphemeralRoom>): void {
    draftChanges.value = { ...draftChanges.value, ...changes }
  }

  function resetDraft(): void {
    draftChanges.value = {}
  }

  function pendingOf(roomId: string): PendingEphemeralTurn | undefined {
    return pendingByRoom.value[roomId]
  }

  function interruptedOf(roomId: string): EphemeralRuntimeTurn | undefined {
    return interruptedByRoom.value[roomId]
  }

  function queuedOf(roomId: string): QueuedEphemeralMessage[] {
    return queuedByRoom.value[roomId] ?? []
  }

  function isSending(roomId: string): boolean {
    return pendingByRoom.value[roomId] !== undefined
  }

  function errorOf(roomId: string): string | null {
    return errorByRoom.value[roomId] ?? null
  }

  function setError(roomId: string, error: string | null): void {
    errorByRoom.value = { ...errorByRoom.value, [roomId]: error }
  }

  function displayMessagesOf(roomId: string): DisplayEphemeralMessage[] {
    return buildDisplayMessages(roomId, messagesByRoom.value[roomId] ?? [], pendingByRoom.value[roomId])
  }

  function startPendingTurn(roomId: string, text: string, target: PendingTurnTarget): void {
    const turn = createPendingTurn(text, target)
    pendingByRoom.value = { ...pendingByRoom.value, [roomId]: turn }
    errorByRoom.value = { ...errorByRoom.value, [roomId]: null }
  }

  function transferPendingTurn(fromRoomId: string, toRoomId: string): void {
    if (fromRoomId === toRoomId) return
    const pending = pendingByRoom.value[fromRoomId]
    if (pending) {
      const nextPending = { ...pendingByRoom.value, [toRoomId]: pending }
      delete nextPending[fromRoomId]
      pendingByRoom.value = nextPending
    }
    const queued = queuedByRoom.value[fromRoomId]
    if (queued && queued.length > 0) {
      const nextQueued = { ...queuedByRoom.value, [toRoomId]: [...(queuedByRoom.value[toRoomId] ?? []), ...queued] }
      delete nextQueued[fromRoomId]
      queuedByRoom.value = nextQueued
    }
    if (fromRoomId in errorByRoom.value) {
      const nextErrors = { ...errorByRoom.value, [toRoomId]: errorByRoom.value[fromRoomId] }
      delete nextErrors[fromRoomId]
      errorByRoom.value = nextErrors
    }
  }

  function clearPendingTurn(roomId: string): void {
    if (!(roomId in pendingByRoom.value)) return
    const next = { ...pendingByRoom.value }
    delete next[roomId]
    pendingByRoom.value = next
  }

  function enqueueMessage(
    roomId: string,
    text: string,
    target: PendingTurnTarget,
    options?: EphemeralTurnOptions,
  ): void {
    const item = createQueuedMessage(text, target, options)
    queuedByRoom.value = {
      ...queuedByRoom.value,
      [roomId]: [...(queuedByRoom.value[roomId] ?? []), item],
    }
  }

  function removeQueuedMessage(roomId: string, id: number): void {
    const list = queuedByRoom.value[roomId]
    if (!list) return
    const nextList = list.filter((item) => item.id !== id)
    if (nextList.length === 0) {
      const next = { ...queuedByRoom.value }
      delete next[roomId]
      queuedByRoom.value = next
    } else {
      queuedByRoom.value = { ...queuedByRoom.value, [roomId]: nextList }
    }
  }

  async function stopTurn(roomId: string): Promise<boolean> {
    if (roomId === DRAFT_ROOM_ID) return false
    return stopEphemeralTurn(roomId)
  }

  async function syncRuntimeTurns(): Promise<void> {
    try {
      const [activeTurns, interruptedTurns] = await Promise.all([
        listActiveEphemeralTurns(),
        listInterruptedEphemeralTurns(),
      ])
      if (activeTurns.length > 0) {
        const nextPending = { ...pendingByRoom.value }
        for (const turn of activeTurns) {
          if (!nextPending[turn.roomId]) {
            nextPending[turn.roomId] = hydratePendingTurn(turn, fallbackTargetFor(turn.roomId))
          }
        }
        pendingByRoom.value = nextPending
      }
      const nextInterrupted: Record<string, EphemeralRuntimeTurn> = {}
      for (const turn of interruptedTurns) {
        if (!pendingByRoom.value[turn.roomId]) {
          nextInterrupted[turn.roomId] = turn
        }
      }
      interruptedByRoom.value = nextInterrupted
    } catch {
      // Ambiente sem runtime Tauri (ex.: testes unitários).
    }
  }

  async function loadRooms(): Promise<void> {
    loading.value = true
    try {
      rooms.value = await listEphemeralRooms()
      await syncRuntimeTurns()
    } finally {
      loading.value = false
    }
  }

  void syncRuntimeTurns()

  async function loadMessages(roomId: string): Promise<EphemeralMessage[]> {
    if (roomId === DRAFT_ROOM_ID) return []
    const msgs = await listEphemeralMessages(roomId)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: msgs }
    return msgs
  }

  async function create(draft: NewEphemeralRoom): Promise<EphemeralRoom> {
    const room = await createEphemeralRoom(draft)
    rooms.value = [room, ...rooms.value]
    messagesByRoom.value = { ...messagesByRoom.value, [room.id]: [] }
    return room
  }

  async function saveAsThread(roomId: string): Promise<EphemeralRoom> {
    const updated = await saveEphemeralRoom(roomId)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
    return updated
  }

  async function setTemporary(
    roomId: string,
    isTemporary: boolean,
    autoCleanupHours: number | null = null,
  ): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return changeDraft({ isTemporary, autoCleanupHours })
    const updated = await setEphemeralRoomTemporary(roomId, isTemporary, autoCleanupHours)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
  }

  async function setModel(
    roomId: string,
    providerId: string | null,
    model: string | null,
    reasoningEffort: string | null = null,
  ): Promise<EphemeralRoom> {
    const updated = await updateEphemeralRoomModel(roomId, providerId, model, reasoningEffort)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
    return updated
  }

  async function setTarget(
    roomId: string,
    kind: 'chat' | 'channel',
    members: EphemeralRoom['members'],
    providerId: string | null,
    model: string | null,
    reasoningEffort: string | null = null,
  ): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return changeDraft({ kind, members, providerId, model, reasoningEffort })
    const previous = rooms.value.find((r) => r.id === roomId)
    rooms.value = rooms.value.map((r) =>
      r.id === roomId ? { ...r, kind, members, providerId, model, reasoningEffort } : r,
    )
    try {
      const updated = await updateEphemeralRoomMembers(
        roomId,
        kind,
        members,
        providerId,
        model,
        reasoningEffort,
      )
      rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
    } catch (error) {
      if (previous) {
        rooms.value = rooms.value.map((r) => (r.id === roomId ? previous : r))
      }
      throw error
    }
  }

  async function setProject(roomId: string, projectId: number | null): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return changeDraft({ projectId })
    const updated = await updateEphemeralRoomProject(roomId, projectId)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
  }

  async function rename(roomId: string, title: string): Promise<void> {
    const clean = title.trim()
    if (!clean) return
    if (roomId === DRAFT_ROOM_ID) return changeDraft({ title: clean })
    const updated = await renameEphemeralRoom(roomId, clean)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
  }

  function drainQueue(roomId: string): void {
    const queue = queuedByRoom.value[roomId]
    if (!queue || queue.length === 0) return
    const [nextItem, ...rest] = queue
    if (rest.length === 0) {
      const next = { ...queuedByRoom.value }
      delete next[roomId]
      queuedByRoom.value = next
    } else {
      queuedByRoom.value = { ...queuedByRoom.value, [roomId]: rest }
    }
    void sendTurn(roomId, nextItem.text, nextItem.options, nextItem.target)
  }

  async function sendTurn(
    roomId: string,
    text: string,
    options?: EphemeralTurnOptions,
    target?: PendingTurnTarget,
  ): Promise<EphemeralTurnResult> {
    clearInterruptedTurn(roomId)
    if (!pendingByRoom.value[roomId]) {
      startPendingTurn(roomId, text, target ?? DEFAULT_PENDING_TARGET)
    } else {
      errorByRoom.value = { ...errorByRoom.value, [roomId]: null }
    }
    try {
      const result = await sendEphemeralTurn(roomId, text, options)
      const current = messagesByRoom.value[roomId] ?? []
      messagesByRoom.value = {
        ...messagesByRoom.value,
        [roomId]: completeTurnMessages(current, result),
      }
      const lastTs = result.assistantMessage?.createdAt ?? result.userMessage.createdAt
      rooms.value = rooms.value.map((r) =>
        r.id === roomId
          ? { ...r, lastActivityAt: lastTs, ...(result.roomTitle ? { title: result.roomTitle } : {}) }
          : r,
      )
      errorByRoom.value = { ...errorByRoom.value, [roomId]: result.error }
      return result
    } catch (error) {
      errorByRoom.value = { ...errorByRoom.value, [roomId]: String(error) }
      throw error
    } finally {
      clearPendingTurn(roomId)
      drainQueue(roomId)
    }
  }

  async function resumeInterrupted(roomId: string): Promise<EphemeralTurnResult | null> {
    const turn = interruptedByRoom.value[roomId]
    if (!turn) return null
    clearInterruptedTurn(roomId)
    const fallback = fallbackTargetFor(roomId)
    pendingByRoom.value = {
      ...pendingByRoom.value,
      [roomId]: hydratePendingTurn({ ...turn, startedAt: Date.now() }, fallback),
    }
    errorByRoom.value = { ...errorByRoom.value, [roomId]: null }
    try {
      const result = await resumeEphemeralTurn(roomId)
      const current = messagesByRoom.value[roomId] ?? []
      messagesByRoom.value = {
        ...messagesByRoom.value,
        [roomId]: completeTurnMessages(current, result),
      }
      const lastTs = result.assistantMessage?.createdAt ?? result.userMessage.createdAt
      rooms.value = rooms.value.map((r) =>
        r.id === roomId
          ? { ...r, lastActivityAt: lastTs, ...(result.roomTitle ? { title: result.roomTitle } : {}) }
          : r,
      )
      errorByRoom.value = { ...errorByRoom.value, [roomId]: result.error }
      return result
    } catch (error) {
      errorByRoom.value = { ...errorByRoom.value, [roomId]: String(error) }
      throw error
    } finally {
      clearPendingTurn(roomId)
      drainQueue(roomId)
    }
  }

  async function discardInterrupted(roomId: string): Promise<void> {
    clearInterruptedTurn(roomId)
    await discardEphemeralInterruptedTurn(roomId).catch(() => false)
  }

  function cleanupRoomState(roomId: string): void {
    clearPendingTurn(roomId)
    clearInterruptedTurn(roomId)
    const nextQueued = { ...queuedByRoom.value }
    delete nextQueued[roomId]
    queuedByRoom.value = nextQueued
    const nextErrors = { ...errorByRoom.value }
    delete nextErrors[roomId]
    errorByRoom.value = nextErrors
  }

  async function discard(roomId: string): Promise<void> {
    await discardEphemeralRoom(roomId)
    rooms.value = rooms.value.filter((r) => r.id !== roomId)
    const next = { ...messagesByRoom.value }
    delete next[roomId]
    messagesByRoom.value = next
    cleanupRoomState(roomId)
  }

  async function clearRoom(roomId: string): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return
    await clearEphemeralMessages(roomId)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: [] }
    cleanupRoomState(roomId)
  }

  async function promote(
    roomId: string,
    targetProjectId: number,
    mode: 'channel' | 'task',
    name: string,
  ): Promise<PromoteEphemeralResult> {
    const result = await promoteEphemeralRoom(roomId, targetProjectId, mode, name)
    rooms.value = rooms.value.filter((r) => r.id !== roomId)
    const next = { ...messagesByRoom.value }
    delete next[roomId]
    messagesByRoom.value = next
    cleanupRoomState(roomId)
    return result
  }

  return {
    rooms,
    messagesByRoom,
    pendingByRoom,
    interruptedByRoom,
    queuedByRoom,
    errorByRoom,
    loading,
    draftChanges,
    resetDraft,
    pendingOf,
    interruptedOf,
    queuedOf,
    isSending,
    errorOf,
    setError,
    displayMessagesOf,
    startPendingTurn,
    transferPendingTurn,
    clearPendingTurn,
    enqueueMessage,
    removeQueuedMessage,
    stopTurn,
    syncRuntimeTurns,
    loadRooms,
    loadMessages,
    create,
    saveAsThread,
    setTemporary,
    setModel,
    setTarget,
    setProject,
    rename,
    sendTurn,
    resumeInterrupted,
    discardInterrupted,
    clearRoom,
    discard,
    promote,
  }
})
