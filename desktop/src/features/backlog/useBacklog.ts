import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { currentLocale } from '../../i18n'
import { onEvent } from '../team/eventRegistry'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import { useNavigation } from '../../shell/useNavigation'
import { useMoments } from '../balloon/useMoments'
import type { VokiaMessage } from '../team/events'
import {
  archiveBacklogItem,
  closeSprint as closeSprintApi,
  createBacklogItem,
  createRequestFromProposal,
  createSprint as createSprintApi,
  deleteBacklogItem,
  deleteSprint as deleteSprintApi,
  fetchBacklog,
  moveBacklogItem,
  reorderBacklogColumn,
  saveBacklogItem,
  saveItemPlan,
  setItemSprint as setItemSprintApi,
  setItemEffort as setItemEffortApi,
  setItemExecutionStyle as setItemExecutionStyleApi,
  updateSprint as updateSprintApi,
  type ItemPlanEntry,
  type ItemPlanInput,
} from './backlogApi'
import { NEW_REQUEST_NO_PROJECT_NOTICE } from './tasksPageCopy'
import { setItemWorkspaceMode as setItemWorkspaceModeApi, type CardWorkspaceInput } from './cardWorkspaceApi'
import {
  DEFAULT_COLUMN,
  MOVABLE_COLUMNS,
  ORIGIN_USER,
  type BacklogColumn,
  type BacklogItem,
  type NewRequestDraft,
  type Sprint,
  type SprintDraft,
  type SprintPatch,
  type TaskExecutionStyle,
  type WorkspaceMode,
  type TriageQuestion,
} from './backlogTypes'
import { normalizeTag } from './tags'

interface ItemQueue {
  tail: Promise<void>
  generation: number
}

// moveTo recusa In progress e In review (MOVABLE_COLUMNS); só a execução move o card para elas.
const RUN_COLUMNS = ['Ready', 'In progress', 'In review'] as const
export type RunColumn = (typeof RUN_COLUMNS)[number]

export const useBacklog = defineStore('backlog', () => {
  const items = ref<BacklogItem[]>([])
  const planEntries = ref<ItemPlanEntry[]>([])
  const sprints = ref<Sprint[]>([])
  const openId = ref<string | null>(null)
  const loadedProjectId = ref<number | null>(null)
  const loading = ref(false)
  const loadError = ref<string | null>(null)
  const requestDraft = ref<NewRequestDraft | null>(null)
  const openInTasksAfterCreate = ref(false)
  const creating = ref(false)
  const createdProposals = ref<string[]>([])
  const feed = useFeed()
  const navigation = useNavigation()
  const projects = useProjects()
  const queues = new Map<string, ItemQueue>()
  let loadSeq = 0

  const openItem = computed(() => items.value.find((item) => item.id === openId.value) ?? null)
  const activeSprint = computed(() => sprints.value.find((sprint) => sprint.status === 'ativa') ?? null)
  const triagingIds = computed<ReadonlySet<string>>(
    () =>
      new Set(
        items.value
          .filter(
            (item) =>
              (item.column ?? DEFAULT_COLUMN) === DEFAULT_COLUMN &&
              (item.triageStep !== undefined ||
                item.state === 'gerando' ||
                item.state === 'proposto'),
          )
          .map((item) => item.id),
      ),
  )

  function find(id: string): BacklogItem | undefined {
    return items.value.find((item) => item.id === id)
  }

  // Item com erro de leitura é mostrado, mas não abre nem muda: o banco guarda dado que o app não consegue ler.
  function editable(id: string): BacklogItem | undefined {
    const item = find(id)
    return item?.error ? undefined : item
  }

  function open(id: string): void {
    if (editable(id)) openId.value = id
  }

  function close(): void {
    openId.value = null
  }

  function reportError(error: unknown): void {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  }

  function sprintById(id: string | null | undefined): Sprint | undefined {
    if (!id) return undefined
    return sprints.value.find((sprint) => sprint.id === id)
  }

  function clearLoaded(): void {
    items.value = []
    planEntries.value = []
    sprints.value = []
    loadedProjectId.value = null
    openId.value = null
  }

  function startRequest(prefill?: Partial<NewRequestDraft>, options?: { openInTasks?: boolean }): void {
    if (!projects.selected) {
      feed.notify(NEW_REQUEST_NO_PROJECT_NOTICE)
      return
    }
    openInTasksAfterCreate.value = Boolean(options?.openInTasks)
    requestDraft.value = { title: '', description: '', origin: ORIGIN_USER, links: [], ...prefill }
  }

  function discardRequest(): void {
    requestDraft.value = null
    openInTasksAfterCreate.value = false
  }

  function cancelRequest(): void {
    if (!creating.value) discardRequest()
  }

  async function submitRequest(options?: { openThread?: boolean; workspace?: CardWorkspaceInput }): Promise<boolean> {
    const draft = requestDraft.value
    const projectId = projects.selected?.id
    const title = draft?.title.trim()
    if (!draft || projectId === undefined || !title || creating.value) return false
    creating.value = true
    try {
      const shouldOpenInTasks = openInTasksAfterCreate.value
      const created = await createBacklogItem(projectId, {
        title,
        description: draft.description.trim() || undefined,
        origin: draft.origin,
        links: draft.links,
      }, options?.workspace)
      if (requestDraft.value === draft) discardRequest()
      if (loadedProjectId.value === projectId) items.value = [...items.value, created]
      if (shouldOpenInTasks) {
        navigation.goTo('backlog')
        open(created.id)
      } else if (options?.openThread) {
        feed.showScreen({ kind: 'thread', itemId: created.id })
      }
      return true
    } catch (error) {
      reportError(error)
      return false
    } finally {
      creating.value = false
    }
  }

  function proposalKey(message: VokiaMessage): string {
    return `${message.time}:${message.from}`
  }

  function proposalCreated(message: VokiaMessage): boolean {
    return createdProposals.value.includes(proposalKey(message))
  }

  // A marca só vale nesta sessão; depois de reabrir o app, a recusa de título repetido do banco segura o duplicado.
  async function createFromProposal(message: VokiaMessage): Promise<void> {
    const proposal = message.requestProposal
    const projectId = message.projectId
    if (!proposal || projectId === null || message.from === 'user' || proposalCreated(message)) return
    try {
      await createRequestFromProposal(projectId, message.from, proposal)
    } catch (error) {
      feed.notify(String(error))
      return
    }
    createdProposals.value = [...createdProposals.value, proposalKey(message)]
    await reloadAfterAgentChange(projectId)
  }

  function clear(): void {
    discardRequest()
    loadSeq += 1
    clearLoaded()
    loading.value = false
    loadError.value = null
  }

  // Resposta de uma carga antiga (outro projeto ou carga mais nova) é descartada.
  async function load(projectId: number): Promise<boolean> {
    const seq = (loadSeq += 1)
    clearLoaded()
    loadError.value = null
    loading.value = true
    return applySnapshot(projectId, seq)
  }

  async function applySnapshot(projectId: number, seq: number): Promise<boolean> {
    try {
      const snapshot = await fetchBacklog(projectId)
      if (seq !== loadSeq) return false
      const wasSameProject = loadedProjectId.value === projectId
      const previousColumns = wasSameProject
        ? new Map(items.value.map((item) => [item.id, item.column ?? DEFAULT_COLUMN]))
        : null
      items.value = snapshot.items
      planEntries.value = snapshot.plans
      sprints.value = snapshot.sprints ?? []
      loadedProjectId.value = projectId
      loadError.value = null
      if (previousColumns !== null) {
        const moments = useMoments()
        for (const item of snapshot.items) {
          const prev = previousColumns.get(item.id)
          if (prev !== undefined && prev !== 'Done' && (item.column ?? DEFAULT_COLUMN) === 'Done') {
            moments.celebrateTask(item.id, item.title)
          }
        }
      }
      return true
    } catch (error) {
      if (seq === loadSeq) {
        loadError.value = error instanceof Error ? error.message : String(error)
        reportError(error)
      }
      return false
    } finally {
      if (seq === loadSeq) loading.value = false
    }
  }

  // Sem zerar a lista: planos em geração de outros itens continuam, porque o plan store preserva os que aguardam resposta.
  async function reloadAfterFailure(projectId: number): Promise<void> {
    if (loadedProjectId.value !== projectId) return
    await applySnapshot(projectId, (loadSeq += 1))
  }

  // O agente gravou no banco por fora das filas: esperar as escritas pendentes evita que o snapshot as sobrescreva.
  async function reloadAfterAgentChange(projectId: number): Promise<void> {
    while (queues.size > 0) await Promise.all([...queues.values()].map((queue) => queue.tail))
    await reloadAfterFailure(projectId)
  }

  // Gravações do mesmo item rodam em ordem. Uma falha descarta as que ainda não foram enviadas (geração antiga)
  // e recarrega do banco; o conteúdo é lido no envio, então nada reaplica a mudança que falhou.
  function enqueue(itemId: string, write: (projectId: number) => Promise<void>): void {
    const projectId = loadedProjectId.value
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
        reportError(error)
        await reloadAfterFailure(projectId)
      }
    })
    queue.tail = run
    void run.then(() => {
      if (queue.tail === run) queues.delete(itemId)
    })
  }

  function saveItem(itemId: string): void {
    enqueue(itemId, async (projectId) => {
      const item = editable(itemId)
      if (item) await saveBacklogItem(projectId, JSON.parse(JSON.stringify(item)))
    })
  }

  function savePlan(itemId: string, plan: ItemPlanInput): void {
    enqueue(itemId, (projectId) => saveItemPlan(projectId, itemId, plan))
  }

  // Tira o item da tela na hora; se a escrita falhar, a recarga do banco o devolve com o erro no feed.
  function dropItem(id: string): void {
    items.value = items.value.filter((item) => item.id !== id)
  }

  function archive(id: string): void {
    if (!editable(id)) return
    dropItem(id)
    enqueue(id, (projectId) => archiveBacklogItem(projectId, id))
  }

  function remove(id: string, cascade = false): void {
    if (!editable(id)) return
    dropItem(id)
    enqueue(id, (projectId) => deleteBacklogItem(projectId, id, cascade))
  }

  function moveTo(id: string, column: BacklogColumn): void {
    const item = editable(id)
    if (!item || !MOVABLE_COLUMNS.includes(column) || column === (item.column ?? DEFAULT_COLUMN)) return
    const previous = item.column ?? DEFAULT_COLUMN
    item.column = column
    if (column === 'Done' && previous !== 'Done') {
      item.closedAt ??= Date.now()
      useMoments().celebrateTask(item.id, item.title)
    } else if (column !== 'Done' && previous === 'Done') {
      item.closedAt = null
    }
    enqueue(id, (projectId) => moveBacklogItem(projectId, id, column))
  }

  function reorderColumn(column: BacklogColumn, orderedIds: string[]): void {
    const projectId = loadedProjectId.value
    if (projectId === null || orderedIds.length === 0) return
    const orderMap = new Map(orderedIds.map((id, index) => [id, index]))
    const reordered: BacklogItem[] = []
    const slots: number[] = []
    items.value.forEach((item, index) => {
      if (orderMap.has(item.id)) {
        slots.push(index)
        reordered.push(item)
      }
    })
    reordered.sort((a, b) => (orderMap.get(a.id) ?? 0) - (orderMap.get(b.id) ?? 0))
    const next = [...items.value]
    slots.forEach((slotIndex, i) => {
      next[slotIndex] = reordered[i]!
    })
    items.value = next
    void reorderBacklogColumn(projectId, column, orderedIds).catch(reportError)
  }

  function addActivity(id: string, text: string): void {
    const item = editable(id)
    if (!item) return
    item.activity = [
      ...(item.activity ?? []),
      { id: crypto.randomUUID(), text, at: new Date().toLocaleString(currentLocale()) },
    ]
    saveItem(id)
  }

  function setRunColumn(id: string, column: RunColumn, note: string): void {
    const item = editable(id)
    if (!item) return
    item.column = column
    addActivity(id, note)
  }

  function setPlanNote(id: string, note: string): void {
    const item = editable(id)
    const next = note.trim() || undefined
    if (!item || item.planNote === next) return
    item.planNote = next
    saveItem(id)
  }

  function assignOwner(id: string, agent: string): void {
    const item = editable(id)
    if (!item || item.who === agent) return
    item.who = agent
    saveItem(id)
  }

  function addTags(id: string, raws: string[]): void {
    const item = editable(id)
    if (!item) return
    const fresh = [...new Set(raws.map(normalizeTag).filter((tag): tag is string => tag !== null && !item.tags.includes(tag)))]
    if (fresh.length === 0) return
    item.tags = [...item.tags, ...fresh]
    saveItem(id)
  }

  function removeTag(id: string, tag: string): void {
    const item = editable(id)
    if (!item || !item.tags.includes(tag)) return
    item.tags = item.tags.filter((current) => current !== tag)
    saveItem(id)
  }

  function answer(itemId: string, questionId: string, option: string): void {
    const question = editable(itemId)?.questions?.find((current) => current.id === questionId)
    if (!question) return
    question.selected = option
    saveItem(itemId)
  }

  function addQuestion(itemId: string, question: TriageQuestion): void {
    const item = editable(itemId)
    if (!item) return
    item.questions = [...(item.questions ?? []), question]
    saveItem(itemId)
  }

  function clearAnswer(itemId: string, questionId: string): void {
    const question = editable(itemId)?.questions?.find((current) => current.id === questionId)
    if (!question || question.selected === undefined) return
    delete question.selected
    saveItem(itemId)
  }

  function removeQuestions(itemId: string, ids: string[]): void {
    const item = editable(itemId)
    if (!item?.questions || ids.length === 0) return
    item.questions = item.questions.filter((question) => !ids.includes(question.id))
    saveItem(itemId)
  }

  function toggleCriterion(itemId: string, criterionId: string): void {
    const criterion = editable(itemId)?.criteria?.find((current) => current.id === criterionId)
    if (!criterion) return
    criterion.done = !criterion.done
    saveItem(itemId)
  }

  async function createSprint(draft: SprintDraft): Promise<Sprint | null> {
    const projectId = loadedProjectId.value
    if (projectId === null) return null
    try {
      const created = await createSprintApi(projectId, draft)
      await reloadAfterAgentChange(projectId)
      return created
    } catch (error) {
      reportError(error)
      return null
    }
  }

  async function updateSprint(id: string, patch: SprintPatch): Promise<Sprint | null> {
    const projectId = loadedProjectId.value
    if (projectId === null) return null
    try {
      const updated = await updateSprintApi(projectId, id, patch)
      await reloadAfterAgentChange(projectId)
      return updated
    } catch (error) {
      reportError(error)
      return null
    }
  }

  async function closeSprint(id: string, movePendingToSprintId?: string | null): Promise<Sprint | null> {
    const projectId = loadedProjectId.value
    if (projectId === null) return null
    try {
      const closed = await closeSprintApi(projectId, id, movePendingToSprintId)
      await reloadAfterAgentChange(projectId)
      return closed
    } catch (error) {
      reportError(error)
      return null
    }
  }

  async function deleteSprint(id: string): Promise<boolean> {
    const projectId = loadedProjectId.value
    if (projectId === null) return false
    try {
      await deleteSprintApi(projectId, id)
      await reloadAfterAgentChange(projectId)
      return true
    } catch (error) {
      reportError(error)
      return false
    }
  }

  async function setItemSprint(itemId: string, sprintId: string | null): Promise<boolean> {
    const projectId = loadedProjectId.value
    const item = editable(itemId)
    if (projectId === null || !item) return false
    const previous = item.sprintId ?? null
    if (previous === sprintId) return true
    item.sprintId = sprintId
    try {
      await setItemSprintApi(projectId, itemId, sprintId)
      await reloadAfterAgentChange(projectId)
      return true
    } catch (error) {
      item.sprintId = previous
      reportError(error)
      return false
    }
  }

  async function setItemEffort(itemId: string, effort: number | null): Promise<boolean> {
    const projectId = loadedProjectId.value
    const item = editable(itemId)
    if (projectId === null || !item) return false
    const previous = item.effort ?? null
    if (previous === effort) return true
    item.effort = effort
    try {
      await setItemEffortApi(projectId, itemId, effort)
      await reloadAfterAgentChange(projectId)
      return true
    } catch (error) {
      item.effort = previous
      reportError(error)
      return false
    }
  }

  async function setItemExecutionStyle(itemId: string, executionStyle: TaskExecutionStyle | null): Promise<boolean> {
    const projectId = loadedProjectId.value
    const item = editable(itemId)
    if (projectId === null || !item) return false
    const previous = item.executionStyle ?? null
    if (previous === executionStyle) return true
    item.executionStyle = executionStyle
    try {
      await setItemExecutionStyleApi(projectId, itemId, executionStyle)
      await reloadAfterAgentChange(projectId)
      return true
    } catch (error) {
      item.executionStyle = previous
      reportError(error)
      return false
    }
  }

  async function setItemWorkspaceMode(itemId: string, mode: WorkspaceMode): Promise<boolean> {
    const projectId = loadedProjectId.value
    const item = editable(itemId)
    if (projectId === null || !item) return false
    const previous = item.workspaceMode ?? null
    const next = mode === 'auto' ? null : mode
    if (previous === next) return true
    item.workspaceMode = next
    try {
      await setItemWorkspaceModeApi(projectId, itemId, mode)
      return true
    } catch (error) {
      item.workspaceMode = previous
      reportError(error)
      return false
    }
  }

  // Carrega no próprio store: a linha "Iniciou tarefa" do chat precisa dos títulos sem abrir a página Backlog.
  watch(
    () => projects.selected?.id,
    (projectId) => {
      if (projectId === undefined) {
        clear()
        return
      }
      void load(projectId)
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
    requestDraft,
    creating,
    loading,
    loadError,
    sprintById,
    open,
    close,
    clear,
    load,
    reloadAfterAgentChange,
    startRequest,
    cancelRequest,
    discardRequest,
    submitRequest,
    createFromProposal,
    proposalCreated,
    moveTo,
    reorderColumn,
    archive,
    remove,
    setPlanNote,
    assignOwner,
    addTags,
    removeTag,
    addActivity,
    setRunColumn,
    answer,
    addQuestion,
    clearAnswer,
    removeQuestions,
    toggleCriterion,
    savePlan,
    createSprint,
    updateSprint,
    closeSprint,
    deleteSprint,
    setItemSprint,
    setItemEffort,
    setItemExecutionStyle,
    setItemWorkspaceMode,
  }
})

export function registerBacklogEvents(): void {
  onEvent('backlog-changed', (event) => void useBacklog().reloadAfterAgentChange(event.projectId))
}
