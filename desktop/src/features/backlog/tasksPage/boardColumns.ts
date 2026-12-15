import { DEFAULT_COLUMN, type BacklogColumn, type BacklogItem, type KanbanStage } from '../backlogTypes'

export const DONE_COLUMN: BacklogColumn = 'Done'

const STAGE_COLUMN: Record<KanbanStage, BacklogColumn> = {
  ready: 'Ready',
  progress: 'In progress',
  review: 'In review',
  done: 'Done',
}

// Cards antigos só têm `stage`; os novos já trazem a coluna.
export function columnOf(item: BacklogItem): BacklogColumn {
  return item.column ?? (item.stage ? STAGE_COLUMN[item.stage] : DEFAULT_COLUMN)
}

export function isCompactColumn(column: BacklogColumn): boolean {
  return column === DEFAULT_COLUMN || column === DONE_COLUMN
}
