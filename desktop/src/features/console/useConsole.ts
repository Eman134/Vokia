import { markRaw, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { Agent, ConsoleEntry, VokiaConsoleLine } from '../team/events'
import { projectAgentKey } from '../team/projectAgentKey'
import { useProjects } from '../projects/useProjects'
import { fetchAgentConsole } from './consoleApi'

export const CONSOLE_BUFFER_LINES = 500

export const useConsole = defineStore('console', () => {
  const entries = ref<Record<string, ConsoleEntry[]>>({})
  const loadErrors = ref<Record<Agent, string>>({})
  const projects = useProjects()

  function resetLoadErrors(): void {
    loadErrors.value = {}
  }

  watch(() => projects.selected?.id, resetLoadErrors)

  const pendingLines = new Map<string, ConsoleEntry[]>()
  let flushFrame: number | null = null

  function merge(key: string, incoming: readonly ConsoleEntry[]): void {
    if (incoming.length === 0) return
    const current = entries.value[key] ?? []
    const rawIncoming = incoming.map((entry) => markRaw(entry))
    // Caminho rápido para appends em ordem (caso comum durante streaming): evita Set e sort O(N log N).
    const lastSeq = current.length > 0 ? current[current.length - 1].seq : -1
    let inOrder = true
    let prev = lastSeq
    for (const entry of rawIncoming) {
      if (entry.seq <= prev) {
        inOrder = false
        break
      }
      prev = entry.seq
    }
    if (inOrder) {
      const next = [...current, ...rawIncoming]
      entries.value[key] = next.length > CONSOLE_BUFFER_LINES ? next.slice(-CONSOLE_BUFFER_LINES) : next
      return
    }
    const known = new Set(current.map((entry) => entry.seq))
    const merged = [...current, ...rawIncoming.filter((entry) => !known.has(entry.seq))]
    merged.sort((first, second) => first.seq - second.seq)
    entries.value[key] = merged.slice(-CONSOLE_BUFFER_LINES)
  }

  function flushPending(): void {
    flushFrame = null
    for (const [key, batch] of pendingLines) {
      merge(key, batch)
    }
    pendingLines.clear()
  }

  function apply(event: VokiaConsoleLine): void {
    const { seq, kind, text, time } = event
    const key = projectAgentKey(event.projectId, event.agent)
    const entry = markRaw({ seq, kind, text, time })
    if (typeof requestAnimationFrame === 'undefined') {
      merge(key, [entry])
      return
    }
    const list = pendingLines.get(key)
    if (list) {
      list.push(entry)
      // Com a janela escondida nenhum quadro roda para descarregar: guarda só o que o buffer mostraria na volta.
      if (list.length > CONSOLE_BUFFER_LINES * 2) list.splice(0, list.length - CONSOLE_BUFFER_LINES)
    } else pendingLines.set(key, [entry])
    if (flushFrame === null) {
      flushFrame = requestAnimationFrame(flushPending)
    }
  }

  function entriesOf(agent: Agent): ConsoleEntry[] {
    const project = projects.selected
    return project === null ? [] : (entries.value[projectAgentKey(project.id, agent)] ?? [])
  }

  async function load(agent: Agent): Promise<void> {
    delete loadErrors.value[agent]
    const project = projects.selected
    if (project === null) return
    try {
      merge(projectAgentKey(project.id, agent), await fetchAgentConsole(project.id, agent))
    } catch (error) {
      if (projects.selected?.id === project.id) {
        loadErrors.value[agent] = t('console.loadError', { error: String(error) })
      }
    }
  }

  function dismissError(agent: Agent): void {
    delete loadErrors.value[agent]
  }

  function forgetProject(projectId: number): void {
    const prefix = projectAgentKey(projectId, '')
    entries.value = Object.fromEntries(Object.entries(entries.value).filter(([key]) => !key.startsWith(prefix)))
  }

  function forgetAll(): void {
    entries.value = {}
    resetLoadErrors()
  }

  return {
    entries,
    loadErrors,
    apply,
    entriesOf,
    load,
    dismissError,
    forgetProject,
    forgetAll,
  }
})

export function registerConsoleEvents(): void {
  onEvent('console-line', (event) => useConsole().apply(event))
}
