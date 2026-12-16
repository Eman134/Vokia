import { DEFAULT_TASK_H, DEFAULT_TASK_W } from '../canvasLayout'
import type { CanvasTerminal } from './useCanvasScene'

// A curva sobe um pouco acima da reta entre os centros; a nota fica no meio, logo acima da linha.
const CURVE_LIFT_PX = 18
const NOTE_LIFT_PX = 10

export interface CanvasEdge {
  key: string
  path: string
  note: string
  noteX: number
  noteY: number
  live: boolean
}

export function edgeOf(term: CanvasTerminal): CanvasEdge {
  const from = { x: term.taskPos.x + DEFAULT_TASK_W / 2, y: term.taskPos.y + DEFAULT_TASK_H / 2 }
  const to = { x: term.rect.x + term.rect.w / 2, y: term.rect.y + term.rect.h / 2 }
  const midX = (from.x + to.x) / 2
  const midY = (from.y + to.y) / 2
  return {
    key: term.key,
    path: `M ${from.x} ${from.y} Q ${midX} ${midY - CURVE_LIFT_PX} ${to.x} ${to.y}`,
    note: term.agent.role || term.agent.name,
    noteX: midX,
    noteY: midY - NOTE_LIFT_PX,
    live: term.agent.status === 'working',
  }
}
