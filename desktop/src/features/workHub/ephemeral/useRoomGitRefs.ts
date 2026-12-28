import { ref } from 'vue'
import type { SelectedGitRef } from './GitRefPicker.vue'

export function useRoomGitRefs() {
  const gitRefByRoom = ref<Record<string, SelectedGitRef | null>>({})

  function gitRefOf(roomId: string): SelectedGitRef | null {
    return gitRefByRoom.value[roomId] ?? null
  }

  function setGitRef(roomId: string, value: SelectedGitRef | null): void {
    gitRefByRoom.value = { ...gitRefByRoom.value, [roomId]: value }
  }

  function forgetGitRef(roomId: string): void {
    const next = { ...gitRefByRoom.value }
    delete next[roomId]
    gitRefByRoom.value = next
  }

  function transferGitRef(fromRoomId: string, toRoomId: string): void {
    if (!(fromRoomId in gitRefByRoom.value)) return
    setGitRef(toRoomId, gitRefByRoom.value[fromRoomId])
    forgetGitRef(fromRoomId)
  }

  return { gitRefOf, setGitRef, forgetGitRef, transferGitRef }
}
