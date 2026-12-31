import { resolveAgentVisualState, VISUAL_STATE_PRECEDENCE, type AgentVisualState } from './agentVisualState'
import type { AgentProfile } from './teamApi'

export interface ActiveTurn {
  key: string
  kind: 'project' | 'ephemeral'
  agentId: string
  agentName: string
  projectId: number | null
  itemId: string | null
  channelId: number | null
  roomId: string | null
  stepLabel: string | null
  state: 'sending' | 'thinking' | 'waiting'
  visualState?: AgentVisualState
}

export function visualOfTurn(turn: ActiveTurn): AgentVisualState {
  return turn.visualState ?? resolveAgentVisualState({ state: turn.state, agentName: turn.agentName })
}

export function pickPrimaryTurn(turns: readonly ActiveTurn[]): ActiveTurn | null {
  let winner: ActiveTurn | null = null
  let winnerRank = VISUAL_STATE_PRECEDENCE.length + 1
  for (const turn of turns) {
    const rank = turn.visualState ? VISUAL_STATE_PRECEDENCE.indexOf(turn.visualState.kind) : VISUAL_STATE_PRECEDENCE.length
    if (rank >= 0 && rank < winnerRank) {
      winner = turn
      winnerRank = rank
    }
  }
  return winner
}

// Um turno por agente, preferindo o que está trabalhando. Quem só espera vem primeiro, para ficar por baixo na pilha.
export function turnsByAgent(turns: readonly ActiveTurn[]): ActiveTurn[] {
  const byAgent = new Map<string, ActiveTurn>()
  for (const turn of turns) {
    const current = byAgent.get(turn.agentId)
    if (!current || (current.state === 'waiting' && turn.state !== 'waiting')) byAgent.set(turn.agentId, turn)
  }
  return [...byAgent.values()].sort((a, b) => Number(a.state !== 'waiting') - Number(b.state !== 'waiting'))
}

export function dedupeActiveAgents(
  turns: readonly ActiveTurn[],
  profileOf: (agentId: string) => AgentProfile | undefined,
): AgentProfile[] {
  const out: AgentProfile[] = []
  const seen = new Set<string>()
  for (const turn of turns) {
    if (seen.has(turn.agentId)) continue
    seen.add(turn.agentId)
    out.push(
      profileOf(turn.agentId) ??
        ({
          id: turn.agentId,
          name: turn.agentName || turn.agentId,
        } as AgentProfile),
    )
  }
  return out
}

export function pickPrimaryStepLabel(turns: readonly ActiveTurn[]): string | undefined {
  const activeStep = turns
    .filter((turn) => turn.state === 'thinking' || turn.state === 'sending')
    .map((turn) => turn.stepLabel?.trim())
    .find((label): label is string => Boolean(label))
  if (activeStep) return activeStep
  return turns
    .map((turn) => turn.stepLabel?.trim())
    .find((label): label is string => Boolean(label))
}
