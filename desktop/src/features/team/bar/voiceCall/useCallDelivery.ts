import { useErrorBalloon } from '../../../balloon/useErrorBalloon'
import { roomExecutionTarget } from '../../../permissions/executionTarget'
import { useExecutionMode } from '../../../permissions/useExecutionMode'
import { prototypeCallNotes } from '../../../prototype/prototypeAgentRequest'
import { resolvePrototypeRouteTarget } from '../../../prototype/prototypeThread'
import { usePrototypeEditor } from '../../../prototype/usePrototypeEditor'
import { roomTurnTarget } from '../../../workHub/ephemeral/roomTurnTarget'
import { useEphemeral } from '../../../workHub/ephemeral/useEphemeral'
import { voiceCallMessage, type VoiceCallInfo } from '../../message/voiceCallBlock'
import { useRequests, type RunResult } from '../../useRequests'
import { useRoster } from '../../useRoster'
import { useVoiceCallStore } from './useVoiceCallStore'
import type { ConversationCallTarget, PrototypeCallTarget, RoomCallTarget, VoiceCallTarget } from './voiceCallTarget'

export type CallOrigin = Pick<VoiceCallInfo, 'call' | 'first'>

export interface DeliveryOutcome {
  // A próxima fala pode sair; sem resultado quando o pedido só entrou na fila.
  release: (result: RunResult | null) => void
  // O pedido não saiu: a fala volta para quem chamou.
  refuse: () => void
}

export function useCallDelivery(target: VoiceCallTarget) {
  const call = useVoiceCallStore()
  const requests = useRequests()
  const editor = usePrototypeEditor()
  const ephemeral = useEphemeral()
  const roster = useRoster()
  const executionMode = useExecutionMode()
  const { reportError } = useErrorBalloon()

  async function sendToProject(
    destination: ConversationCallTarget | PrototypeCallTarget,
    text: string,
    { release, refuse }: DeliveryOutcome,
  ): Promise<void> {
    const sent = await requests.send(text, destination.agent, {
      projectId: destination.projectId,
      channelId: destination.itemId ? undefined : (destination.channelId ?? undefined),
      itemId: destination.itemId ?? undefined,
      userAuthored: true,
      onRejected: refuse,
      onSettled: (result: RunResult) => {
        if (result === 'paused') refuse()
        else release(result)
      },
    })
    if (!sent) refuse()
  }

  async function sendToPrototype(prototype: PrototypeCallTarget, speech: string, origin: CallOrigin, outcome: DeliveryOutcome): Promise<void> {
    if (prototype.roomId === undefined && prototype.itemId === undefined) {
      const destination = await resolvePrototypeRouteTarget({
        projectId: prototype.projectId,
        documentId: prototype.documentId,
        title: prototype.title,
        agent: prototype.agent,
        itemId: prototype.originItemId,
        originRoomId: prototype.originRoomId,
      })
      if (destination.kind === 'room') {
        prototype.roomId = destination.roomId
        prototype.itemId = null
      } else if (destination.kind === 'card') {
        prototype.itemId = destination.itemId
        prototype.roomId = null
      } else {
        prototype.itemId = null
        prototype.roomId = null
      }
    }
    const notes = prototypeCallNotes(
      { documentId: prototype.documentId, title: prototype.title, elements: editor.selectedElements, area: editor.selectedArea },
      call.intent,
    )
    const message = voiceCallMessage(speech, { ...origin, notes })
    if (prototype.roomId) {
      sendToRoom(
        { kind: 'room', agent: prototype.agent, place: prototype.place, roomId: prototype.roomId, cwd: null },
        speech,
        message,
        outcome,
      )
      return
    }
    await sendToProject(prototype, message, outcome)
  }

  // Não espera a resposta: encerrar a chamada depende só de o pedido ter saído.
  function sendToRoom(destination: RoomCallTarget, speech: string, text: string, { release, refuse }: DeliveryOutcome): void {
    const room = ephemeral.rooms.find((candidate) => candidate.id === destination.roomId)
    if (!room) {
      refuse()
      return
    }
    const turnTarget = roomTurnTarget(speech, room, roster)
    const options = {
      cwdOverride: destination.cwd,
      executionMode: executionMode.modeForTarget(roomExecutionTarget(room.id, room.projectId)),
    }
    if (ephemeral.isSending(room.id)) {
      ephemeral.enqueueMessage(room.id, text, turnTarget, options)
      release(null)
      return
    }
    ephemeral.sendTurn(room.id, text, options, turnTarget).then(
      (result) => {
        if (result.error) reportError(result.error)
        release(result.error ? 'failed' : 'finished')
      },
      (error: unknown) => {
        reportError(error)
        refuse()
      },
    )
  }

  async function deliver(speech: string, origin: CallOrigin, outcome: DeliveryOutcome): Promise<void> {
    try {
      const text = voiceCallMessage(speech, { ...origin, notes: [] })
      if (target.kind === 'room') sendToRoom(target, speech, text, outcome)
      else if (target.kind === 'prototype') await sendToPrototype(target, speech, origin, outcome)
      else await sendToProject(target, text, outcome)
    } catch (error) {
      outcome.refuse()
      reportError(error)
    }
  }

  return { deliver }
}
