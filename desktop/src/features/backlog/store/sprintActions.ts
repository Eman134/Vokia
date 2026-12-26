import {
  closeSprint as closeSprintApi,
  createSprint as createSprintApi,
  deleteSprint as deleteSprintApi,
  setItemEffort as setItemEffortApi,
  setItemExecutionStyle as setItemExecutionStyleApi,
  setItemSprint as setItemSprintApi,
  updateSprint as updateSprintApi,
} from '../backlogApi'
import type { BacklogItem, Sprint, SprintDraft, SprintPatch, TaskExecutionStyle, WorkspaceMode } from '../backlogTypes'
import { setItemWorkspaceMode as setItemWorkspaceModeApi } from '../cardWorkspaceApi'
import type { BacklogState } from './backlogState'
import type { BacklogSync } from './backlogSync'

type OptimisticField = 'sprintId' | 'effort' | 'executionStyle' | 'workspaceMode'

interface OptimisticChange<K extends OptimisticField> {
  itemId: string
  field: K
  next: NonNullable<BacklogItem[K]> | null
  persist: (projectId: number) => Promise<unknown>
  // O backend reescreve outras partes do backlog (ordem do sprint, contagens): só então é preciso recarregar.
  reload: boolean
}

// Sprints e campos do card gravados por comando próprio, fora da fila de gravação do item.
export function createSprintActions(state: BacklogState, sync: BacklogSync) {
  // Executa o comando no projeto carregado e recarrega; a falha vai para o feed e devolve `fallback`.
  async function withReload<T>(call: (projectId: number) => Promise<T>, fallback: T): Promise<T> {
    const projectId = state.loadedProjectId.value
    if (projectId === null) return fallback
    try {
      const result = await call(projectId)
      await sync.reloadAfterAgentChange(projectId)
      return result
    } catch (error) {
      state.reportError(error)
      return fallback
    }
  }

  // Mostra o valor novo na hora e volta ao anterior se o comando falhar.
  async function setOptimistic<K extends OptimisticField>(change: OptimisticChange<K>): Promise<boolean> {
    const projectId = state.loadedProjectId.value
    const item = state.editable(change.itemId)
    if (projectId === null || !item) return false
    const previous = (item[change.field] ?? null) as OptimisticChange<K>['next']
    if (previous === change.next) return true
    item[change.field] = change.next as BacklogItem[K]
    try {
      await change.persist(projectId)
      if (change.reload) await sync.reloadAfterAgentChange(projectId)
      return true
    } catch (error) {
      item[change.field] = previous as BacklogItem[K]
      state.reportError(error)
      return false
    }
  }

  return {
    createSprint: (draft: SprintDraft): Promise<Sprint | null> =>
      withReload(async (projectId) => {
        if (draft.status === 'ativa') {
          const currentActive = state.sprints.value.find((sprint) => sprint.status === 'ativa')
          if (currentActive) {
            await updateSprintApi(projectId, currentActive.id, { status: 'planejada' })
          }
        }
        return createSprintApi(projectId, draft)
      }, null),
    updateSprint: (id: string, patch: SprintPatch): Promise<Sprint | null> =>
      withReload((projectId) => updateSprintApi(projectId, id, patch), null),
    activateSprint: (id: string): Promise<Sprint | null> =>
      withReload(async (projectId) => {
        const currentActive = state.sprints.value.find((sprint) => sprint.status === 'ativa' && sprint.id !== id)
        if (currentActive) {
          await updateSprintApi(projectId, currentActive.id, { status: 'planejada' })
        }
        return updateSprintApi(projectId, id, { status: 'ativa' })
      }, null),
    closeSprint: (id: string, movePendingToSprintId?: string | null): Promise<Sprint | null> =>
      withReload((projectId) => closeSprintApi(projectId, id, movePendingToSprintId), null),
    deleteSprint: (id: string): Promise<boolean> =>
      withReload(async (projectId) => {
        await deleteSprintApi(projectId, id)
        return true
      }, false),
    setItemSprint: (itemId: string, sprintId: string | null) =>
      setOptimistic({ itemId, field: 'sprintId', next: sprintId, reload: true, persist: (projectId) => setItemSprintApi(projectId, itemId, sprintId) }),
    setItemsSprint: (itemIds: readonly string[], sprintId: string | null): Promise<boolean> =>
      withReload(async (projectId) => {
        for (const itemId of itemIds) {
          await setItemSprintApi(projectId, itemId, sprintId)
        }
        return true
      }, false),
    setItemEffort: (itemId: string, effort: number | null) =>
      setOptimistic({ itemId, field: 'effort', next: effort, reload: true, persist: (projectId) => setItemEffortApi(projectId, itemId, effort) }),
    setItemExecutionStyle: (itemId: string, executionStyle: TaskExecutionStyle | null) =>
      setOptimistic({
        itemId,
        field: 'executionStyle',
        next: executionStyle,
        reload: true,
        persist: (projectId) => setItemExecutionStyleApi(projectId, itemId, executionStyle),
      }),
    // `auto` é gravado como ausência de modo: o card segue a regra do projeto.
    setItemWorkspaceMode: (itemId: string, mode: WorkspaceMode) =>
      setOptimistic({
        itemId,
        field: 'workspaceMode',
        next: mode === 'auto' ? null : mode,
        reload: false,
        persist: (projectId) => setItemWorkspaceModeApi(projectId, itemId, mode),
      }),
  }
}
