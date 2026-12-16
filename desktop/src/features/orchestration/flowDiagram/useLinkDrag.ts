import { computed, onUnmounted, ref } from 'vue'
import type { Agent } from '../../team/events'
import { FLOW_GEOMETRY, portAt, type FlowPoint, type HalfSize, type PortSide } from '../flowGraph'
import { FLOW_START } from '../orchestrationTypes'
import { linePath, PORT_RADIUS } from './flowCanvasStyle'
import type { FlowDiagramEmit } from './flowDiagramEvents'

interface LinkDragState {
  from: string
  communication: boolean
  start: FlowPoint
  pointer: FlowPoint
}

export interface LinkTargets {
  canvasPoint: (clientX: number, clientY: number) => FlowPoint | null
  nodeAt: (point: FlowPoint) => string | null
  nodeCenter: (id: string) => FlowPoint | undefined
  halfOf: (id: string) => HalfSize
  isGateway: (id: string) => boolean
  start: () => FlowPoint
  end: () => FlowPoint
}

// Arrastar de uma bolinha de conexão até outro nó cria a ligação; do início, liga o líder; até o fim, encerra no fim.
export function useLinkDrag(targets: LinkTargets, emit: FlowDiagramEmit) {
  const drag = ref<LinkDragState | null>(null)
  const previewPath = computed(() => (drag.value ? linePath(drag.value.start, drag.value.pointer) : ''))

  function listen(active: boolean): void {
    const method = (active ? window.addEventListener : window.removeEventListener).bind(window)
    method('pointermove', onMove as EventListener)
    method('pointerup', onEnd as EventListener)
    method('pointercancel', stop)
  }

  function begin(from: string, start: FlowPoint, event: PointerEvent, communication = false): void {
    event.preventDefault()
    event.stopPropagation()
    drag.value = { from, communication, start, pointer: start }
    listen(true)
  }

  // Alt pressionado num conector lateral de agente começa uma ligação de comunicação.
  function startFromNode(from: Agent, side: PortSide, event: PointerEvent): void {
    const origin = targets.nodeCenter(from)
    if (!origin) return
    const communication = event.altKey && !targets.isGateway(from) && (side === 'left' || side === 'right')
    begin(from, portAt(origin, side, targets.halfOf(from)), event, communication)
  }

  function startFromStart(event: PointerEvent): void {
    const start = targets.start()
    begin(FLOW_START, { x: start.x, y: start.y + FLOW_GEOMETRY.endpointRadius + PORT_RADIUS }, event)
  }

  function overEnd(point: FlowPoint): boolean {
    const end = targets.end()
    return Math.hypot(point.x - end.x, point.y - end.y) <= FLOW_GEOMETRY.endpointRadius + PORT_RADIUS
  }

  function onMove(event: PointerEvent): void {
    const point = targets.canvasPoint(event.clientX, event.clientY)
    if (drag.value && point) drag.value = { ...drag.value, pointer: point }
  }

  function finishCommunication(from: string, target: string | null): void {
    const fromCenter = targets.nodeCenter(from)
    const toCenter = target === null ? undefined : targets.nodeCenter(target)
    if (target !== null && fromCenter && toCenter) emit('linkCommunication', from, target, fromCenter.y, toCenter.y)
  }

  function onEnd(event: PointerEvent): void {
    const current = drag.value
    const point = targets.canvasPoint(event.clientX, event.clientY)
    stop()
    if (!current || !point) return
    const target = targets.nodeAt(point)
    if (current.from === FLOW_START) {
      if (target !== null) emit('linkStart', target)
    } else if (current.communication) {
      finishCommunication(current.from, target)
    } else if (target !== null) {
      emit('link', current.from, target)
    } else if (overEnd(point)) {
      emit('linkEnd', current.from)
    }
  }

  function stop(): void {
    listen(false)
    drag.value = null
  }

  onUnmounted(stop)

  return { drag, previewPath, startFromNode, startFromStart, isFrom: (id: string) => drag.value?.from === id }
}

export type LinkDrag = ReturnType<typeof useLinkDrag>
