import type { ModelTier } from '../../team/teamApi'
import type { useRoster } from '../../team/useRoster'
import type { ProviderConfig } from '../providersApi'

type Roster = ReturnType<typeof useRoster>
type Agent = Roster['agents'][number]

// Só segue a troca quem usa este provedor (ou o padrão) numa faixa que mudou.
function nextModelFor(agent: Agent, draft: ProviderConfig, changed: readonly ModelTier[]): string | null {
  const tier = agent.modelTier
  if (!tier || !changed.includes(tier)) return null
  if (agent.cli !== draft.id && !agent.followDefaultLlm) return null
  return draft.tiers[tier]?.trim() || null
}

async function moveAgent(roster: Roster, agent: Agent, draft: ProviderConfig, model: string): Promise<void> {
  const tier = agent.modelTier!
  if (agent.builtin) {
    await roster.updateBuiltin(agent.id, {
      cli: draft.id,
      modelTier: tier,
      model,
      reasoningEffort: agent.reasoningEffort ?? null,
      fallback: agent.fallback,
      followDefaultLlm: agent.followDefaultLlm,
      economyModel: agent.economyModel ?? null,
    })
    return
  }
  await roster.update(agent.id, {
    name: agent.name,
    role: agent.role,
    avatar: agent.avatar,
    cli: draft.id,
    modelTier: tier,
    model,
    reasoningEffort: agent.reasoningEffort ?? null,
    command: agent.command,
    followDefaultLlm: agent.followDefaultLlm,
    fallback: agent.fallback,
    economyModel: agent.economyModel ?? null,
    title: agent.title ?? null,
    description: agent.description ?? null,
    chatColor: agent.chatColor ?? null,
    extraDirs: agent.extraDirs ?? [],
  })
}

export async function applyTiersToAgents(roster: Roster, draft: ProviderConfig, changed: readonly ModelTier[]): Promise<void> {
  for (const agent of roster.agents) {
    const model = nextModelFor(agent, draft, changed)
    if (model) await moveAgent(roster, agent, draft, model)
  }
}
