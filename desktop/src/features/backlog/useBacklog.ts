import { computed, watch } from 'vue'
import { defineStore } from 'pinia'
import { useProjects } from '../projects/useProjects'
import { onEvent } from '../team/eventRegistry'
import { DEFAULT_COLUMN, type Sprint } from './backlogTypes'
import { createBacklogState } from './store/backlogState'
import { createBacklogSync } from './store/backlogSync'
import { createItemEdits } from './store/itemEdits'
import { createRequestDraft } from './store/requestDraft'
import { createSprintActions } from './store/sprintActions'

export type { RunColumn } from './store/itemEdits'

const ACTIVE_SPRINT_STATUS = 'ativa'

export const useBacklog = defineStore('backlog', () => {
  const projects = useProjects()
  const state = createBacklogState()
  const sync = createBacklogSync(state)
  const { items, planEntries, sprints, openId, loadedProjectId } = state

  function open(id: string): void {
    if (state.editable(id)) openId.value = id
  }

  function close(): void {
    openId.value = null
  }

  const request = createRequestDraft(state, sync, open)

  const openItem = computed(() => items.value.find((item) => item.id === openId.value) ?? null)
  const activeSprint = computed(() => sprints.value.find((sprint) => sprint.status === ACTIVE_SPRINT_STATUS) ?? null)
  // Card ainda no Backlog que está em triagem: perguntas abertas ou proposta sendo gerada/revisada.
  const triagingIds = computed<ReadonlySet<string>>(
    () =>
      new Set(
        items.value
          .filter(
            (item) =>
              (item.column ?? DEFAULT_COLUMN) === DEFAULT_COLUMN &&
              (item.triageStep !== undefined || item.state === 'gerando' || item.state === 'proposto'),
          )
          .map((item) => item.id),
      ),
  )

  function sprintById(id: string | null | undefined): Sprint | undefined {
    return id ? sprints.value.find((sprint) => sprint.id === id) : undefined
  }

  function clear(): void {
    request.discard()
    sync.clear()
  }

  // Carrega no próprio store: a linha "Iniciou tarefa" do chat precisa dos títulos sem abrir a página Backlog.
  watch(
    () => projects.selected?.id,
    (projectId) => {
      if (projectId === undefined) clear()
      else void sync.load(projectId)
    },
    { immediate: true },
  )

  return {
    items,
    planEntries,
    sprints,
    activeSprint,
    loadedProjectId,
    openId,
    openItem,
    triagingIds,
    requestDraft: request.draft,
    creating: request.creating,
    loading: sync.loading,
    loadError: sync.loadError,
    sprintById,
    open,
    close,
    clear,
    load: sync.load,
    reloadAfterAgentChange: sync.reloadAfterAgentChange,
    startRequest: request.start,
    cancelRequest: request.cancel,
    discardRequest: request.discard,
    submitRequest: request.submit,
    createFromProposal: request.createFromProposal,
    proposalCreated: request.proposalCreated,
    ...createItemEdits(state, sync),
    ...createSprintActions(state, sync),
  }
})

export function registerBacklogEvents(): void {
  onEvent('backlog-changed', (event) => void useBacklog().reloadAfterAgentChange(event.projectId))
}
