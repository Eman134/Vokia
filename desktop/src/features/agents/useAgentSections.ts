import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { computed, onScopeDispose, ref } from 'vue'
import { defineStore } from 'pinia'
import {
  hasUserSections,
  isPinnedAgent,
  makeSectionId,
  normalizeSectionName,
  readStoredSections,
  sanitizeSectionsState,
  VOKIA_SECTION_ID,
  writeStoredSections,
  type AgentSection,
  type AgentSectionsState,
} from './agentSections'

export const useAgentSections = defineStore('agentSections', () => {
  const state = ref<AgentSectionsState>(readStoredSections())

  const sections = computed<readonly AgentSection[]>(() => state.value.sections)
  const assignments = computed<Readonly<Record<string, string>>>(() => state.value.assignments)

  function applyLocal(next: AgentSectionsState): void {
    state.value = next
    writeStoredSections(next)
  }

  function commit(next: AgentSectionsState): void {
    applyLocal(next)
    void invoke<AgentSectionsState>('save_agent_sections', { state: next }).catch((error) => {
      console.warn('[agentSections] failed to sync to backend:', error)
    })
  }

  async function syncFromBackend(): Promise<void> {
    try {
      const remote = sanitizeSectionsState(await invoke<AgentSectionsState>('get_agent_sections'))
      const remoteNeverSaved = !remote.defaultSeeded && !hasUserSections(remote)
      if (remoteNeverSaved && hasUserSections(state.value)) {
        await invoke<AgentSectionsState>('save_agent_sections', { state: state.value })
        return
      }
      applyLocal(remote)
    } catch {
      // Ignora em ambiente sem Tauri (ex.: testes unitários).
    }
  }

  let disposed = false
  let unlisten: UnlistenFn | null = null

  void syncFromBackend()
  void listen<AgentSectionsState>('agent-sections-changed', (event) => {
    applyLocal(sanitizeSectionsState(event.payload))
  })
    .then((stop) => {
      if (disposed) stop()
      else unlisten = stop
    })
    .catch(() => {})

  onScopeDispose(() => {
    disposed = true
    unlisten?.()
    unlisten = null
  })

  function createSection(rawName: string): AgentSection | null {
    const name = normalizeSectionName(rawName)
    if (!name) return null
    const existingIds = new Set(state.value.sections.map((section) => section.id))
    const created: AgentSection = {
      id: makeSectionId(name, existingIds),
      name,
      collapsed: false,
    }
    commit({
      ...state.value,
      sections: [...state.value.sections, created],
    })
    return created
  }

  function renameSection(id: string, rawName: string): boolean {
    const name = normalizeSectionName(rawName)
    if (!name || id === VOKIA_SECTION_ID) return false
    let changed = false
    const nextSections = state.value.sections.map((section) => {
      if (section.id !== id) return section
      if (section.name === name) return section
      changed = true
      return { ...section, name }
    })
    if (!changed) return false
    commit({ ...state.value, sections: nextSections })
    return true
  }

  function deleteSection(id: string): void {
    if (id === VOKIA_SECTION_ID) return
    const nextSections = state.value.sections.filter((section) => section.id !== id)
    if (nextSections.length === state.value.sections.length) return
    const nextAssignments: Record<string, string> = {}
    for (const [agentId, sectionId] of Object.entries(state.value.assignments)) {
      if (sectionId !== id) nextAssignments[agentId] = sectionId
    }
    commit({
      ...state.value,
      sections: nextSections,
      assignments: nextAssignments,
    })
  }

  function moveSection(id: string, direction: -1 | 1): void {
    const index = state.value.sections.findIndex((section) => section.id === id)
    const target = index + direction
    if (index === -1 || target < 0 || target >= state.value.sections.length) return
    const nextSections = [...state.value.sections]
    const [moved] = nextSections.splice(index, 1)
    nextSections.splice(target, 0, moved!)
    commit({ ...state.value, sections: nextSections })
  }

  function toggleCollapsed(id: string | null): void {
    if (id === null) {
      commit({
        ...state.value,
        uncategorizedCollapsed: !state.value.uncategorizedCollapsed,
      })
      return
    }
    const nextSections = state.value.sections.map((section) =>
      section.id === id ? { ...section, collapsed: !section.collapsed } : section,
    )
    commit({ ...state.value, sections: nextSections })
  }

  function assignAgent(agentId: string, sectionId: string | null): void {
    if (isPinnedAgent(agentId)) return
    const nextAssignments = { ...state.value.assignments }
    if (sectionId === null || !state.value.sections.some((section) => section.id === sectionId)) {
      if (!(agentId in nextAssignments)) return
      delete nextAssignments[agentId]
    } else {
      if (nextAssignments[agentId] === sectionId) return
      nextAssignments[agentId] = sectionId
    }
    commit({ ...state.value, assignments: nextAssignments })
  }

  function sectionOf(agentId: string): string | null {
    return state.value.assignments[agentId] ?? null
  }

  return {
    state,
    sections,
    assignments,
    createSection,
    renameSection,
    deleteSection,
    moveSection,
    toggleCollapsed,
    assignAgent,
    sectionOf,
  }
})
