import type { Agent, VokiaAgentState, VokiaMessage } from '../team/events'
import { replicaOf } from '../team/agentCopies'

export type RequestPhase = 'sending' | 'working' | 'answered' | 'failed'

export interface TrackedRequest {
  id: number
  to: Agent
  projectId: number
  channelId?: number
  itemId?: string
  phase: RequestPhase
  // Instância que de fato atende o pedido (ex.: a réplica "Davi 2"); só se conhece quando ela muda de estado.
  instance?: Agent
  reply?: string
  // Mensagem recebida enquanto o agente ainda trabalhava (trecho fechado por steer); só fecha o pedido ao voltar a idle.
  pendingReply?: string
}

const SUMMARY_MAX_CHARS = 220
const ELLIPSIS = '…'
const WORKING_STATES: ReadonlySet<string> = new Set(['thinking', 'waiting'])

function isAgentOrReplica(speaker: string, target: Agent): boolean {
  return speaker === target || replicaOf(speaker)?.base === target
}

// Pedido com card ou canal só se dá por respondido na própria thread; sem escopo, qualquer resposta do agente no projeto vale,
// porque o pedido pode ter criado um card novo.
function inScope(request: TrackedRequest, scope: { projectId: number | null; channelId?: number; itemId?: string }): boolean {
  if (scope.projectId !== request.projectId) return false
  if (request.itemId !== undefined) return scope.itemId === request.itemId
  if (request.channelId !== undefined) return scope.channelId === request.channelId
  return true
}

export function summarizeReply(text: string): string {
  const flat = text.replace(/```[\s\S]*?```/g, ' ').replace(/\s+/g, ' ').trim()
  if (flat.length <= SUMMARY_MAX_CHARS) return flat
  return `${flat.slice(0, SUMMARY_MAX_CHARS - 1).trimEnd()}${ELLIPSIS}`
}

export function instanceFor(request: TrackedRequest, event: VokiaAgentState): Agent | undefined {
  if (!isAgentOrReplica(event.agent, request.to) || !inScope(request, event)) return request.instance
  return event.agent
}

export function afterAgentState(request: TrackedRequest, event: VokiaAgentState): RequestPhase {
  if (request.phase !== 'sending') return request.phase
  if (!isAgentOrReplica(event.agent, request.to) || !inScope(request, event)) return request.phase
  return WORKING_STATES.has(event.state) ? 'working' : request.phase
}

// Devolve o pedido atualizado quando a mensagem é a resposta dele; `null` quando a mensagem é de outra conversa.
export function afterMessage(
  request: TrackedRequest,
  message: VokiaMessage,
  options?: { agentStillWorking?: boolean },
): TrackedRequest | null {
  if (request.phase === 'answered' || request.phase === 'failed') return null
  if (message.to !== 'user' || !isAgentOrReplica(message.from, request.to) || !inScope(request, message)) return null
  const reply = summarizeReply(message.text)
  if (reply === '' && !message.isError) return null
  if (options?.agentStillWorking && !message.isError) {
    return { ...request, phase: 'working', pendingReply: reply }
  }
  return { ...request, phase: message.isError ? 'failed' : 'answered', reply, pendingReply: undefined }
}

// Quando o agente encerra o turno (idle) após ter publicado resposta, conclui o pedido pendente.
export function settleOnIdle(request: TrackedRequest, event: VokiaAgentState): TrackedRequest | null {
  if (event.state !== 'idle' || request.pendingReply === undefined) return null
  if (request.phase === 'answered' || request.phase === 'failed') return null
  if (!isAgentOrReplica(event.agent, request.to) || !inScope(request, event)) return null
  return { ...request, phase: 'answered', reply: request.pendingReply, pendingReply: undefined }
}
