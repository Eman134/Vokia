import { ref, type Ref } from 'vue'
import type { SimNode } from './graphSimulation'

const MIN_ZOOM = 0.55
const MAX_ZOOM = 2.4
const ZOOM_DECIMALS = 2
const WHEEL_ZOOM_STEP = 0.12
export const BUTTON_ZOOM_STEP = 0.15
// Abaixo de 4 px o gesto ainda conta como clique no nó, não como arrasto.
const NODE_DRAG_THRESHOLD_SQ = 16

interface Point {
  x: number
  y: number
}

// Zoom, deslocamento do fundo e arrasto de nós, em coordenadas do grupo transformado do SVG.
export function useGraphViewport(svg: Ref<SVGSVGElement | null>, group: Ref<SVGGElement | null>) {
  const zoom = ref(1)
  const panX = ref(0)
  const panY = ref(0)
  const isPanning = ref(false)
  const draggingNodeId = ref<string | null>(null)
  const draggedPositions = ref<Record<string, Point>>({})
  let panStart: Point = { x: 0, y: 0 }
  let dragOffset: Point = { x: 0, y: 0 }
  let dragStartClient: Point = { x: 0, y: 0 }
  let didDragNode = false

  function adjustZoom(delta: number): void {
    zoom.value = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Number((zoom.value + delta).toFixed(ZOOM_DECIMALS))))
  }

  function resetView(): void {
    zoom.value = 1
    panX.value = 0
    panY.value = 0
    draggedPositions.value = {}
  }

  function onWheel(event: WheelEvent): void {
    event.preventDefault()
    adjustZoom(event.deltaY < 0 ? WHEEL_ZOOM_STEP : -WHEEL_ZOOM_STEP)
  }

  function toGraphPoint(clientX: number, clientY: number): Point | null {
    const matrix = group.value?.getScreenCTM()
    if (!svg.value || !matrix) return null
    const point = svg.value.createSVGPoint()
    point.x = clientX
    point.y = clientY
    const transformed = point.matrixTransform(matrix.inverse())
    return { x: transformed.x, y: transformed.y }
  }

  function startNodeDrag(event: PointerEvent, sim: SimNode): void {
    if (event.button !== 0) return
    const point = toGraphPoint(event.clientX, event.clientY)
    if (!point) return
    draggingNodeId.value = sim.node.id
    dragOffset = { x: sim.x - point.x, y: sim.y - point.y }
    dragStartClient = { x: event.clientX, y: event.clientY }
    didDragNode = false
  }

  function startPan(event: PointerEvent): void {
    if ((event.target as Element | null)?.closest('[data-graph-node]')) return
    isPanning.value = true
    panStart = { x: event.clientX - panX.value, y: event.clientY - panY.value }
  }

  function dragNode(event: PointerEvent, nodeId: string): void {
    const dx = event.clientX - dragStartClient.x
    const dy = event.clientY - dragStartClient.y
    if (!didDragNode && dx * dx + dy * dy > NODE_DRAG_THRESHOLD_SQ) didDragNode = true
    if (!didDragNode) return
    const point = toGraphPoint(event.clientX, event.clientY)
    if (point) draggedPositions.value = { ...draggedPositions.value, [nodeId]: { x: point.x + dragOffset.x, y: point.y + dragOffset.y } }
  }

  function onPointerMove(event: PointerEvent): void {
    if (draggingNodeId.value !== null) return dragNode(event, draggingNodeId.value)
    if (!isPanning.value) return
    panX.value = event.clientX - panStart.x
    panY.value = event.clientY - panStart.y
  }

  function endGesture(): void {
    draggingNodeId.value = null
    isPanning.value = false
  }

  // O clique que encerra um arrasto de nó não deve selecioná-lo.
  function consumeNodeDrag(): boolean {
    const dragged = didDragNode
    didDragNode = false
    return dragged
  }

  function placed(nodes: SimNode[]): SimNode[] {
    const overrides = draggedPositions.value
    if (Object.keys(overrides).length === 0) return nodes
    return nodes.map((sim) => {
      const position = overrides[sim.node.id]
      return position ? { ...sim, ...position } : sim
    })
  }

  return { zoom, panX, panY, isPanning, draggingNodeId, draggedPositions, adjustZoom, resetView, onWheel, startNodeDrag, startPan, onPointerMove, endGesture, consumeNodeDrag, placed }
}
