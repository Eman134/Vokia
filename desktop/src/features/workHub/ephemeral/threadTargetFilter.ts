import type { ReasoningEffort } from '../../team/teamApi'
import type { EphemeralMember } from './ephemeralApi'
import type { RecentTargetEntry } from './recentTargets'
import type {
  ThreadAgentOption,
  ThreadProviderGroup,
  ThreadTeamOption,
} from './useThreadTargetCatalog'

export const MAX_DEFAULT_MODELS = 6

export function effortTargetKey(source: 'recent' | 'provider', providerId: string, modelId: string): string {
  return `${source}:${providerId}:${modelId}`
}

export function recentEffortKey(entry: RecentTargetEntry): string {
  return effortTargetKey('recent', entry.providerId ?? '', entry.model ?? '')
}

export function buildModelEffortsMap(
  groups: readonly ThreadProviderGroup[],
): Map<string, readonly ReasoningEffort[]> {
  const map = new Map<string, readonly ReasoningEffort[]>()
  for (const group of groups) {
    for (const model of group.models) {
      map.set(`${group.id}:${model.baseModelId}`, model.supportedEfforts)
    }
  }
  return map
}

export function resolveEffectiveEffort(
  levels: readonly ReasoningEffort[],
  selectedEffort: ReasoningEffort,
  preferred?: ReasoningEffort | null,
): ReasoningEffort {
  if (preferred && levels.includes(preferred)) return preferred
  if (levels.includes(selectedEffort)) return selectedEffort
  if (levels.includes('medium')) return 'medium'
  return levels[0] ?? selectedEffort
}

export function filterTeamsByQuery(
  teams: readonly ThreadTeamOption[],
  query: string,
): readonly ThreadTeamOption[] {
  if (!query) return teams
  return teams.filter(
    (team) =>
      team.name.toLowerCase().includes(query) ||
      team.projectName.toLowerCase().includes(query) ||
      team.members.some((m) => (m.agentName ?? m.agentId).toLowerCase().includes(query)),
  )
}

export function filterAgentsByQuery(
  agents: readonly ThreadAgentOption[],
  query: string,
): readonly ThreadAgentOption[] {
  if (!query) return agents
  return agents.filter(
    (agent) =>
      agent.agent.name.toLowerCase().includes(query) ||
      agent.agent.role.toLowerCase().includes(query) ||
      agent.projectName.toLowerCase().includes(query),
  )
}

export function filterProviderGroups(
  groups: readonly ThreadProviderGroup[],
  activeRail: string,
  query: string,
): ThreadProviderGroup[] {
  const source = activeRail === 'all' ? groups : groups.filter((g) => g.id === activeRail)
  return source
    .map((group) => {
      const models = query
        ? group.models.filter(
            (m) =>
              m.baseModelId.toLowerCase().includes(query) ||
              m.displayName.toLowerCase().includes(query) ||
              group.label.toLowerCase().includes(query),
          )
        : group.models
      return { ...group, models }
    })
    .filter((group) => group.models.length > 0 || activeRail === group.id)
}

export function membersMatchTeam(
  currentMembers: readonly EphemeralMember[],
  teamMembers: readonly EphemeralMember[],
): boolean {
  if (currentMembers.length < 2 || currentMembers.length !== teamMembers.length) return false
  const currentIds = new Set(currentMembers.map((m) => `${m.projectId}:${m.agentId}`))
  return teamMembers.every((m) => currentIds.has(`${m.projectId}:${m.agentId}`))
}
