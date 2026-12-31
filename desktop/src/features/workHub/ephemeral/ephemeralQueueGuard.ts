import type { QueuedEphemeralMessage } from './ephemeralTurnState'

const MAX_FINISHED_TURN_IDS = 128

// Identifica cada turno em voo por sala para impedir que um finally ou evento atrasado apague o turno seguinte ou drene duas vezes.
export class EphemeralQueueGuard {
  private nextRunId = 1
  private activeRunByRoom = new Map<string, number>()
  private backendTurnIdByRoom = new Map<string, string>()
  private finishedTurnIds = new Set<string>()
  private steeringIds = new Set<number>()

  start(roomId: string): number {
    const runId = this.nextRunId++
    this.activeRunByRoom.set(roomId, runId)
    this.backendTurnIdByRoom.delete(roomId)
    return runId
  }

  ensureRunId(roomId: string): number {
    return this.activeRunByRoom.get(roomId) ?? this.start(roomId)
  }

  current(roomId: string): number | undefined {
    return this.activeRunByRoom.get(roomId)
  }

  isCurrent(roomId: string, runId: number): boolean {
    return this.activeRunByRoom.get(roomId) === runId
  }

  bindTurnId(roomId: string, turnId: string | null | undefined): void {
    if (!turnId) return
    this.backendTurnIdByRoom.set(roomId, turnId)
  }

  markFinishedTurnId(turnId: string | null | undefined): void {
    if (!turnId) return
    if (this.finishedTurnIds.size >= MAX_FINISHED_TURN_IDS) {
      const oldest = this.finishedTurnIds.values().next().value
      if (oldest !== undefined) this.finishedTurnIds.delete(oldest)
    }
    this.finishedTurnIds.add(turnId)
  }

  shouldHandleFinishedEvent(roomId: string, turnId: string | null | undefined): boolean {
    if (!turnId) return true
    if (this.finishedTurnIds.has(turnId)) return false
    const activeTurnId = this.backendTurnIdByRoom.get(roomId)
    if (activeTurnId !== undefined && activeTurnId !== turnId) return false
    return true
  }

  beginSteering(id: number): boolean {
    if (this.steeringIds.has(id)) return false
    this.steeringIds.add(id)
    return true
  }

  endSteering(id: number): void {
    this.steeringIds.delete(id)
  }

  isSteering(id: number): boolean {
    return this.steeringIds.has(id)
  }

  transfer(fromRoomId: string, toRoomId: string): void {
    if (fromRoomId === toRoomId) return
    const runId = this.activeRunByRoom.get(fromRoomId)
    if (runId !== undefined) {
      this.activeRunByRoom.set(toRoomId, runId)
      this.activeRunByRoom.delete(fromRoomId)
    }
    const turnId = this.backendTurnIdByRoom.get(fromRoomId)
    if (turnId !== undefined) {
      this.backendTurnIdByRoom.set(toRoomId, turnId)
      this.backendTurnIdByRoom.delete(fromRoomId)
    }
  }

  clear(roomId: string, runId?: number): boolean {
    if (runId !== undefined && this.activeRunByRoom.get(roomId) !== runId) return false
    const turnId = this.backendTurnIdByRoom.get(roomId)
    if (turnId !== undefined) this.markFinishedTurnId(turnId)
    this.activeRunByRoom.delete(roomId)
    this.backendTurnIdByRoom.delete(roomId)
    return true
  }

  dequeueIfIdle(
    roomId: string,
    isSending: boolean,
    queuedByRoom: Record<string, QueuedEphemeralMessage[]>,
    isBlocked?: (item: QueuedEphemeralMessage) => boolean,
  ): { item: QueuedEphemeralMessage; nextQueue: Record<string, QueuedEphemeralMessage[]> } | null {
    if (isSending) return null
    const queue = queuedByRoom[roomId]
    if (!queue || queue.length === 0) return null
    if (queue.some((entry) => entry.editing)) return null
    const index = queue.findIndex((entry) => !this.steeringIds.has(entry.id) && !isBlocked?.(entry))
    if (index === -1) return null
    const item = queue[index]!
    const rest = [...queue.slice(0, index), ...queue.slice(index + 1)]
    if (rest.length === 0) {
      const nextQueue = { ...queuedByRoom }
      delete nextQueue[roomId]
      return { item, nextQueue }
    }
    return { item, nextQueue: { ...queuedByRoom, [roomId]: rest } }
  }
}
