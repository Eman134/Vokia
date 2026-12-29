import { ref } from 'vue'
import { listEphemeralRoomErrors, setEphemeralRoomError } from './ephemeralApi'

const UNPERSISTED_DRAFT_ROOM_ID = 'draft'

// Erro de cada thread, mostrado até ser dispensado ou outro turno começar; fica no banco para voltar ao reabrir o app.
export function useRoomErrors() {
  const errorByRoom = ref<Record<string, string | null>>({})

  function errorOf(roomId: string): string | null {
    return errorByRoom.value[roomId] ?? null
  }

  // Só a tela: para o que o backend já gravou.
  function showError(roomId: string, error: string | null): void {
    errorByRoom.value = { ...errorByRoom.value, [roomId]: error }
  }

  function setError(roomId: string, error: string | null): void {
    showError(roomId, error)
    if (roomId === UNPERSISTED_DRAFT_ROOM_ID) return
    void setEphemeralRoomError(roomId, error).catch((failure) => {
      console.warn('Não foi possível gravar o erro da thread', failure)
    })
  }

  async function loadErrors(): Promise<void> {
    const saved = await listEphemeralRoomErrors()
    const stored = Object.fromEntries(saved.map(({ roomId, message }) => [roomId, message]))
    // O que mudou nesta sessão vale mais que a leitura, que pode ter saído antes.
    errorByRoom.value = { ...stored, ...errorByRoom.value }
  }

  function forgetError(roomId: string): void {
    const next = { ...errorByRoom.value }
    delete next[roomId]
    errorByRoom.value = next
  }

  function transferError(fromRoomId: string, toRoomId: string): void {
    if (!(fromRoomId in errorByRoom.value)) return
    showError(toRoomId, errorByRoom.value[fromRoomId])
    forgetError(fromRoomId)
  }

  return { errorByRoom, errorOf, showError, setError, loadErrors, forgetError, transferError }
}
