import { useWorkHub } from '../useWorkHub'
import type { EphemeralRoom, EphemeralTurnOptions } from './ephemeralApi'
import type { PendingTurnTarget } from './ephemeralTurnState'
import { useEphemeral } from './useEphemeral'

interface RoomTurn {
  room: EphemeralRoom
  text: string
  target: PendingTurnTarget
  options: EphemeralTurnOptions
}

// Devolve se o turno terminou sem erro; a falha já fica registrada na conversa.
export async function submitRoomTurn({ room, text, target, options }: RoomTurn): Promise<boolean> {
  const ephemeral = useEphemeral()
  let roomId = room.id
  const runId = ephemeral.startPendingTurn(roomId, text, target)
  try {
    const persistedId = await useWorkHub().persistRoom(room)
    ephemeral.transferPendingTurn(roomId, persistedId)
    roomId = persistedId
  } catch (error) {
    ephemeral.clearPendingTurn(roomId, runId)
    ephemeral.setError(roomId, String(error))
    return false
  }
  try {
    const result = await ephemeral.sendTurn(roomId, text, options, target)
    return !result.error
  } catch {
    return false
  }
}
