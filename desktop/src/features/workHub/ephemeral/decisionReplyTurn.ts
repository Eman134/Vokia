import { answerLabel } from '../../decisions/decisionCopy'
import type { VokiaDecision } from '../../team/events'
import { useRoster } from '../../team/useRoster'
import { isDirectProviderRoom, roomTurnTarget } from './roomTurnTarget'
import { useEphemeral } from './useEphemeral'

// A resposta vira o próximo turno da thread: a tela o abre antes de o backend gravar a mensagem.
// Devolve o que desfaz essa abertura quando o envio falha.
export function startDecisionReplyTurn(decision: VokiaDecision, answer: string): ((error: string) => void) | null {
  const ephemeral = useEphemeral()
  const room = ephemeral.rooms.find((candidate) => candidate.id === decision.roomId)
  if (!decision.continuesThread || !room) return null
  const shown = answerLabel(decision.questions ?? [], answer)
  // Mesmo texto que o backend grava (resume_ephemeral_from_decision).
  const text = isDirectProviderRoom(room) ? shown : `@${decision.agent} ${shown}`
  // Com um turno em andamento, o indicador dele fica; a mensagem chega pelo evento do backend.
  const opened = !ephemeral.isSending(room.id)
  if (opened) ephemeral.startPendingTurn(room.id, text, roomTurnTarget(text, room, useRoster()))
  return (error) => {
    if (opened) ephemeral.clearPendingTurn(room.id)
    ephemeral.setError(room.id, error)
  }
}
