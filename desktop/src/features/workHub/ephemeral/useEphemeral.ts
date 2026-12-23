import { ref } from 'vue'
import { defineStore } from 'pinia'
import {
  clearEphemeralMessages,
  createEphemeralRoom,
  discardEphemeralRoom,
  listEphemeralMessages,
  listEphemeralRooms,
  promoteEphemeralRoom,
  saveEphemeralRoom,
  sendEphemeralTurn,
  setEphemeralRoomTemporary,
  updateEphemeralRoomMembers,
  updateEphemeralRoomModel,
  updateEphemeralRoomProject,
  type EphemeralMessage,
  type EphemeralRoom,
  type EphemeralTurnOptions,
  type EphemeralTurnResult,
  type NewEphemeralRoom,
  type PromoteEphemeralResult,
} from './ephemeralApi'

// A tela inicial mostra uma conversa que só vai para o banco no primeiro envio.
export const DRAFT_ROOM_ID = 'draft'

export const useEphemeral = defineStore('ephemeral', () => {
  const rooms = ref<EphemeralRoom[]>([])
  const messagesByRoom = ref<Record<string, EphemeralMessage[]>>({})
  const loading = ref(false)
  const draftChanges = ref<Partial<EphemeralRoom>>({})

  function changeDraft(changes: Partial<EphemeralRoom>): void {
    draftChanges.value = { ...draftChanges.value, ...changes }
  }

  function resetDraft(): void {
    draftChanges.value = {}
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

  async function sendTurn(
    roomId: string,
    text: string,
    options?: EphemeralTurnOptions,
  ): Promise<EphemeralTurnResult> {
    const result = await sendEphemeralTurn(roomId, text, options)
    const current = messagesByRoom.value[roomId] ?? []
    const appended = result.assistantMessage
      ? [result.userMessage, result.assistantMessage]
      : [result.userMessage]
    // Numa conversa recém-criada, a carga das mensagens pode já ter trazido a do usuário.
    const kept = current.filter((message) => !appended.some((added) => added.id === message.id))
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: [...kept, ...appended] }
    const lastTs = result.assistantMessage?.createdAt ?? result.userMessage.createdAt
    rooms.value = rooms.value.map((r) =>
      r.id === roomId ? { ...r, lastActivityAt: lastTs } : r,
    )
    return result
  }

  async function discard(roomId: string): Promise<void> {
    await discardEphemeralRoom(roomId)
    rooms.value = rooms.value.filter((r) => r.id !== roomId)
    const next = { ...messagesByRoom.value }
    delete next[roomId]
    messagesByRoom.value = next
  }

  async function clearRoom(roomId: string): Promise<void> {
    if (roomId === DRAFT_ROOM_ID) return
    await clearEphemeralMessages(roomId)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: [] }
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
    return result
  }

  return {
    rooms,
    messagesByRoom,
    loading,
    draftChanges,
    resetDraft,
    loadRooms,
    loadMessages,
    create,
    saveAsThread,
    setTemporary,
    setModel,
    setTarget,
    setProject,
    sendTurn,
    clearRoom,
    discard,
    promote,
  }
})
