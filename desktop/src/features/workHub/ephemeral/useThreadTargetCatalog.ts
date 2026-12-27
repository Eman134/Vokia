import { computed, ref } from 'vue'
import { useGlobalCatalog } from '../../orchestration/useGlobalCatalog'
import { listProjectsCatalogSummary, type AgentCatalogItem, type ProjectCatalogSummary } from '../../portability/portabilityApi'
import { useProjects } from '../../projects/useProjects'
import { buildCollapsedModelSections, providerSourceFromStatus, type CollapsedModelItem } from '../../providers/providerModelCatalog'
import { useProviders } from '../../providers/useProviders'
import type { ReasoningEffort } from '../../team/teamApi'
import type { EphemeralMember } from './ephemeralApi'

export interface ThreadTeamOption {
  key: string
  projectId: number
  projectName: string
  name: string
  members: EphemeralMember[]
  agentCount: number
}

export interface ThreadAgentOption {
  key: string
  projectId: number
  projectName: string
  agent: AgentCatalogItem
  member: EphemeralMember
}

export interface ThreadProviderGroup {
  id: string
  label: string
  models: CollapsedModelItem[]
}

export interface ThreadModelSelection {
  kind: 'team' | 'agent' | 'model'
  providerId: string | null
  model: string | null
  effort: ReasoningEffort | null
  members: EphemeralMember[]
  label: string
}

const FALLBACK_PROVIDERS: Array<{ id: string; label: string; models: string[] }> = [
  { id: 'claude', label: 'Claude', models: ['claude-sonnet-4-5', 'claude-opus-4-5', 'claude-haiku-4-5'] },
  { id: 'codex', label: 'Codex', models: ['gpt-5', 'gpt-5-codex', 'o3'] },
  { id: 'antigravity', label: 'Antigravity', models: ['gemini-2.5-pro', 'gemini-2.5-flash'] },
  { id: 'gemini', label: 'Gemini', models: ['gemini-2.5-pro', 'gemini-2.5-flash'] },
  { id: 'opencode', label: 'OpenCode', models: [] },
]

function fallbackCollapsedModels(
  providerId: string,
  providerLabel: string,
  modelIds: string[],
  activeProviderId: string | null,
  activeModel: string | null,
): CollapsedModelItem[] {
  return modelIds.map((id) => ({
    providerId,
    providerLabel,
    baseModelId: id,
    displayName: id,
    installed: true,
    selectable: true,
    isFree: false,
    tierLabels: [],
    supportedEfforts: providerId === 'claude' || providerId === 'codex' ? ['low', 'medium', 'high', 'xhigh', 'max'] : [],
    defaultEffort: 'medium',
    tierEffort: null,
    variantModelByEffort: {},
    subGroup: null,
    limitBadge: null,
    isActive: activeProviderId === providerId && activeModel === id,
  }))
}

export function useThreadTargetCatalog(projectIdSource?: () => number | null | undefined) {
  const providersStore = useProviders()
  const projects = useProjects()
  const globalCatalog = useGlobalCatalog()
  const catalogs = ref<ProjectCatalogSummary[]>([])
  const loading = ref(false)
  let loadedOnce = false

  const activeProjectId = computed<number | null>(() => {
    const explicit = projectIdSource?.()
    return explicit !== undefined ? explicit : (projects.selected?.id ?? null)
  })

  async function ensureLoaded(force = false): Promise<void> {
    if (loadedOnce && !force) return
    loading.value = true
    try {
      const tasks: Promise<unknown>[] = [
        listProjectsCatalogSummary()
          .then((res) => { catalogs.value = res })
          .catch(() => { if (!loadedOnce) catalogs.value = [] }),
      ]
      if (providersStore.providers.length === 0) {
        tasks.push(providersStore.load().catch(() => undefined))
      }
      await Promise.all(tasks)
      loadedOnce = true
    } finally {
      loading.value = false
    }
  }

  const teams = computed<ThreadTeamOption[]>(() => {
    const projectId = activeProjectId.value
    const out: ThreadTeamOption[] = []
    for (const catalog of catalogs.value) {
      if (catalog.agents.length === 0) continue
      const isCurrentProject = projectId === null || catalog.projectId === projectId
      const allMembers: EphemeralMember[] = catalog.agents.map((a) => ({
        projectId: catalog.projectId,
        agentId: a.id,
        agentName: a.name,
        avatar: a.avatar,
      }))
      if (catalog.flows.length > 0) {
        for (const flow of catalog.flows) {
          const isGlobal = globalCatalog.isGlobal('flow', catalog.projectId, flow.id)
          if (!isCurrentProject && !isGlobal) continue
          out.push({
            key: `flow:${catalog.projectId}:${flow.id}`,
            projectId: catalog.projectId,
            projectName: isGlobal ? 'Global' : catalog.projectName,
            name: flow.name,
            members: allMembers.slice(0, Math.max(flow.agentCount || allMembers.length, 1)),
            agentCount: flow.agentCount || allMembers.length,
          })
        }
      } else if (isCurrentProject) {
        out.push({
          key: `project-team:${catalog.projectId}`,
          projectId: catalog.projectId,
          projectName: catalog.projectName,
          name: `Flow ${catalog.projectName}`,
          members: allMembers,
          agentCount: allMembers.length,
        })
      }
    }
    return out
  })

  const agents = computed<ThreadAgentOption[]>(() => {
    const projectId = activeProjectId.value
    const out: ThreadAgentOption[] = []
    let hasEmber = false
    for (const catalog of catalogs.value) {
      const isCurrentProject = projectId === null || catalog.projectId === projectId
      for (const agent of catalog.agents) {
        const isGlobal = globalCatalog.isGlobal('agent', catalog.projectId, agent.id)
        if (!isCurrentProject && !isGlobal) continue
        if (agent.id === 'ember') hasEmber = true
        out.push({
          key: `agent:${catalog.projectId}:${agent.id}`,
          projectId: catalog.projectId,
          projectName: isGlobal ? 'Global' : catalog.projectName,
          agent,
          member: {
            projectId: catalog.projectId,
            agentId: agent.id,
            agentName: agent.name,
            avatar: agent.avatar,
          },
        })
      }
    }
    if (!hasEmber) {
      out.unshift({
        key: 'agent:global:ember',
        projectId: 0,
        projectName: 'Global',
        agent: {
          id: 'ember',
          name: 'Ember',
          role: 'Tech Lead',
          avatar: 'ember',
          cli: 'claude',
          model: '',
          effort: 'medium',
          extraInstructions: '',
          isBuiltin: true,
        } as unknown as AgentCatalogItem,
        member: {
          projectId: null,
          agentId: 'ember',
          agentName: 'Ember',
          avatar: 'ember',
        },
      })
    }
    return out
  })

  function buildProviderGroups(activeProviderId: string | null, activeModel: string | null): ThreadProviderGroup[] {
    if (providersStore.providers.length > 0) {
      const nowMs = Date.now()
      return [...providersStore.providers]
        .sort((a, b) => (a.displayOrder ?? 1000) - (b.displayOrder ?? 1000) || a.label.localeCompare(b.label))
        .map((p) => {
          const source = providerSourceFromStatus(p)
          const sections = buildCollapsedModelSections({
            provider: source,
            activeProviderId,
            activeModelId: activeModel,
            searchQuery: '',
            nowMs,
          })
          return {
            id: p.id,
            label: p.label,
            models: sections.flatMap((s) => s.models),
          }
        })
    }
    return FALLBACK_PROVIDERS.map((fp) => ({
      id: fp.id,
      label: fp.label,
      models: fallbackCollapsedModels(fp.id, fp.label, fp.models, activeProviderId, activeModel),
    }))
  }

  return {
    catalogs,
    loading,
    teams,
    agents,
    ensureLoaded,
    buildProviderGroups,
  }
}
