import { ref } from 'vue'
import { defineStore } from 'pinia'

export type GlobalCatalogKind = 'flow' | 'agent' | 'role'

interface GlobalCatalogState {
  flows: string[]
  agents: string[]
  roles: string[]
}

const STORAGE_KEY = 'vokia.globalCatalog.v1'

function loadState(): GlobalCatalogState {
  if (typeof localStorage === 'undefined') return { flows: [], agents: [], roles: [] }
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return { flows: [], agents: [], roles: [] }
    const parsed = JSON.parse(raw)
    return {
      flows: Array.isArray(parsed?.flows) ? parsed.flows.filter((x: unknown): x is string => typeof x === 'string') : [],
      agents: Array.isArray(parsed?.agents) ? parsed.agents.filter((x: unknown): x is string => typeof x === 'string') : [],
      roles: Array.isArray(parsed?.roles) ? parsed.roles.filter((x: unknown): x is string => typeof x === 'string') : [],
    }
  } catch {
    return { flows: [], agents: [], roles: [] }
  }
}

function saveState(state: GlobalCatalogState): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
  } catch {
    // Ignora falha de quota/storage privado.
  }
}

function keyOf(projectId: number | null | undefined, id: string): string {
  return `${projectId ?? 'global'}:${id}`
}

export const useGlobalCatalog = defineStore('globalCatalog', () => {
  const state = ref<GlobalCatalogState>(loadState())

  function listOf(kind: GlobalCatalogKind): string[] {
    if (kind === 'flow') return state.value.flows
    if (kind === 'agent') return state.value.agents
    return state.value.roles
  }

  function isGlobal(kind: GlobalCatalogKind, projectId: number | null | undefined, id: string): boolean {
    const key = keyOf(projectId, id)
    return listOf(kind).includes(key) || listOf(kind).includes(id)
  }

  function setGlobal(kind: GlobalCatalogKind, projectId: number | null | undefined, id: string, enabled: boolean): void {
    const key = keyOf(projectId, id)
    const current = new Set(listOf(kind))
    if (enabled) {
      current.add(key)
    } else {
      current.delete(key)
      current.delete(id)
    }
    const nextList = Array.from(current)
    state.value = {
      ...state.value,
      [kind === 'flow' ? 'flows' : kind === 'agent' ? 'agents' : 'roles']: nextList,
    }
    saveState(state.value)
  }

  return { state, isGlobal, setGlobal }
})
