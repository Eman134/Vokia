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
