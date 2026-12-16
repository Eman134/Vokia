import type { AgentProfile } from '../../team/teamApi'

export type DomainFilter = 'all' | 'core' | 'eng' | 'content' | 'custom'
type AgentDomain = Exclude<DomainFilter, 'all'>

const ENG_AGENT_IDS = new Set(['kairo', 'sentry', 'oracle', 'vexa', 'gitta', 'vigil'])
const CONTENT_AGENT_IDS = new Set([
  'marco', 'lira', 'kael', 'sonar', 'pauta', 'fato', 'frame', 'motion', 'ritmo', 'legenda', 'copy', 'qa', 'vertex',
])

export const DOMAIN_FILTERS: readonly { id: DomainFilter; labelKey: string }[] = [
  { id: 'all', labelKey: 'agents.panel.filterAll' },
  { id: 'core', labelKey: 'agents.panel.filterCore' },
  { id: 'eng', labelKey: 'agents.panel.filterEng' },
  { id: 'content', labelKey: 'agents.panel.filterContent' },
  { id: 'custom', labelKey: 'agents.panel.filterCustom' },
]

// Agente próprio é sempre "custom"; os embutidos se dividem pelo time a que pertencem, com núcleo como padrão.
export function agentDomainOf(agent: AgentProfile): AgentDomain {
  if (!agent.builtin) return 'custom'
  if (ENG_AGENT_IDS.has(agent.id)) return 'eng'
  if (CONTENT_AGENT_IDS.has(agent.id)) return 'content'
  return 'core'
}

export function countByDomain(agents: readonly AgentProfile[]): Record<DomainFilter, number> {
  const counts: Record<DomainFilter, number> = { all: agents.length, core: 0, eng: 0, content: 0, custom: 0 }
  for (const agent of agents) counts[agentDomainOf(agent)] += 1
  return counts
}

export function matchesDomain(agent: AgentProfile, filter: DomainFilter): boolean {
  return filter === 'all' || agentDomainOf(agent) === filter
}
