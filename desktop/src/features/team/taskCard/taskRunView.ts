import type { TaskCardSnapshot, TaskCardStage, TaskPhase } from './taskCardApi'

export type StageProgress = 'done' | 'review' | 'running' | 'waiting' | 'pending'

// Espelham STAGE_* de src-tauri/src/orchestration/stages.rs.
const STAGE_RUNNING = 'em_andamento'
const STAGE_WAITING = 'aguardando'
const STAGE_DONE = 'concluida'
const FINISHED_PROGRESS: ReadonlySet<StageProgress> = new Set(['done', 'review'])

// Mesma regra do artefato (isStageDone) e do backend (is_stage_finished): etapa em revisão já terminou o trabalho.
export function stageProgress(stage: TaskCardStage): StageProgress {
  if (stage.column === 'Done') return 'done'
  if (stage.column === 'In review' || stage.state === STAGE_DONE) return 'review'
  if (stage.state === STAGE_WAITING) return 'waiting'
  if (stage.state === STAGE_RUNNING || stage.column === 'In progress') return 'running'
  return 'pending'
}

export function isStageFinished(stage: TaskCardStage): boolean {
  return FINISHED_PROGRESS.has(stageProgress(stage))
}

export function currentStage(card: TaskCardSnapshot): TaskCardStage | undefined {
  return card.stages.find((stage) => !isStageFinished(stage))
}

export function doneStages(card: TaskCardSnapshot): number {
  return card.stages.filter(isStageFinished).length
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
