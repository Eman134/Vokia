import type { Attachment } from '../../attachments/attachmentsApi'
import type { TurnActivity, TurnUsage } from '../../team/events'
import type {
  EphemeralMessage,
  EphemeralRuntimeTurn,
  EphemeralTurnOptions,
  EphemeralTurnResult,
} from './ephemeralApi'

export type EphemeralTurnPhase = 'sending' | 'responding'

export interface PendingTurnTarget {
  targetAgentId: string
  targetAgentName: string
  providerId: string | null
  model: string | null
}

export interface PendingEphemeralTurn extends PendingTurnTarget {
  tempId: number
  text: string
  createdAt: number
  startedAt: number
  phase: EphemeralTurnPhase
  persistedUserMessageId: number | null
  activity?: TurnActivity
  // Último sinal de progresso do agente: é daqui que se conta o tempo de um comando parado.
  activityAt?: number
  // Ferramentas que rodavam quando o usuário escreveu: o agente só lê a mensagem quando elas terminam.
  busyWhenAsked?: string[]
  // Agentes chamados em paralelo que ainda trabalham; enquanto houver algum, quem delegou só espera.
  branches?: PendingEphemeralTurn[]
  isBranch?: boolean
}

export interface QueuedEphemeralMessage {
  id: number
  text: string
  options?: EphemeralTurnOptions
  target: PendingTurnTarget
  queuedAt: number
  editing?: boolean
  attachments?: Attachment[]
  acknowledgedDecisionIds?: number[]
}

export interface DisplayEphemeralMessage extends EphemeralMessage {
  pending?: boolean
}

let nextTempId = -1
let nextQueueId = 1

export function createPendingTurn(
  text: string,
  target: PendingTurnTarget,
  now = Date.now(),
): PendingEphemeralTurn {
  return {
    tempId: nextTempId--,
    text,
    createdAt: now,
    startedAt: now,
    phase: 'sending',
    persistedUserMessageId: null,
    targetAgentId: target.targetAgentId,
    targetAgentName: target.targetAgentName,
    providerId: target.providerId,
    model: target.model,
  }
}

export function createQueuedMessage(
  text: string,
  target: PendingTurnTarget,
  options?: EphemeralTurnOptions,
  now = Date.now(),
  extra?: Pick<QueuedEphemeralMessage, 'attachments' | 'acknowledgedDecisionIds'>,
): QueuedEphemeralMessage {
  return {
    id: nextQueueId++,
    text,
    options,
    target,
    queuedAt: now,
    editing: false,
    ...(extra?.attachments ? { attachments: extra.attachments } : {}),
    ...(extra?.acknowledgedDecisionIds?.length ? { acknowledgedDecisionIds: extra.acknowledgedDecisionIds } : {}),
  }
}

export function mergeEphemeralMessages(
  current: readonly EphemeralMessage[],
  incoming: readonly EphemeralMessage[],
): EphemeralMessage[] {
  if (incoming.length === 0) return [...current]
  const incomingIds = new Set(incoming.map((msg) => msg.id))
  const kept = current.filter((msg) => !incomingIds.has(msg.id))
  // O id é a ordem de gravação: a mensagem que abriu o turno volta no resultado dele e não pode ir para o fim.
  return [...kept, ...incoming].sort((a, b) => a.id - b.id)
}

function runningCalls(turn: PendingEphemeralTurn): string[] {
  return (turn.activity?.tools ?? []).filter((tool) => tool.status === 'running').map((tool) => tool.callId)
}

function askedTurn(turn: PendingEphemeralTurn, now: number): PendingEphemeralTurn {
  return { ...turn, startedAt: now, activityAt: now, busyWhenAsked: runningCalls(turn) }
}

// Mensagem no meio do turno: o que veio antes já está na conversa, e o agente que a recebeu começa outro trecho.
function askDuringTurn(pending: PendingEphemeralTurn, agentName: string, now: number): PendingEphemeralTurn {
  if (!pending.branches?.length) return askedTurn(pending, now)
  return {
    ...pending,
    branches: pending.branches.map((branch) => (branch.targetAgentName === agentName ? askedTurn(branch, now) : branch)),
  }
}

export function waitsToReadMessage(turn: PendingEphemeralTurn): boolean {
  if (!turn.busyWhenAsked?.length || turn.activity?.userReply) return false
  const running = new Set(runningCalls(turn))
  return turn.busyWhenAsked.some((callId) => running.has(callId))
}

export function confirmPendingUserMessage(
  current: readonly EphemeralMessage[],
  pending: PendingEphemeralTurn | undefined,
  userMessage: EphemeralMessage,
  now = Date.now(),
): { messages: EphemeralMessage[]; pending: PendingEphemeralTurn | undefined } {
  const messages = mergeEphemeralMessages(current, [userMessage])
  if (!pending) return { messages, pending }
  const turn = pending.phase === 'responding' ? askDuringTurn(pending, userMessage.toAgent, now) : pending
  return {
    messages,
    pending: {
      ...turn,
      phase: 'responding',
      persistedUserMessageId: userMessage.id,
    },
  }
}

export function hydratePendingTurn(
  turn: EphemeralRuntimeTurn,
  fallbackTarget: PendingTurnTarget,
  now = Date.now(),
): PendingEphemeralTurn {
  const startedAt = turn.startedAt > 0 ? turn.startedAt : now
  return {
    tempId: nextTempId--,
    text: turn.text,
    createdAt: startedAt,
    startedAt,
    phase: 'responding',
    persistedUserMessageId: null,
    targetAgentId: turn.agentId || fallbackTarget.targetAgentId,
    targetAgentName: turn.agentName || fallbackTarget.targetAgentName,
    providerId: turn.providerId ?? fallbackTarget.providerId,
    model: turn.model ?? fallbackTarget.model,
  }
}

export function updatePendingAgent(
  pending: PendingEphemeralTurn | undefined,
  target: PendingTurnTarget,
  now = Date.now(),
): PendingEphemeralTurn {
  if (!pending) {
    return {
      tempId: nextTempId--,
      text: '',
      createdAt: now,
      startedAt: now,
      phase: 'responding',
      persistedUserMessageId: null,
      targetAgentId: target.targetAgentId,
      targetAgentName: target.targetAgentName,
      providerId: target.providerId,
      model: target.model,
    }
  }
  const switched = pending.targetAgentId !== target.targetAgentId
  return {
    ...pending,
    targetAgentId: target.targetAgentId,
    targetAgentName: target.targetAgentName,
    providerId: target.providerId,
    model: target.model,
    activity: switched ? undefined : pending.activity,
    activityAt: switched ? undefined : pending.activityAt,
    busyWhenAsked: switched ? undefined : pending.busyWhenAsked,
    branches: undefined,
  }
}

function upsertBranch(
  pending: PendingEphemeralTurn,
  agentId: string,
  update: (branch: PendingEphemeralTurn | undefined) => PendingEphemeralTurn,
): PendingEphemeralTurn {
  const branches = pending.branches ?? []
  const known = branches.find((branch) => branch.targetAgentId === agentId)
  const next = { ...update(known), isBranch: true }
  return {
    ...pending,
    phase: 'responding',
    activity: undefined,
    branches: known ? branches.map((branch) => (branch === known ? next : branch)) : [...branches, next],
  }
}

export function startBranch(
  pending: PendingEphemeralTurn | undefined,
  target: PendingTurnTarget,
  lead: PendingTurnTarget,
  now = Date.now(),
): PendingEphemeralTurn {
  return upsertBranch(pending ?? updatePendingAgent(undefined, lead, now), target.targetAgentId, (branch) => updatePendingAgent(branch, target, now))
}

export function finishBranch(pending: PendingEphemeralTurn, agentId: string): PendingEphemeralTurn {
  const branches = pending.branches?.filter((branch) => branch.targetAgentId !== agentId)
  return { ...pending, branches: branches?.length ? branches : undefined }
}

// Atividade de quem não é o agente da vez é de um ramo, mesmo que o início dele tenha se perdido num recarregamento.
export function applySpeakerActivity(
  pending: PendingEphemeralTurn | undefined,
  speaker: { agentId: string; agentName: string },
  activity: TurnActivity,
  fallback: PendingTurnTarget,
  now = Date.now(),
): PendingEphemeralTurn {
  const target = { ...fallback, targetAgentId: speaker.agentId, targetAgentName: speaker.agentName }
  if (!pending || pending.targetAgentId === speaker.agentId) {
    return { ...(pending ?? updatePendingAgent(undefined, target, now)), phase: 'responding', activity, activityAt: now }
  }
  return upsertBranch(pending, speaker.agentId, (branch) => ({ ...(branch ?? updatePendingAgent(undefined, target, now)), activity, activityAt: now }))
}

export function speakingTurns(pending: PendingEphemeralTurn): PendingEphemeralTurn[] {
  return pending.branches?.length ? pending.branches : [pending]
}

export function parseEphemeralActivity(raw: string | null | undefined): TurnActivity | null {
  if (!raw || !raw.trim()) return null
  try {
    const parsed = JSON.parse(raw) as Partial<TurnActivity>
    if (!parsed || !Array.isArray(parsed.tools)) return null
    return parsed as TurnActivity
  } catch {
    return null
  }
}

export function parseEphemeralUsage(raw: string | null | undefined): TurnUsage | null {
  if (!raw || !raw.trim()) return null
  try {
    const parsed = JSON.parse(raw) as Partial<TurnUsage>
    if (!parsed || typeof parsed !== 'object') return null
    return parsed as TurnUsage
  } catch {
    return null
  }
}

export function completeTurnMessages(
  current: readonly EphemeralMessage[],
  result: EphemeralTurnResult,
): EphemeralMessage[] {
  const appended = result.assistantMessage
    ? [result.userMessage, result.assistantMessage]
    : [result.userMessage]
  return mergeEphemeralMessages(current, appended)
}

export function buildDisplayMessages(
  roomId: string,
  persisted: readonly EphemeralMessage[],
  pending: PendingEphemeralTurn | undefined,
): DisplayEphemeralMessage[] {
  if (!pending || !pending.text.trim()) return [...persisted]
  const alreadyPersisted =
    pending.persistedUserMessageId !== null &&
    persisted.some((msg) => msg.id === pending.persistedUserMessageId)
  if (alreadyPersisted) return [...persisted]
  // Se a lista recarregou do banco antes do evento chegar, o pedido já está nela; com o turno em andamento, pode haver
  // mensagens mais novas depois dele.
  const candidates = pending.phase === 'responding' ? persisted : persisted.slice(-1)
  if (candidates.some((msg) => msg.fromAgent === 'user' && msg.text.trim() === pending.text.trim())) {
    return [...persisted]
  }
  const optimistic: DisplayEphemeralMessage = {
    id: pending.tempId,
    roomId,
    fromAgent: 'user',
    toAgent: pending.targetAgentName,
    text: pending.text,
    activity: null,
    usage: null,
    createdAt: pending.createdAt,
    pending: pending.phase === 'sending',
  }
  return [...persisted, optimistic]
}
