import { ref } from 'vue'
import { useMoments } from '../../balloon/useMoments'
import { fetchBacklog } from '../backlogApi'
import { DEFAULT_COLUMN, type BacklogColumn, type BacklogItem } from '../backlogTypes'
import type { BacklogState } from './backlogState'

interface ItemQueue {
  tail: Promise<void>
  generation: number
}

export const DONE_COLUMN: BacklogColumn = 'Done'

// Leitura do banco e escrita serializada por item: as duas precisam se coordenar para um snapshot não apagar escrita pendente.
export function createBacklogSync(state: BacklogState) {
  const loading = ref(false)
  const loadError = ref<string | null>(null)
  const queues = new Map<string, ItemQueue>()
  let loadSeq = 0

  function celebrateNewlyDone(previous: BacklogItem[], next: BacklogItem[]): void {
    const previousColumns = new Map(previous.map((item) => [item.id, item.column ?? DEFAULT_COLUMN]))
    const moments = useMoments()
    for (const item of next) {
      const before = previousColumns.get(item.id)
      if (before !== undefined && before !== DONE_COLUMN && (item.column ?? DEFAULT_COLUMN) === DONE_COLUMN) {
        moments.celebrateTask(item.id, item.title)
      }
    }
  }

  async function applySnapshot(projectId: number, seq: number): Promise<boolean> {
    try {
      const snapshot = await fetchBacklog(projectId)
      if (seq !== loadSeq) return false
      const previous = state.loadedProjectId.value === projectId ? state.items.value : null
      state.items.value = snapshot.items
      state.planEntries.value = snapshot.plans
      state.sprints.value = snapshot.sprints ?? []
      state.loadedProjectId.value = projectId
      loadError.value = null
      if (previous !== null) celebrateNewlyDone(previous, snapshot.items)
      return true
    } catch (error) {
      if (seq === loadSeq) {
        loadError.value = error instanceof Error ? error.message : String(error)
        state.reportError(error)
      }
      return false
    } finally {
      if (seq === loadSeq) loading.value = false
    }
  }

  // Resposta de uma carga antiga (outro projeto ou carga mais nova) é descartada.
  async function load(projectId: number): Promise<boolean> {
    const seq = (loadSeq += 1)
    state.clearLoaded()
    loadError.value = null
    loading.value = true
    return applySnapshot(projectId, seq)
  }

  function clear(): void {
    loadSeq += 1
    state.clearLoaded()
    loading.value = false
    loadError.value = null
  }

  // Sem zerar a lista: planos em geração de outros itens continuam, porque o plan store preserva os que aguardam resposta.
  async function reloadAfterFailure(projectId: number): Promise<void> {
    if (state.loadedProjectId.value !== projectId) return
    await applySnapshot(projectId, (loadSeq += 1))
  }

  const AGENT_RELOAD_DEBOUNCE_MS = 180
  let agentReloadTimer: ReturnType<typeof setTimeout> | null = null
  let pendingAgentReloadProject: number | null = null
  let reloadWaiters: (() => void)[] = []

  // O agente gravou no banco por fora das filas: coalescer rajadas e esperar escritas pendentes evita reloads redundantes.
  // Quem espera só segue com o quadro já recarregado.
  function reloadAfterAgentChange(projectId: number): Promise<void> {
    pendingAgentReloadProject = projectId
    if (agentReloadTimer !== null) clearTimeout(agentReloadTimer)
    agentReloadTimer = setTimeout(() => void runAgentReload(), AGENT_RELOAD_DEBOUNCE_MS)
    return new Promise((resolve) => reloadWaiters.push(resolve))
  }

  async function runAgentReload(): Promise<void> {
    const target = pendingAgentReloadProject
    const waiters = reloadWaiters
    agentReloadTimer = null
    pendingAgentReloadProject = null
    reloadWaiters = []
    while (queues.size > 0) await Promise.all([...queues.values()].map((queue) => queue.tail))
    if (target !== null) await reloadAfterFailure(target)
    waiters.forEach((resolve) => resolve())
  }

  // Gravações do mesmo item rodam em ordem. Uma falha descarta as que ainda não foram enviadas (geração antiga)
  // e recarrega do banco; o conteúdo é lido no envio, então nada reaplica a mudança que falhou.
  function enqueue(itemId: string, write: (projectId: number) => Promise<void>): void {
    const projectId = state.loadedProjectId.value
    if (projectId === null) return
    const queue = queues.get(itemId) ?? { tail: Promise.resolve(), generation: 0 }
    queues.set(itemId, queue)
    const generation = queue.generation
    const run = queue.tail.then(async () => {
      if (queue.generation !== generation) return
      try {
        await write(projectId)
      } catch (error) {
        queue.generation += 1
        state.reportError(error)
        await reloadAfterFailure(projectId)
      }
    })
    queue.tail = run
    void run.then(() => {
      if (queue.tail === run) queues.delete(itemId)
    })
  }

  return { loading, loadError, load, clear, reloadAfterAgentChange, enqueue }
}

export type BacklogSync = ReturnType<typeof createBacklogSync>
