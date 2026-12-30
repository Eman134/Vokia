import type { StateGlyphId, StateGlyphTone } from '../../../ui/stateGlyphs'
import { ENDED_PHASES, type TaskCardFace, type TaskCardMoment, type TaskCardSnapshot, type TaskCardStage, type TaskPhase } from './taskCardApi'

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

export function doneStages(card: TaskCardFace): number {
  return card.stages.filter(isStageFinished).length
}

export function hasFaceContent(face: TaskCardFace): boolean {
  return face.stages.length > 0 || face.criteriaTotal > 0
}

// Card congelado só guarda o que foi enviado; turnos, entregas, erro e pedidos são do card vivo.
export function hasCardContent(card: TaskCardSnapshot, pendingRequests: number): boolean {
  return (
    hasFaceContent(card) ||
    pendingRequests > 0 ||
    card.milestones.length > 0 ||
    card.artifacts.length > 0 ||
    Boolean(card.execution.error)
  )
}

// "Trabalhando" num card entregue é só o agente respondendo na conversa: a task continua em revisão.
export function shownPhase(phase: TaskPhase, moment: TaskCardMoment): TaskPhase {
  return moment === 'revisao' && (phase === 'executando' || phase === 'fila') ? 'revisao' : phase
}

// Card em revisão já entregou: não há execução para pausar ou parar.
export function hasRunControls(card: TaskCardSnapshot): boolean {
  return !ENDED_PHASES.has(card.phase) && card.column !== 'In review'
}

export interface PhaseGlyphSpec {
  glyph: StateGlyphId
  tone: StateGlyphTone
  still: boolean
}

export const PHASE_GLYPH: Record<TaskPhase, PhaseGlyphSpec> = {
  fila: { glyph: 'queue', tone: 'muted', still: false },
  executando: { glyph: 'exec', tone: 'accent', still: false },
  pausando: { glyph: 'pausing', tone: 'warn', still: false },
  pausada: { glyph: 'pause', tone: 'muted', still: true },
  aguardando_voce: { glyph: 'ask', tone: 'accent', still: false },
  revisao: { glyph: 'eye', tone: 'accent', still: false },
  concluida: { glyph: 'done', tone: 'ok', still: true },
  parada: { glyph: 'stop', tone: 'muted', still: true },
  falhou: { glyph: 'err', tone: 'danger', still: false },
}

const MS_PER_MINUTE = 60_000
const MINUTES_PER_HOUR = 60

export function durationParts(startedAt: number, endedAt: number): { hours: number; minutes: number } {
  const minutes = Math.max(0, Math.round((endedAt - startedAt) / MS_PER_MINUTE))
  return { hours: Math.floor(minutes / MINUTES_PER_HOUR), minutes: minutes % MINUTES_PER_HOUR }
}
