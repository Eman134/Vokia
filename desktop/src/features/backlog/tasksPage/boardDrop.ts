import { i18n } from '../../../i18n'
import { useFeed } from '../../team/useFeed'
import { READY_COLUMN, type BacklogColumn, type BacklogItem } from '../backlogTypes'
import { effectivePlanState } from '../cardAction'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { useRunItem } from '../useRunItem'
import { columnOf } from './boardColumns'

export interface DropTarget {
  column: BacklogColumn
  index: number | null
}

export interface DropContext {
  hasActiveFilters: boolean
  columnOrder: (column: BacklogColumn) => string[]
  resetSort: (column: BacklogColumn) => void
}

export function canDropOnColumn(item: BacklogItem, target: BacklogColumn): { allowed: boolean; reason?: string } {
  if (columnOf(item) === target || !item.error) return { allowed: true }
  return { allowed: false, reason: i18n.global.t('backlog.page.errorCardLocked') }
}

function reorderWithin(item: BacklogItem, target: DropTarget, context: DropContext): void {
  if (context.hasActiveFilters) {
    useFeed().notify(i18n.global.t('backlog.page.clearFiltersToReorder'))
    return
  }
  const current = context.columnOrder(target.column)
  const reordered = current.filter((id) => id !== item.id)
  const insertAt = target.index === null ? reordered.length : Math.max(0, Math.min(target.index, reordered.length))
  reordered.splice(insertAt, 0, item.id)
  if (reordered.every((id, i) => id === current[i])) return
  context.resetSort(target.column)
  useBacklog().reorderColumn(target.column, reordered)
}

// Mover entre colunas também mexe no ciclo de vida: cancela a triagem em curso, para a execução,
// aceita a proposta ao entrar em Ready/In progress e dispara a execução quando possível.
async function moveAcross(item: BacklogItem, target: BacklogColumn): Promise<void> {
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const runItem = useRunItem()
  const state = effectivePlanState(itemPlan.stateFor(item), item)
  if (state === 'triagem' || state === 'gerando') itemPlan.cancel(item.id)

  if (columnOf(item) === 'In progress' || runItem.isRunning(item.id)) {
    await runItem.stop(item.id)
    backlog.moveTo(item.id, target)
    return
  }
  if (target === 'In progress') {
    if (state === 'proposto') itemPlan.accept(item.id)
    if (runItem.canRun(item.id) && !runItem.hasPendingDecision(item.id)) void runItem.run(item.id)
    else backlog.moveTo(item.id, target)
    return
  }
  if (target === READY_COLUMN && state === 'proposto') {
    itemPlan.accept(item.id)
    return
  }
  backlog.moveTo(item.id, target)
}

export async function applyDrop(item: BacklogItem, target: DropTarget, context: DropContext): Promise<void> {
  if (columnOf(item) === target.column) {
    reorderWithin(item, target, context)
    return
  }
  const check = canDropOnColumn(item, target.column)
  if (!check.allowed) {
    if (check.reason) useFeed().notify(check.reason)
    return
  }
  await moveAcross(item, target.column)
}
