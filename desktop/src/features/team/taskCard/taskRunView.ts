import type { TaskCardSnapshot, TaskCardStage, TaskPhase } from './taskCardApi'

export type StageProgress = 'done' | 'running' | 'waiting' | 'pending'

// Espelham STAGE_* de src-tauri/src/orchestration/stages.rs.
const STAGE_RUNNING = 'em_andamento'
const STAGE_WAITING = 'aguardando'
const STAGE_DONE = 'concluida'

export function stageProgress(stage: TaskCardStage): StageProgress {
  if (stage.column === 'Done' || stage.state === STAGE_DONE) return 'done'
  if (stage.state === STAGE_WAITING) return 'waiting'
  if (stage.state === STAGE_RUNNING || stage.column === 'In progress' || stage.column === 'In review') return 'running'
  return 'pending'
}

export function currentStage(card: TaskCardSnapshot): TaskCardStage | undefined {
  return card.stages.find((stage) => stageProgress(stage) !== 'done')
}

export function doneStages(card: TaskCardSnapshot): number {
  return card.stages.filter((stage) => stageProgress(stage) === 'done').length
}

export const PHASE_TONE: Record<TaskPhase, string> = {
  fila: 'bg-surface-2 text-muted',
  executando: 'bg-accent-soft text-accent',
  pausando: 'bg-warn-soft text-warn-text',
  pausada: 'bg-warn-soft text-warn-text',
  aguardando_voce: 'bg-warn-soft text-warn-text',
  revisao: 'bg-accent-soft text-accent',
  concluida: 'bg-ok-soft text-ok',
  parada: 'bg-surface-2 text-muted',
  falhou: 'bg-danger/10 text-danger',
}

export const PHASE_DOT: Record<TaskPhase, string> = {
  fila: 'bg-faint',
  executando: 'bg-accent animate-pulse motion-reduce:animate-none',
  pausando: 'bg-warn animate-pulse motion-reduce:animate-none',
  pausada: 'bg-warn',
  aguardando_voce: 'bg-warn animate-pulse motion-reduce:animate-none',
  revisao: 'bg-accent',
  concluida: 'bg-ok',
  parada: 'bg-faint',
  falhou: 'bg-danger',
}

const MS_PER_MINUTE = 60_000
const MINUTES_PER_HOUR = 60

export function durationParts(startedAt: number, endedAt: number): { hours: number; minutes: number } {
  const minutes = Math.max(0, Math.round((endedAt - startedAt) / MS_PER_MINUTE))
  return { hours: Math.floor(minutes / MINUTES_PER_HOUR), minutes: minutes % MINUTES_PER_HOUR }
}
