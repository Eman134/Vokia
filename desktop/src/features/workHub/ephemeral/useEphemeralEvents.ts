import { onScopeDispose, type Ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import {
  EPHEMERAL_ACTIVITY_EVENT,
  EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
  EPHEMERAL_BRANCH_FINISHED_EVENT,
  EPHEMERAL_ROOM_RENAMED_EVENT,
  EPHEMERAL_TURN_AGENT_EVENT,
  EPHEMERAL_TURN_FINISHED_EVENT,
  EPHEMERAL_USER_MESSAGE_EVENT,
  type EphemeralActivityEvent,
  type EphemeralAssistantMessageEvent,
  type EphemeralBranchFinishedEvent,
  type EphemeralMessage,
  type EphemeralRoom,
  type EphemeralRoomRenamedEvent,
  type EphemeralRuntimeTurn,
  type EphemeralTurnAgentEvent,
  type EphemeralTurnFinishedEvent,
  type EphemeralUserMessageEvent,
} from './ephemeralApi'
import {
  applySpeakerActivity,
  confirmPendingUserMessage,
  finishBranch,
  mergeEphemeralMessages,
  startBranch,
  updatePendingAgent,
  type PendingEphemeralTurn,
  type PendingTurnTarget,
} from './ephemeralTurnState'

interface EphemeralEventTargets {
  rooms: Ref<EphemeralRoom[]>
  messagesByRoom: Ref<Record<string, EphemeralMessage[]>>
  pendingByRoom: Ref<Record<string, PendingEphemeralTurn>>
  interruptedByRoom: Ref<Record<string, EphemeralRuntimeTurn>>
  showError: (roomId: string, error: string | null) => void
  fallbackTargetFor: (roomId: string) => PendingTurnTarget
  clearInterruptedTurn: (roomId: string) => void
  clearPendingTurn: (roomId: string, runId?: number, turnId?: string | null) => void
  shouldHandleTurnFinished?: (roomId: string, turnId?: string | null) => boolean
  drainQueue: (roomId: string) => void
}

// Leva os eventos das threads avulsas ao estado da tela; cada um traz a thread e, quando fala um agente, quem é.
export function useEphemeralEvents(targets: EphemeralEventTargets): void {
  const { rooms, messagesByRoom, pendingByRoom, interruptedByRoom } = targets
  const unlisteners: UnlistenFn[] = []
  let disposed = false

  function on<T>(event: string, handler: (payload: T) => void): void {
    void listen<T>(event, (ev) => handler(ev.payload))
      .then((fn) => {
        if (disposed) fn()
        else unlisteners.push(fn)
      })
      .catch(() => {
        // Ambiente sem runtime Tauri (ex.: testes unitários).
      })
  }

  function setPending(roomId: string, turn: PendingEphemeralTurn): void {
    pendingByRoom.value = { ...pendingByRoom.value, [roomId]: turn }
  }

  function touchRoom(roomId: string, lastActivityAt: number): void {
    rooms.value = rooms.value.map((room) => (room.id === roomId ? { ...room, lastActivityAt } : room))
  }

  function onRoomRenamed({ roomId, title }: EphemeralRoomRenamedEvent): void {
    rooms.value = rooms.value.map((room) => (room.id === roomId ? { ...room, title } : room))
  }

  function onUserMessage({ roomId, userMessage }: EphemeralUserMessageEvent): void {
    const updated = confirmPendingUserMessage(messagesByRoom.value[roomId] ?? [], pendingByRoom.value[roomId], userMessage)
    messagesByRoom.value = { ...messagesByRoom.value, [roomId]: updated.messages }
    if (updated.pending) setPending(roomId, updated.pending)
    touchRoom(roomId, userMessage.createdAt)
  }

  function onAssistantMessage({ roomId, assistantMessage }: EphemeralAssistantMessageEvent): void {
    messagesByRoom.value = {
      ...messagesByRoom.value,
      [roomId]: mergeEphemeralMessages(messagesByRoom.value[roomId] ?? [], [assistantMessage]),
    }
    touchRoom(roomId, assistantMessage.createdAt)
  }

  function onTurnAgent({ roomId, agentId, agentName, providerId, model, branch }: EphemeralTurnAgentEvent): void {
    targets.clearInterruptedTurn(roomId)
    if (!branch) targets.showError(roomId, null)
    const target = { targetAgentId: agentId, targetAgentName: agentName, providerId, model }
    const pending = pendingByRoom.value[roomId]
    if (branch) {
      setPending(roomId, startBranch(pending, target, targets.fallbackTargetFor(roomId)))
      return
    }
    setPending(roomId, updatePendingAgent(pending, target))
    if (!providerId && !model) return
    rooms.value = rooms.value.map((room) =>
      room.id === roomId && room.members.length === 0
        ? { ...room, providerId: providerId ?? room.providerId, model: model ?? room.model }
        : room,
    )
  }

  function onActivity({ roomId, agentId, agentName, activity }: EphemeralActivityEvent): void {
    targets.clearInterruptedTurn(roomId)
    if (!pendingByRoom.value[roomId]) targets.showError(roomId, null)
    setPending(
      roomId,
      applySpeakerActivity(pendingByRoom.value[roomId], { agentId, agentName }, activity, targets.fallbackTargetFor(roomId)),
    )
  }

  function onBranchFinished({ roomId, agentId }: EphemeralBranchFinishedEvent): void {
    const pending = pendingByRoom.value[roomId]
    if (pending) setPending(roomId, finishBranch(pending, agentId))
  }

  function onTurnFinished({ roomId, turnId, error, interrupted }: EphemeralTurnFinishedEvent): void {
    if (targets.shouldHandleTurnFinished && !targets.shouldHandleTurnFinished(roomId, turnId)) return
    targets.clearPendingTurn(roomId, undefined, turnId)
    if (interrupted) interruptedByRoom.value = { ...interruptedByRoom.value, [roomId]: interrupted }
    targets.showError(roomId, error)
    targets.drainQueue(roomId)
  }

  on(EPHEMERAL_ROOM_RENAMED_EVENT, onRoomRenamed)
  on(EPHEMERAL_USER_MESSAGE_EVENT, onUserMessage)
  on(EPHEMERAL_ASSISTANT_MESSAGE_EVENT, onAssistantMessage)
  on(EPHEMERAL_TURN_AGENT_EVENT, onTurnAgent)
  on(EPHEMERAL_ACTIVITY_EVENT, onActivity)
  on(EPHEMERAL_BRANCH_FINISHED_EVENT, onBranchFinished)
  on(EPHEMERAL_TURN_FINISHED_EVENT, onTurnFinished)

  onScopeDispose(() => {
    disposed = true
    while (unlisteners.length > 0) unlisteners.pop()?.()
  })
}
