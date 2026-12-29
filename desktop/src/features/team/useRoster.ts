import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from './eventRegistry'
import { useProjects } from '../projects/useProjects'
import { knownProviderLabel } from '../providers/providerLabels'
import { useTemporaryOverrides } from '../providers/useTemporaryOverrides'
import { replicaOf } from './agentCopies'
import type { Agent } from './events'
import { projectAgentKey } from './projectAgentKey'
import {
  createAgent,
  deleteAgent,
  listAgents,
  setAgentInstructions,
  updateAgent,
  updateBuiltinLlm,
  type AgentDraft,
  type AgentProfile,
  type CliPreset,
  type LlmTarget,
  type ModelTier,
  type ReasoningEffort,
} from './teamApi'

export function normalizeName(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}

export const useRoster = defineStore('roster', () => {
  const agents = ref<AgentProfile[]>([])
  const presets = ref<CliPreset[]>([])

  async function load(): Promise<void> {
    const listing = await listAgents()
    agents.value = listing.agents
    presets.value = listing.presets
    void useTemporaryOverrides().load()
  }

  async function create(draft: AgentDraft): Promise<AgentProfile> {
    const profile = await createAgent(draft)
    agents.value = [...agents.value, profile]
    return profile
  }

  async function update(id: Agent, draft: AgentDraft): Promise<AgentProfile> {
    const profile = await updateAgent(id, draft)
    agents.value = agents.value.map((agent) => (agent.id === id ? profile : agent))
    return profile
  }

  async function updateBuiltin(id: Agent, params: {
    cli?: string | null
    modelTier?: ModelTier | null
    model?: string | null
    reasoningEffort?: ReasoningEffort | null
    fallback?: LlmTarget[] | null
    followDefaultLlm?: boolean | null
    economyModel?: LlmTarget | null
  }): Promise<AgentProfile> {
    const profile = await updateBuiltinLlm(id, params)
    agents.value = agents.value.map((agent) => (agent.id === profile.id ? profile : agent))
    return profile
  }

  async function setInstructions(id: Agent, text: string): Promise<AgentProfile> {
    const profile = await setAgentInstructions(id, text)
    agents.value = agents.value.map((agent) => (agent.id === id ? profile : agent))
    return profile
  }

  // Os cards do agente já foram para o Ember no banco; a recarga do backlog vem pelo evento backlog-changed.
  async function remove(id: Agent): Promise<void> {
    await deleteAgent(id)
    agents.value = agents.value.filter((agent) => agent.id !== id)
  }

  // Espelha AGENT_ID_RENAMES em src-tauri/src/agents/catalog.rs para nunca exibir ids legados crus na UI.
  const LEGACY_AGENT_ID_ALIASES: Readonly<Record<string, string>> = {
    iara: 'ember',
    davi: 'lumen',
    nina: 'flint',
    teo: 'vigil',
    rui: 'scout',
    axiom: 'argo',
    vexa: 'lumen',
    kairo: 'flint',
    sentry: 'vigil',
    oracle: 'scout',
  }

  function resolveAlias(id: string): string {
    const normalized = id.trim().toLowerCase()
    return LEGACY_AGENT_ID_ALIASES[normalized] ?? id
  }

  function profileOf(id: Agent): AgentProfile | undefined {
    const direct = agents.value.find((agent) => agent.id === id)
    if (direct) return direct
    const canonical = resolveAlias(id)
    return canonical !== id ? agents.value.find((agent) => agent.id === canonical) : undefined
  }

  // Thread sem agente: quem responde é o próprio provedor, e o id dele ocupa o lugar do id do agente.
  function directProviderOf(id: string): { id: string; label: string } | undefined {
    if (profileOf(id)) return undefined
    const key = id.trim().toLowerCase()
    const preset = presets.value.find((entry) => entry.id.toLowerCase() === key)
    const label = knownProviderLabel(key) ?? preset?.label
    return label ? { id: key, label } : undefined
  }

  // Réplica não está no elenco: o nome de exibição (ex.: "Davi 2") chega do backend pelo evento agent-named, isolado por projeto.
  const instanceNames = ref(new Map<string, string>())

  function nameInstance(id: Agent, name: string, projectId: number | null = useProjects().selected?.id ?? null): void {
    const key = projectId !== null ? projectAgentKey(projectId, id) : id
    instanceNames.value = new Map(instanceNames.value).set(key, name)
  }

  function nameOf(id: Agent, projectId: number | null = useProjects().selected?.id ?? null): string {
    const profile = profileOf(id)
    if (profile) return profile.name
    const named =
      (projectId !== null ? instanceNames.value.get(projectAgentKey(projectId, id)) : undefined) ??
      instanceNames.value.get(id)
    if (named) return named
    const provider = directProviderOf(id)
    if (provider) return provider.label
    const replica = replicaOf(id)
    if (replica) {
      const base = profileOf(replica.base)
      if (base) return `${base.name} ${replica.number}`
    }
    return id
  }

  function avatarOf(id: string): string {
    const profile = profileOf(id)
    if (profile) return profile.avatar
    const replica = replicaOf(id)
    if (replica) return profileOf(replica.base)?.avatar ?? replica.base.trim().toLowerCase()
    return id.trim().toLowerCase()
  }

  return {
    agents,
    presets,
    load,
    create,
    update,
    updateBuiltin,
    setInstructions,
    remove,
    profileOf,
    directProviderOf,
    nameOf,
    nameInstance,
    avatarOf,
  }
})

export function registerRosterEvents(): void {
  onEvent('agent-named', (event) => useRoster().nameInstance(event.agent, event.name, event.projectId))
}
