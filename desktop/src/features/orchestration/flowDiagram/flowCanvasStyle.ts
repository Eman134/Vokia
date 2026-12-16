export const ARROWHEAD_ID = 'flow-arrowhead'
export const ARROWHEAD_INK_ID = 'flow-arrowhead-ink'
export const ARROW_WIDTH = 1.5
export const ASYNC_DASH = '6 4'
export const COMMUNICATION_DASH = '2 3'
export const ENDPOINT_ARROW_WIDTH = 2
export const PORT_RADIUS = 5
export const PORT_STROKE_WIDTH = 1.5
export const NODE_RADIUS = 14
export const NODE_SELECTED_WIDTH = 2
export const NODE_STROKE_WIDTH = 1.4
export const PORT_CLASSES = 'cursor-crosshair fill-surface stroke-accent'
export const NODE_GROUP_CLASSES = 'cursor-grab outline-none focus-visible:opacity-80'

export const arrowMarker = (id: string) => `url(#${id})`

export function linePath(from: { x: number; y: number }, to: { x: number; y: number }): string {
  return `M ${from.x} ${from.y} L ${to.x} ${to.y}`
}

// Preenchimento e traço de um nó (agente ou gateway) conforme problema de validação, seleção ou liderança.
export function nodeFillClass(hasProblem: boolean, highlighted: boolean): string {
  if (hasProblem) return 'fill-danger/10'
  return highlighted ? 'fill-mark-blue/40' : 'fill-surface'
}

export function nodeStrokeClass(hasProblem: boolean, emphasized: boolean): string {
  if (hasProblem) return 'stroke-danger'
  return emphasized ? 'stroke-ink-pen' : 'stroke-graphite'
}
