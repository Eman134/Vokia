import { currentLocale, i18n } from '../../../i18n'
import { useMoments } from '../../balloon/useMoments'
import { useFeed } from '../../team/useFeed'
import {
  archiveBacklogItem,
  deleteBacklogItem,
  duplicateBacklogItem,
  moveBacklogItem,
  reorderBacklogColumn,
  saveBacklogItem,
  saveItemPlan,
  type ItemPlanInput,
} from '../backlogApi'
import { DEFAULT_COLUMN, MOVABLE_COLUMNS, type BacklogColumn, type BacklogItem, type TriageQuestion } from '../backlogTypes'
import { normalizeTag } from '../tags'
import type { BacklogState } from './backlogState'
import { DONE_COLUMN, type BacklogSync } from './backlogSync'

// moveTo recusa In progress e In review (MOVABLE_COLUMNS); só a execução move o card para elas.
const RUN_COLUMNS = ['Ready', 'In progress', 'In review'] as const
export type RunColumn = (typeof RUN_COLUMNS)[number]

const snapshot = (item: BacklogItem): BacklogItem => JSON.parse(JSON.stringify(item))

// Edições locais do card: mudam o item na hora e enfileiram a gravação dele.
export function createItemEdits(state: BacklogState, sync: BacklogSync) {
  // Aplica a mudança só em item editável e grava apenas se ela disser que mudou algo.
  function edit(itemId: string, change: (item: BacklogItem) => boolean): void {
    const item = state.editable(itemId)
    if (!item) return
    const base = snapshot(item)
    if (!change(item)) return
    const edited = snapshot(item)
    sync.enqueue(itemId, (projectId) => saveBacklogItem(projectId, base, edited))
  }

  function question(item: BacklogItem, questionId: string): TriageQuestion | undefined {
    return item.questions?.find((current) => current.id === questionId)
  }

  function savePlan(itemId: string, plan: ItemPlanInput): void {
    sync.enqueue(itemId, (projectId) => saveItemPlan(projectId, itemId, plan))
  }

  // Tira o item da tela na hora; se a escrita falhar, a recarga do banco o devolve com o erro no feed.
  function dropAndWrite(id: string, write: (projectId: number) => Promise<void>): void {
    if (!state.editable(id)) return
    state.items.value = state.items.value.filter((item) => item.id !== id)
    sync.enqueue(id, write)
  }

  function archive(id: string): void {
    dropAndWrite(id, (projectId) => archiveBacklogItem(projectId, id))
  }

  // A cópia chega pelo evento backlog-changed que o backend emite; a tela não a inventa antes.
  function duplicate(id: string): void {
    if (!state.editable(id)) return
    sync.enqueue(id, async (projectId) => {
      const copy = await duplicateBacklogItem(projectId, id)
      useFeed().notify(i18n.global.t('backlog.modal.duplicated', { title: copy.title }))
    })
  }

  function remove(id: string, cascade = false): void {
    dropAndWrite(id, (projectId) => deleteBacklogItem(projectId, id, cascade))
  }

  function moveTo(id: string, column: BacklogColumn): void {
    const item = state.editable(id)
    if (!item || !MOVABLE_COLUMNS.includes(column) || column === (item.column ?? DEFAULT_COLUMN)) return
    const previous = item.column ?? DEFAULT_COLUMN
    item.column = column
    if (column === DONE_COLUMN && previous !== DONE_COLUMN) {
      item.closedAt ??= Date.now()
      useMoments().celebrateTask(item.id, item.title)
    } else if (column !== DONE_COLUMN && previous === DONE_COLUMN) {
      item.closedAt = null
    }
    sync.enqueue(id, (projectId) => moveBacklogItem(projectId, id, column))
  }

  // Reordena só as posições ocupadas pelos ids da coluna, preservando onde ficam os itens das outras colunas.
  function reorderColumn(column: BacklogColumn, orderedIds: string[]): void {
    const projectId = state.loadedProjectId.value
    if (projectId === null || orderedIds.length === 0) return
    const order = new Map(orderedIds.map((id, index) => [id, index]))
    const slots: number[] = []
    const moved: BacklogItem[] = []
    state.items.value.forEach((item, index) => {
      if (!order.has(item.id)) return
      slots.push(index)
      moved.push(item)
    })
    moved.sort((a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0))
    const next = [...state.items.value]
    slots.forEach((slot, position) => {
      next[slot] = moved[position]!
    })
    state.items.value = next
    void reorderBacklogColumn(projectId, column, orderedIds).catch(state.reportError)
  }

  function addActivity(id: string, text: string): void {
    edit(id, (item) => {
      item.activity = [...(item.activity ?? []), { id: crypto.randomUUID(), text, at: new Date().toLocaleString(currentLocale()) }]
      return true
    })
  }

  function setRunColumn(id: string, column: RunColumn, note: string): void {
    const item = state.editable(id)
    if (!item) return
    item.column = column
    sync.enqueue(id, (projectId) => moveBacklogItem(projectId, id, column))
    addActivity(id, note)
  }

  function setPlanNote(id: string, note: string): void {
    const next = note.trim() || undefined
    edit(id, (item) => {
      if (item.planNote === next) return false
      item.planNote = next
      return true
    })
  }

  function assignOwner(id: string, agent: string): void {
    edit(id, (item) => {
      if (item.who === agent) return false
      item.who = agent
      return true
    })
  }

  function addTags(id: string, raws: string[]): void {
    edit(id, (item) => {
      const fresh = [...new Set(raws.map(normalizeTag).filter((tag): tag is string => tag !== null && !item.tags.includes(tag)))]
      if (fresh.length === 0) return false
      item.tags = [...item.tags, ...fresh]
      return true
    })
  }

  function removeTag(id: string, tag: string): void {
    edit(id, (item) => {
      if (!item.tags.includes(tag)) return false
      item.tags = item.tags.filter((current) => current !== tag)
      return true
    })
  }

  function answer(itemId: string, questionId: string, option: string): void {
    edit(itemId, (item) => {
      const target = question(item, questionId)
      if (!target) return false
      target.selected = option
      return true
    })
  }

  function addQuestion(itemId: string, added: TriageQuestion): void {
    edit(itemId, (item) => {
      item.questions = [...(item.questions ?? []), added]
      return true
    })
  }

  function clearAnswer(itemId: string, questionId: string): void {
    edit(itemId, (item) => {
      const target = question(item, questionId)
      if (target?.selected === undefined) return false
      delete target.selected
      return true
    })
  }

  function removeQuestions(itemId: string, ids: string[]): void {
    edit(itemId, (item) => {
      if (!item.questions || ids.length === 0) return false
      item.questions = item.questions.filter((current) => !ids.includes(current.id))
      return true
    })
  }

  function toggleCriterion(itemId: string, criterionId: string): void {
    edit(itemId, (item) => {
      const criterion = item.criteria?.find((current) => current.id === criterionId)
      if (!criterion) return false
      criterion.done = !criterion.done
      return true
    })
  }

  return {
    savePlan,
    archive,
    duplicate,
    remove,
    moveTo,
    reorderColumn,
    addActivity,
    setRunColumn,
    setPlanNote,
    assignOwner,
    addTags,
    removeTag,
    answer,
    addQuestion,
    clearAnswer,
    removeQuestions,
    toggleCriterion,
  }
}
