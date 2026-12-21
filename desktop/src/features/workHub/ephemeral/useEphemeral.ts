import { ref } from 'vue'
import { defineStore } from 'pinia'
import {
  appendEphemeralMessage,
  createEphemeralRoom,
  discardEphemeralRoom,
  listEphemeralMessages,
  listEphemeralRooms,
  promoteEphemeralRoom,
  updateEphemeralRoomProject,
  type EphemeralMessage,
  type EphemeralRoom,
  type NewEphemeralRoom,
  type PromoteEphemeralResult,
} from './ephemeralApi'

export const useEphemeral = defineStore('ephemeral', () => {
  const rooms = ref<EphemeralRoom[]>([])
  const messagesByRoom = ref<Record<string, EphemeralMessage[]>>({})
  const loading = ref(false)

  async function loadRooms(): Promise<void> {
    loading.value = true
    try {
      rooms.value = await listEphemeralRooms()
    } finally {
      loading.value = false
    }
  }

  async function loadMessages(roomId: string): Promise<EphemeralMessage[]> {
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

  async function setProject(roomId: string, projectId: number | null): Promise<EphemeralRoom> {
    const updated = await updateEphemeralRoomProject(roomId, projectId)
    rooms.value = rooms.value.map((r) => (r.id === roomId ? updated : r))
    return updated
  }

  async function sendMessage(
    roomId: string,
    text: string,
    toAgent = 'assistant',
  ): Promise<EphemeralMessage> {
    const msg = await appendEphemeralMessage(roomId, 'user', toAgent, text)
    const current = messagesByRoom.value[roomId] ?? []
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: [...current, msg] }
    rooms.value = rooms.value.map((r) =>
      r.id === roomId ? { ...r, lastActivityAt: msg.createdAt } : r,
    )
    return msg
  }

  async function discard(roomId: string): Promise<void> {
    await discardEphemeralRoom(roomId)
    rooms.value = rooms.value.filter((r) => r.id !== roomId)
    const next = { ...messagesByRoom.value }
    delete next[roomId]
    messagesByRoom.value = next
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
    loadRooms,
    loadMessages,
    create,
    setProject,
    sendMessage,
    discard,
    promote,
  }
})
