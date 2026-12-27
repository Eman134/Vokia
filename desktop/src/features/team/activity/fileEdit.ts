import type { ToolActivity, ToolChange } from '../events'

const MINUS = '−'

export interface FileEdit {
  path: string
  added?: number
  removed?: number
  changes: ToolChange[]
}

// Só a edição concluída tem contagem.
export function fileEditOf(tool: ToolActivity): FileEdit {
  const counted = tool.status === 'ok'
  return {
    path: tool.target,
    added: counted ? tool.added : undefined,
    removed: counted ? tool.removed : undefined,
    changes: tool.change ? [tool.change] : [],
  }
}

function sum(first: number | undefined, second: number | undefined): number | undefined {
  return first === undefined && second === undefined ? undefined : (first ?? 0) + (second ?? 0)
}

export function joinFileEdits(first: FileEdit, second: FileEdit): FileEdit {
  return {
    path: first.path,
    added: sum(first.added, second.added),
    removed: sum(first.removed, second.removed),
    changes: [...first.changes, ...second.changes],
  }
}

export function fileEditCounts(edit: FileEdit): string | undefined {
  return edit.added === undefined || edit.removed === undefined ? undefined : `+${edit.added} ${MINUS}${edit.removed}`
}
