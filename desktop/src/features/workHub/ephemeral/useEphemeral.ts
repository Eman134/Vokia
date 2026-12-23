import { onScopeDispose, ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import {
  clearEphemeralMessages,
  createEphemeralRoom,
  discardEphemeralRoom,
  EPHEMERAL_ACTIVITY_EVENT,
  EPHEMERAL_USER_MESSAGE_EVENT,
  listEphemeralMessages,
  listEphemeralRooms,
  promoteEphemeralRoom,
  renameEphemeralRoom,
  saveEphemeralRoom,
  sendEphemeralTurn,
  setEphemeralRoomTemporary,
  updateEphemeralRoomMembers,
  updateEphemeralRoomModel,
  updateEphemeralRoomProject,
  type EphemeralActivityEvent,
  type EphemeralMessage,
  type EphemeralRoom,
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
  updatePendingActivity,
  type DisplayEphemeralMessage,
  type PendingEphemeralTurn,
  type PendingTurnTarget,
} from './ephemeralTurnState'

// A tela inicial mostra uma conversa que só vai para o banco no primeiro envio.
export const DRAFT_ROOM_ID = 'draft'

const DEFAULT_PENDING_TARGET: PendingTurnTarget = {
  targetAgentId: 'assistant',
  targetAgentName: 'Claude',
  providerId: 'claude',
  model: null,
}

export const useEphemeral = defineStore('ephemeral', () => {
  const rooms = ref<EphemeralRoom[]>([])
  const messagesByRoom = ref<Record<string, EphemeralMessage[]>>({})
  const pendingByRoom = ref<Record<string, PendingEphemeralTurn>>({})
  const errorByRoom = ref<Record<string, string | null>>({})
  const loading = ref(false)
  const draftChanges = ref<Partial<EphemeralRoom>>({})

  let unlistenUserMessage: UnlistenFn | null = null
  let unlistenActivity: UnlistenFn | null = null
  let disposed = false

  void listen<EphemeralUserMessageEvent>(EPHEMERAL_USER_MESSAGE_EVENT, (event) => {
    const { roomId, userMessage } = event.payload
    const current = messagesByRoom.value[roomId] ?? []
    const currentPending = pendingByRoom.value[roomId]
    const updated = confirmPendingUserMessage(current, currentPending, userMessage)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: updated.messages }
    if (updated.pending) {
      pendingByRoom.value = { ...pendingByRoom.value, [roomId]: updated.pending }
    }
    rooms.value = rooms.value.map((r) =>
      r.id === roomId ? { ...r, lastActivityAt: userMessage.createdAt } : r,
    )
  })
    .then((fn) => {
      if (disposed) fn()
      else unlistenUserMessage = fn
    })
    .catch(() => {
      // Ambiente sem runtime Tauri (ex.: testes unitários).
    })

  void listen<EphemeralActivityEvent>(EPHEMERAL_ACTIVITY_EVENT, (event) => {
    const { roomId, activity } = event.payload
    const nextPending = updatePendingActivity(pendingByRoom.value[roomId], activity)
    if (nextPending) {
      pendingByRoom.value = { ...pendingByRoom.value, [roomId]: nextPending }
    }
  })
    .then((fn) => {
      if (disposed) fn()
      else unlistenActivity = fn
    })
    .catch(() => {
      // Ambiente sem runtime Tauri (ex.: testes unitários).
    })

  onScopeDispose(() => {
    disposed = true
    unlistenUserMessage?.()
    unlistenUserMessage = null
    unlistenActivity?.()
    unlistenActivity = null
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
    if (!pending) return
    const nextPending = { ...pendingByRoom.value, [toRoomId]: pending }
    delete nextPending[fromRoomId]
    pendingByRoom.value = nextPending
    const nextErrors = { ...errorByRoom.value }
    if (fromRoomId in nextErrors) {
      nextErrors[toRoomId] = nextErrors[fromRoomId]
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

  async function loadRooms(): Promise<void> {
    loading.value = true
    try {
      rooms.value = await listEphemeralRooms()
    } finally {
      loading.value = false
    }
  }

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
  ): Promise<EphemeralRoom> {
    const updated = await updateEphemeralRoomModel(roomId, providerId, model)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
    return updated
  }

  async function setTarget(
    roomId: string,
    kind: 'chat' | 'channel',
    members: EphemeralRoom['members'],
    providerId: string | null,
    model: string | null,
  ): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return changeDraft({ kind, members, providerId, model })
    const previous = rooms.value.find((r) => r.id === roomId)
    rooms.value = rooms.value.map((r) =>
      r.id === roomId ? { ...r, kind, members, providerId, model } : r,
    )
    try {
      const updated = await updateEphemeralRoomMembers(roomId, kind, members, providerId, model)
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

  async function sendTurn(
    roomId: string,
    text: string,
    options?: EphemeralTurnOptions,
    target?: PendingTurnTarget,
  ): Promise<EphemeralTurnResult> {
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
    }
  }

  async function discard(roomId: string): Promise<void> {
    await discardEphemeralRoom(roomId)
    rooms.value = rooms.value.filter((r) => r.id !== roomId)
    const next = { ...messagesByRoom.value }
    delete next[roomId]
    messagesByRoom.value = next
    clearPendingTurn(roomId)
    const nextErrors = { ...errorByRoom.value }
    delete nextErrors[roomId]
    errorByRoom.value = nextErrors
  }

  async function clearRoom(roomId: string): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return
    await clearEphemeralMessages(roomId)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: [] }
    clearPendingTurn(roomId)
    errorByRoom.value = { ...errorByRoom.value, [roomId]: null }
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
    clearPendingTurn(roomId)
    const nextErrors = { ...errorByRoom.value }
    delete nextErrors[roomId]
    errorByRoom.value = nextErrors
    return result
  }

  return {
    rooms,
    messagesByRoom,
    pendingByRoom,
    errorByRoom,
    loading,
    draftChanges,
    resetDraft,
    pendingOf,
    isSending,
    errorOf,
    setError,
    displayMessagesOf,
    startPendingTurn,
    transferPendingTurn,
    clearPendingTurn,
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
    clearRoom,
    discard,
    promote,
  }
})
