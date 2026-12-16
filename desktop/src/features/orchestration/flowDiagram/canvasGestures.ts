import type { Agent } from '../../team/events'
import type { FlowPoint } from '../flowGraph'
import type { EndpointWhich } from './flowDiagramEvents'

interface ScreenStart {
  moved: boolean
  clientX: number
  clientY: number
}

export type CanvasGesture =
  | ({ kind: 'node'; agent: Agent; offset: FlowPoint; additive: boolean } & ScreenStart)
  | ({ kind: 'endpoint'; which: EndpointWhich; offset: FlowPoint } & ScreenStart)
  | { kind: 'curve'; key: string; start: FlowPoint; end: FlowPoint }
  | ({ kind: 'marquee'; start: FlowPoint; additive: boolean } & ScreenStart)
  | { kind: 'pan'; touch: boolean; moved: boolean; startX: number; startY: number; lastX: number; lastY: number }

export const PAN_BUTTON = 1
export const PRIMARY_BUTTON = 0
export const TWO_FINGERS = 2
const DRAG_THRESHOLD_PX = 4

// Um clique que treme alguns pixels continua clique: só vira arrasto depois do limiar.
export function passedThreshold(start: { x: number; y: number }, x: number, y: number): boolean {
  return Math.hypot(x - start.x, y - start.y) > DRAG_THRESHOLD_PX
}

export function panGesture(x: number, y: number, touch: boolean): CanvasGesture {
  return { kind: 'pan', touch, moved: touch, startX: x, startY: y, lastX: x, lastY: y }
}

export function midpoint(points: readonly FlowPoint[]): FlowPoint | null {
  if (points.length === 0) return null
  return {
    x: points.reduce((sum, point) => sum + point.x, 0) / points.length,
    y: points.reduce((sum, point) => sum + point.y, 0) / points.length,
  }
}

export function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName)
}
