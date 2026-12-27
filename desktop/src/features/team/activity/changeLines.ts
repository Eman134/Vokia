import type { WorkspaceDiffLine } from '../../workspaceTree/workspaceTreeApi'
import type { ToolChange } from '../events'

const TRAILING_LINE_BREAK = /\r?\n$/
const LINE_BREAK = /\r?\n/

function snippetLines(text: string, kind: 'add' | 'del'): WorkspaceDiffLine[] {
  if (text === '') return []
  return text
    .replace(TRAILING_LINE_BREAK, '')
    .split(LINE_BREAK)
    .map((line) => ({ kind, text: line, oldLine: null, newLine: null }))
}

// Sem o diff do resultado (ferramenta rodando ou histórico antigo), o trecho antigo e o novo viram linhas sem número.
export function changeLines(change: ToolChange): WorkspaceDiffLine[] {
  if (change.lines?.length) return change.lines
  return [...snippetLines(change.removed ?? '', 'del'), ...snippetLines(change.added, 'add')]
}
