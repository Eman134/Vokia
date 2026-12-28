import { ref } from 'vue'
import { defineStore } from 'pinia'
import {
  clearEphemeralMessages,
  createEphemeralRoom,
  discardEphemeralInterruptedTurn,
  discardEphemeralRoom,
  listActiveEphemeralTurns,
  listEphemeralMessages,
  listEphemeralRooms,
  listInterruptedEphemeralTurns,
  promoteEphemeralRoom,
  renameEphemeralRoom,
  resumeEphemeralTurn,
  saveEphemeralRoom,
  sendEphemeralTurn,
  setEphemeralRoomConcluded,
  setEphemeralRoomTemporary,
  steerEphemeralTurn,
  stopEphemeralTurn,
  updateEphemeralRoomMembers,
  updateEphemeralRoomModel,
  updateEphemeralRoomProject,
  type EphemeralMessage,
  type EphemeralRoom,
  type EphemeralRuntimeTurn,
  type EphemeralTurnOptions,
  type EphemeralTurnResult,
  type NewEphemeralRoom,
  type PromoteEphemeralResult,
} from './ephemeralApi'
import {
  buildDisplayMessages,
  completeTurnMessages,
  createPendingTurn,
  createQueuedMessage,
  hydratePendingTurn,
  mergeEphemeralMessages,
  type DisplayEphemeralMessage,
  type PendingEphemeralTurn,
  type PendingTurnTarget,
  type QueuedEphemeralMessage,
} from './ephemeralTurnState'
import { EphemeralQueueGuard } from './ephemeralQueueGuard'
import { useEphemeralEvents } from './useEphemeralEvents'
import { useRoomErrors } from './useRoomErrors'
import { useRoomGitRefs } from './useRoomGitRefs'

// A tela inicial mostra uma conversa que só vai para o banco no primeiro envio.
export const DRAFT_ROOM_ID = 'draft'

const DEFAULT_PENDING_TARGET: PendingTurnTarget = {
  targetAgentId: 'ember',
  targetAgentName: 'Ember',
  providerId: null,
  model: null,
}

export const useEphemeral = defineStore('ephemeral', () => {
  const rooms = ref<EphemeralRoom[]>([])
  const messagesByRoom = ref<Record<string, EphemeralMessage[]>>({})
  const pendingByRoom = ref<Record<string, PendingEphemeralTurn>>({})
  const interruptedByRoom = ref<Record<string, EphemeralRuntimeTurn>>({})
  const queuedByRoom = ref<Record<string, QueuedEphemeralMessage[]>>({})
  const queueGuard = new EphemeralQueueGuard()
  const { errorByRoom, errorOf, showError, setError, loadErrors, forgetError, transferError } = useRoomErrors()
  const { gitRefOf, setGitRef, forgetGitRef, transferGitRef } = useRoomGitRefs()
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

  useEphemeralEvents({
    rooms,
    messagesByRoom,
    pendingByRoom,
    interruptedByRoom,
    showError,
    fallbackTargetFor,
    clearInterruptedTurn,
    clearPendingTurn,
    shouldHandleTurnFinished: (roomId, turnId) => queueGuard.shouldHandleFinishedEvent(roomId, turnId),
    drainQueue,
  })

  function changeDraft(changes: Partial<EphemeralRoom>): void {
    draftChanges.value = { ...draftChanges.value, ...changes }
  }

  function resetDraft(): void {
    draftChanges.value = {}
    forgetError(DRAFT_ROOM_ID)
    forgetGitRef(DRAFT_ROOM_ID)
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

  function displayMessagesOf(roomId: string): DisplayEphemeralMessage[] {
    return buildDisplayMessages(roomId, messagesByRoom.value[roomId] ?? [], pendingByRoom.value[roomId])
  }

  function startPendingTurn(roomId: string, text: string, target: PendingTurnTarget): number {
    const turn = createPendingTurn(text, target)
    const runId = queueGuard.start(roomId)
    pendingByRoom.value = { ...pendingByRoom.value, [roomId]: turn }
    showError(roomId, null)
    return runId
  }

  function transferPendingTurn(fromRoomId: string, toRoomId: string): void {
    if (fromRoomId === toRoomId) return
    const pending = pendingByRoom.value[fromRoomId]
    if (pending) {
      const nextPending = { ...pendingByRoom.value, [toRoomId]: pending }
      delete nextPending[fromRoomId]
      pendingByRoom.value = nextPending
      queueGuard.transfer(fromRoomId, toRoomId)
    }
    const queued = queuedByRoom.value[fromRoomId]
    if (queued && queued.length > 0) {
      const nextQueued = { ...queuedByRoom.value, [toRoomId]: [...(queuedByRoom.value[toRoomId] ?? []), ...queued] }
      delete nextQueued[fromRoomId]
      queuedByRoom.value = nextQueued
    }
    transferError(fromRoomId, toRoomId)
  }

  function clearPendingTurn(roomId: string, runId?: number, turnId?: string | null): void {
    if (!queueGuard.clear(roomId, runId)) return
    queueGuard.markFinishedTurnId(turnId)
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

  async function sendDirectNow(
    roomId: string,
    text: string,
    target?: PendingTurnTarget,
  ): Promise<boolean> {
    const clean = text.trim()
    if (!clean) return false
    const resolvedTarget = target ?? fallbackTargetFor(roomId)
    if (!isSending(roomId)) {
      void sendTurn(roomId, clean, undefined, resolvedTarget)
      return true
    }
    try {
      const result = await steerEphemeralTurn(roomId, clean)
      if (result.delivered) {
        if (result.userMessage) {
          messagesByRoom.value = {
            ...messagesByRoom.value,
            [roomId]: mergeEphemeralMessages(messagesByRoom.value[roomId] ?? [], [result.userMessage]),
          }
        }
        return true
      }
    } catch {
      // Se o steering falhar, entra como próximo pedido na fila sem perder a pergunta.
    }
    if (!isSending(roomId)) {
      void sendTurn(roomId, clean, undefined, resolvedTarget)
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
    if (!item || !queueGuard.beginSteering(id)) return false
    if (!isSending(roomId)) {
      queueGuard.endSteering(id)
      removeQueuedMessage(roomId, id)
      void sendTurn(roomId, item.text, item.options, item.target)
      return true
    }
    try {
      const result = await steerEphemeralTurn(roomId, item.text)
      if (result.delivered) {
        removeQueuedMessage(roomId, id)
        if (result.userMessage) {
          messagesByRoom.value = {
            ...messagesByRoom.value,
            [roomId]: mergeEphemeralMessages(messagesByRoom.value[roomId] ?? [], [result.userMessage]),
          }
        }
        return true
      }
    } catch {
      // Se o steering não estiver disponível ou falhar, prioriza o item na fila sem perder a mensagem.
    } finally {
      queueGuard.endSteering(id)
    }
    // O turno pode ter terminado e drenado este item durante o await de steering.
    const stillQueued = queuedByRoom.value[roomId]?.find((entry) => entry.id === id)
    if (!stillQueued) return false
    if (!isSending(roomId)) {
      removeQueuedMessage(roomId, id)
      void sendTurn(roomId, stillQueued.text, stillQueued.options, stillQueued.target)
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

  async function stopTurn(roomId: string): Promise<boolean> {
    if (roomId === DRAFT_ROOM_ID) return false
    return stopEphemeralTurn(roomId)
  }

  async function syncRuntimeTurns(): Promise<void> {
    try {
      const [activeTurns, interruptedTurns] = await Promise.all([
        listActiveEphemeralTurns(),
        listInterruptedEphemeralTurns(),
        loadErrors(),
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

  async function setConcluded(roomId: string, concluded: boolean): Promise<void> {
    const updated = await setEphemeralRoomConcluded(roomId, concluded)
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
    const next = queueGuard.dequeueIfIdle(roomId, isSending(roomId), queuedByRoom.value)
    if (!next) return
    queuedByRoom.value = next.nextQueue
    // sendTurn chama startPendingTurn de forma síncrona antes do primeiro await: sem hiato entre fila e pending.
    void sendTurn(roomId, next.item.text, next.item.options, next.item.target).catch(() => {})
  }

  async function sendTurn(
    roomId: string,
    text: string,
    options?: EphemeralTurnOptions,
    target?: PendingTurnTarget,
  ): Promise<EphemeralTurnResult> {
    clearInterruptedTurn(roomId)
    let runId: number
    if (!pendingByRoom.value[roomId]) {
      runId = startPendingTurn(roomId, text, target ?? DEFAULT_PENDING_TARGET)
    } else {
      runId = queueGuard.ensureRunId(roomId)
      showError(roomId, null)
    }
    try {
      const result = await sendEphemeralTurn(roomId, text, options)
      if (queueGuard.isCurrent(roomId, runId)) {
        queueGuard.bindTurnId(roomId, result.turnId)
      }
      queueGuard.markFinishedTurnId(result.turnId)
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
      if (queueGuard.isCurrent(roomId, runId)) {
        showError(roomId, result.error)
      }
      return result
    } catch (error) {
      if (queueGuard.isCurrent(roomId, runId)) {
        setError(roomId, String(error))
      }
      throw error
    } finally {
      if (queueGuard.isCurrent(roomId, runId)) {
        clearPendingTurn(roomId, runId)
        drainQueue(roomId)
      }
    }
  }

  async function resumeInterrupted(roomId: string): Promise<EphemeralTurnResult | null> {
    const turn = interruptedByRoom.value[roomId]
    if (!turn) return null
    clearInterruptedTurn(roomId)
    const fallback = fallbackTargetFor(roomId)
    const runId = queueGuard.start(roomId)
    pendingByRoom.value = {
      ...pendingByRoom.value,
      [roomId]: hydratePendingTurn({ ...turn, startedAt: Date.now() }, fallback),
    }
    showError(roomId, null)
    try {
      const result = await resumeEphemeralTurn(roomId)
      if (queueGuard.isCurrent(roomId, runId)) {
        queueGuard.bindTurnId(roomId, result.turnId)
      }
      queueGuard.markFinishedTurnId(result.turnId)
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
      if (queueGuard.isCurrent(roomId, runId)) {
        showError(roomId, result.error)
      }
      return result
    } catch (error) {
      if (queueGuard.isCurrent(roomId, runId)) {
        setError(roomId, String(error))
      }
      throw error
    } finally {
      if (queueGuard.isCurrent(roomId, runId)) {
        clearPendingTurn(roomId, runId)
        drainQueue(roomId)
      }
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
    forgetError(roomId)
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
    gitRefOf,
    setGitRef,
    forgetGitRef,
    transferGitRef,
    displayMessagesOf,
    startPendingTurn,
    transferPendingTurn,
    clearPendingTurn,
    enqueueMessage,
    removeQueuedMessage,
    sendDirectNow,
    sendQueuedNow,
    stopTurn,
    syncRuntimeTurns,
    loadRooms,
    loadMessages,
    create,
    saveAsThread,
    setTemporary,
    setConcluded,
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
