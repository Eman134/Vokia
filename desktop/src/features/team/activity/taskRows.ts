import { t } from '../../../i18n'
import type { ToolActivity, ToolDetail, VokiaTurnContinuation } from '../events'
import { plainChip, ROW_ICON, type ActivityRowModel, type CardTitleOf } from './activityRowModel'

type TaskUpdatedDetail = Extract<ToolDetail, { kind: 'updated' }>
type StartedDetail = Extract<ToolDetail, { kind: 'started' }>

const TASK_STARTED_ID = 'task-started'
const OBJECTIVE_MAX_CHARS = 64
const ELLIPSIS = '…'
// A posição antes de "attempt/max" no marcador do backend vem traduzida; o que importa começa no contador.
const CONTINUATION_COUNTER = /\d+\/\d+.*$/s

// Uma linha só para todas as tarefas criadas, na posição da primeira; o nome de cada uma vai na lista.
export function taskCreatedRow(created: readonly ToolActivity[]): ActivityRowModel {
  const [first] = created
  return {
    id: first.callId,
    icon: ROW_ICON[first.category],
    verb: t('activity.verbs.tasksCreated'),
    meta: t('activity.taskCount', { count: created.length }),
    items: created.map((tool) => tool.target),
    failed: false,
  }
}

export function taskUpdatedRow(tool: ToolActivity, detail: TaskUpdatedDetail, created: readonly ToolActivity[]): ActivityRowModel {
  const verb = detail.status === 'completed' ? t('activity.verbs.taskCompleted') : t('activity.verbs.taskUpdated')
  const base = { id: tool.callId, icon: ROW_ICON[tool.category], verb, failed: tool.status === 'failed' }
  const index = created.findIndex((task) => task.detail?.kind === 'created' && task.detail.id === detail.taskId)
  if (index === -1) return { ...base, text: `#${detail.taskId}` }
  return { ...base, meta: `· ${index + 1}/${created.length}`, text: created[index].target }
}

// Sem título do card no backlog, a linha não aparece: o id sozinho não diz qual tarefa começou.
export function startedRow(tool: ToolActivity, detail: StartedDetail, titleOf: CardTitleOf): ActivityRowModel[] {
  const title = titleOf(detail.cardId)
  if (tool.status !== 'ok' || title === undefined) return []
  return [{ id: tool.callId, icon: ROW_ICON[tool.category], verb: t('activity.verbs.taskStarted'), text: title, failed: false }]
}

export function continuationRow(entry: VokiaTurnContinuation, speakerName: string): ActivityRowModel {
  const detail = CONTINUATION_COUNTER.exec(entry.marker)?.[0].trim() ?? `${entry.attempt}/${entry.maxAttempts}`
  return {
    id: `turn-continuation-${entry.time}-${entry.attempt}`,
    icon: 'flow',
    verb: t('activity.verbs.continuation'),
    text: detail,
    meta: `· ${speakerName}`,
    failed: false,
  }
}

function compactObjectiveLabel(raw: string): string {
  const clean = raw
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '' && !line.startsWith('>'))
    .join(' ')
    .replace(/\s+/g, ' ')
    .trim()
  const firstClause = clean.split(/[.!?]/)[0]?.trim() || clean
  if (firstClause.length <= OBJECTIVE_MAX_CHARS) return firstClause
  const sliced = firstClause.slice(0, OBJECTIVE_MAX_CHARS)
  const lastSpace = sliced.lastIndexOf(' ')
  const cut = lastSpace > OBJECTIVE_MAX_CHARS / 2 ? sliced.slice(0, lastSpace) : sliced
  return `${cut.trimEnd()}${ELLIPSIS}`
}

// Resultado da tarefa em uma linha; o detalhe (turnos, agentes, hora) fica no tooltip do objetivo.
export function taskResultRow(id: string, objective: string, concluded: boolean, detail: string): ActivityRowModel {
  const label = compactObjectiveLabel(objective)
  return {
    id,
    icon: concluded ? 'check' : 'warning',
    verb: concluded ? t('activity.verbs.taskConcluded') : t('activity.verbs.taskInterrupted'),
    chip: plainChip(label, `${label} — ${detail}`),
    failed: !concluded,
  }
}

// A linha mostra só o título da task, sem lista expansível.
export function taskStartedRow(title: string): ActivityRowModel {
  return { id: TASK_STARTED_ID, icon: 'command', verb: t('activity.verbs.cardStarted'), chip: plainChip(title), failed: false }
}
