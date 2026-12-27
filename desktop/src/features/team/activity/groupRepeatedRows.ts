import type { ActivityRowModel } from './activityRowModel'
import { fileEditCounts, joinFileEdits } from './fileEdit'

// Edições se juntam pelo arquivo; o resto, só linhas simples, sem conteúdo próprio que o contador esconderia.
function groupVerbKey(row: ActivityRowModel): string | undefined {
  if (row.edit) return JSON.stringify(['file', row.edit.path, row.failed])
  if (row.items !== undefined) return undefined
  return JSON.stringify([row.groupKey ?? row.verb, Boolean(row.failed)])
}

function rowDetailLabel(row: ActivityRowModel): string {
  return row.command || row.chip?.title || row.chip?.label || row.text || row.verb
}

// A segunda ocorrência transforma a linha em lista: o detalhe individual sai e vira item.
function mergeInto(last: ActivityRowModel, row: ActivityRowModel, lastSingleDetail: string | undefined): void {
  last.verb = row.verb
  if (last.edit && row.edit) {
    last.edit = joinFileEdits(last.edit, row.edit)
    last.meta = fileEditCounts(last.edit)
    last.count = (last.count ?? 1) + 1
    return
  }
  const detail = rowDetailLabel(row)
  if (last.items) {
    last.items.push(detail)
    last.count = last.items.length
    return
  }
  if (lastSingleDetail !== undefined && lastSingleDetail === detail) {
    last.count = (last.count ?? 1) + 1
    return
  }
  last.items = [lastSingleDetail ?? rowDetailLabel(last), detail]
  last.count = last.items.length
  delete last.chip
  delete last.text
  delete last.command
  delete last.meta
}

// Funde linhas consecutivas repetidas (mesmo verbo e status) em uma com contagem e lista expansível.
export function groupRepeatedRows(rows: readonly ActivityRowModel[]): ActivityRowModel[] {
  const grouped: ActivityRowModel[] = []
  let previousVerbKey: string | undefined
  let lastSingleDetail: string | undefined
  for (const row of rows) {
    const verbKey = groupVerbKey(row)
    const last = grouped[grouped.length - 1]
    if (verbKey !== undefined && verbKey === previousVerbKey && last) {
      mergeInto(last, row, lastSingleDetail)
    } else {
      grouped.push({ ...row })
      lastSingleDetail = verbKey !== undefined ? rowDetailLabel(row) : undefined
    }
    previousVerbKey = verbKey
  }
  return grouped
}
