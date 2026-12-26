import { ref } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../../i18n'
import { onEvent } from '../eventRegistry'
import { useFeed } from '../useFeed'
import {
  listTaskCards,
  NEEDS_USER_PHASES,
  pauseTaskRun,
  resumeTaskRun,
  setStageReviewGate,
  type TaskCardSnapshot,
} from './taskCardApi'

// Ids de card se repetem entre projetos: a chave inclui o projeto.
function keyOf(projectId: number, itemId: string): string {
  return `${projectId}:${itemId}`
}

export const useTaskCards = defineStore('taskCards', () => {
  const feed = useFeed()
  const cards = ref<Record<string, TaskCardSnapshot[]>>({})
  const busy = ref<Record<string, true>>({})

  function upsert(projectId: number, itemId: string, card: TaskCardSnapshot): void {
    const key = keyOf(projectId, itemId)
    const others = (cards.value[key] ?? []).filter((current) => current.execution.id !== card.execution.id)
    cards.value[key] = [...others, card].sort((a, b) => a.execution.id - b.execution.id)
  }

  async function load(projectId: number, itemId: string): Promise<void> {
    try {
      cards.value[keyOf(projectId, itemId)] = await listTaskCards(projectId, itemId)
    } catch (error) {
      feed.notify(t('taskCard.loadError', { error: String(error) }))
    }
  }

  // Limpar a conversa apaga os envios antigos: as threads já abertas buscam os cards de novo.
  async function reload(projectId: number): Promise<void> {
    const prefix = keyOf(projectId, '')
    const items = Object.keys(cards.value).filter((key) => key.startsWith(prefix)).map((key) => key.slice(prefix.length))
    await Promise.all(items.map((itemId) => load(projectId, itemId)))
  }

  function cardsOf(projectId: number | null, itemId: string): readonly TaskCardSnapshot[] {
    return projectId === null ? [] : (cards.value[keyOf(projectId, itemId)] ?? [])
  }

  function latestOf(projectId: number | null, itemId: string): TaskCardSnapshot | undefined {
    return cardsOf(projectId, itemId).at(-1)
  }

  function needsUser(projectId: number | null, itemId: string): boolean {
    const latest = latestOf(projectId, itemId)
    return latest !== undefined && NEEDS_USER_PHASES.has(latest.phase)
  }

  function isBusy(projectId: number, itemId: string): boolean {
    return busy.value[keyOf(projectId, itemId)] === true
  }

  async function guarded(projectId: number, itemId: string, action: () => Promise<unknown>): Promise<void> {
    const key = keyOf(projectId, itemId)
    if (busy.value[key]) return
    busy.value[key] = true
    try {
      await action()
    } catch (error) {
      feed.notify(t('taskCard.actionError', { error: String(error) }))
    } finally {
      delete busy.value[key]
    }
  }

  function pause(projectId: number, itemId: string): Promise<void> {
    return guarded(projectId, itemId, () => pauseTaskRun(projectId, itemId))
  }

  function resume(projectId: number, itemId: string): Promise<void> {
    return guarded(projectId, itemId, () => resumeTaskRun(projectId, itemId))
  }

  function setReviewGate(projectId: number, itemId: string, stageId: string, enabled: boolean): Promise<void> {
    return guarded(projectId, itemId, () => setStageReviewGate(projectId, stageId, enabled))
  }

  function reset(): void {
    cards.value = {}
  }

  return { cards, upsert, load, reload, cardsOf, latestOf, needsUser, isBusy, pause, resume, setReviewGate, reset }
})

export function registerTaskCardEvents(): void {
  onEvent('task-card-updated', (event) => useTaskCards().upsert(event.projectId, event.itemId, event.card))
}
