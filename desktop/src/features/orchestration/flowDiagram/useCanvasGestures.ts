import { onMounted, onUnmounted, ref, type Ref } from 'vue'
import type { Agent } from '../../team/events'
import { agentsInside, bendFromHandle, snapPoint, type FlowLayout, type FlowPoint } from '../flowGraph'
import {
  isTypingTarget,
  midpoint,
  PAN_BUTTON,
  panGesture,
  passedThreshold,
  PRIMARY_BUTTON,
  TWO_FINGERS,
  type CanvasGesture,
} from './canvasGestures'
import type { EndpointWhich, FlowDiagramEmit } from './flowDiagramEvents'
import type { FlowLine } from './flowLines'
import type { FlowViewport } from './useFlowViewport'

interface GestureContext {
  viewport: FlowViewport
  layout: Ref<FlowLayout>
  positions: () => ReadonlyMap<Agent, FlowPoint>
  groupSelected: () => readonly Agent[]
}

type NodeGesture = Extract<CanvasGesture, { kind: 'node' }>

export function useCanvasGestures(context: GestureContext, emit: FlowDiagramEmit) {
  const { viewport, layout } = context
  const marqueeRect = ref<{ from: FlowPoint; to: FlowPoint } | null>(null)
  // Fora do ref: o arraste muda a posição a cada movimento e não precisa de reatividade própria.
  let gesture: CanvasGesture | null = null
  let spacePressed = false
  const touchPoints = new Map<number, FlowPoint>()

  function listen(active: boolean): void {
    const method = (active ? window.addEventListener : window.removeEventListener).bind(window)
    method('pointermove', onMove as EventListener)
    method('pointerup', onEnd as EventListener)
    method('pointercancel', stop)
  }

  function begin(next: CanvasGesture): void {
    gesture = next
    listen(true)
  }

  function stop(): void {
    listen(false)
    gesture = null
    marqueeRect.value = null
  }

  function grabOffset(event: PointerEvent, center: FlowPoint | undefined): FlowPoint | null {
    const world = viewport.canvasPoint(event.clientX, event.clientY)
    return world && center ? { x: world.x - center.x, y: world.y - center.y } : null
  }

  function startNodeDrag(agent: Agent, event: PointerEvent): void {
    if (event.button !== PRIMARY_BUTTON) return
    const offset = grabOffset(event, context.positions().get(agent))
    if (!offset) return
    begin({ kind: 'node', agent, offset, moved: false, additive: event.shiftKey, clientX: event.clientX, clientY: event.clientY })
  }

  function startEndpointDrag(which: EndpointWhich, event: PointerEvent): void {
    if (event.button !== PRIMARY_BUTTON) return
    const offset = grabOffset(event, layout.value[which])
    if (!offset) return
    begin({ kind: 'endpoint', which, offset, moved: false, clientX: event.clientX, clientY: event.clientY })
  }

  // A bolinha do meio de uma linha selecionada muda a curvatura arrastando.
  function startCurveDrag(line: FlowLine, event: PointerEvent): void {
    if (event.button !== PRIMARY_BUTTON) return
    event.stopPropagation()
    begin({ kind: 'curve', key: line.key, start: line.start, end: line.end })
  }

  function beginMarquee(event: PointerEvent): void {
    const world = viewport.canvasPoint(event.clientX, event.clientY)
    if (world) begin({ kind: 'marquee', start: world, additive: event.shiftKey, moved: false, clientX: event.clientX, clientY: event.clientY })
  }

  // Dois dedos sobre o fundo viram pan pelo ponto médio; um dedo faz o quadrado de seleção.
  function beginTouch(event: PointerEvent): void {
    touchPoints.set(event.pointerId, { x: event.clientX, y: event.clientY })
    if (touchPoints.size < TWO_FINGERS) {
      beginMarquee(event)
      return
    }
    const middle = midpoint([...touchPoints.values()])
    if (!middle) return
    marqueeRect.value = null
    begin(panGesture(middle.x, middle.y, true))
  }

  // Sobre o fundo: arrastar faz o quadrado de seleção (Shift soma ao grupo); espaço + arrasto, botão do meio e
  // dois dedos movem a visão.
  function onBackgroundDown(event: PointerEvent): void {
    if (event.button === PAN_BUTTON) {
      event.preventDefault()
      begin(panGesture(event.clientX, event.clientY, false))
    } else if (event.pointerType === 'touch') {
      beginTouch(event)
    } else if (event.button === PRIMARY_BUTTON) {
      if (spacePressed) begin(panGesture(event.clientX, event.clientY, false))
      else beginMarquee(event)
    }
  }

  function movePan(current: Extract<CanvasGesture, { kind: 'pan' }>, event: PointerEvent): void {
    const point = current.touch ? midpoint([...touchPoints.values()]) : { x: event.clientX, y: event.clientY }
    if (!point) return
    if (!current.moved && !passedThreshold({ x: current.startX, y: current.startY }, point.x, point.y)) return
    current.moved = true
    viewport.panBy(point.x - current.lastX, point.y - current.lastY)
    current.lastX = point.x
    current.lastY = point.y
  }

  // Arrasta o nó; se ele estiver no grupo selecionado, o grupo inteiro anda com o mesmo deslocamento.
  function moveNode(current: NodeGesture, world: FlowPoint, snap: boolean): void {
    let target = { x: world.x - current.offset.x, y: world.y - current.offset.y }
    if (snap) target = snapPoint(target, layout.value.nodes.filter((node) => node.agent !== current.agent))
    const at = context.positions().get(current.agent)
    if (!at) return
    const dx = target.x - at.x
    const dy = target.y - at.y
    if (dx === 0 && dy === 0) return
    const group = context.groupSelected().includes(current.agent) ? [...context.groupSelected()] : [current.agent]
    emit('moveNodes', group, dx, dy)
  }

  function onMove(event: PointerEvent): void {
    const current = gesture
    if (!current) return
    if (current.kind === 'pan') return movePan(current, event)
    const world = viewport.canvasPoint(event.clientX, event.clientY)
    if (current.kind === 'curve') {
      if (world) emit('bend', current.key, bendFromHandle(current.start, current.end, world))
      return
    }
    if (!current.moved && !passedThreshold({ x: current.clientX, y: current.clientY }, event.clientX, event.clientY)) return
    current.moved = true
    if (!world) return
    if (current.kind === 'marquee') marqueeRect.value = { from: current.start, to: world }
    else if (current.kind === 'endpoint') emit('moveEndpoint', current.which, { x: world.x - current.offset.x, y: world.y - current.offset.y })
    else moveNode(current, world, event.shiftKey)
  }

  function finishMarquee(current: Extract<CanvasGesture, { kind: 'marquee' }>, event: PointerEvent): void {
    marqueeRect.value = null
    if (!current.moved) {
      if (!current.additive) emit('clearSelection')
      return
    }
    const world = viewport.canvasPoint(event.clientX, event.clientY)
    if (world) emit('marquee', agentsInside(layout.value.nodes, current.start, world), { x: event.clientX, y: event.clientY })
  }

  function onEnd(event: PointerEvent): void {
    const current = gesture
    stop()
    if (!current || current.kind === 'pan') return
    viewport.keepContentInView()
    if (current.kind === 'node' && !current.moved) emit('select', current.agent, current.additive, { x: event.clientX, y: event.clientY })
    else if (current.kind === 'endpoint' && !current.moved) emit('selectEndpoint', current.which)
    else if (current.kind === 'marquee') finishMarquee(current, event)
  }

  // Espaço segurado vira pan; a tecla não rola a página nem ativa botões enquanto o canvas está em foco.
  function onKeyDown(event: KeyboardEvent): void {
    if (event.code !== 'Space' || isTypingTarget(event.target)) return
    event.preventDefault()
    spacePressed = true
  }

  function onKeyUp(event: KeyboardEvent): void {
    if (event.code === 'Space') spacePressed = false
  }

  function trackTouch(event: PointerEvent): void {
    if (event.pointerType !== 'touch') return
    if (event.type === 'pointerup' || event.type === 'pointercancel') touchPoints.delete(event.pointerId)
    else if (touchPoints.has(event.pointerId)) touchPoints.set(event.pointerId, { x: event.clientX, y: event.clientY })
  }

  const WINDOW_LISTENERS: [string, EventListener][] = [
    ['keydown', onKeyDown as EventListener],
    ['keyup', onKeyUp as EventListener],
    ['pointermove', trackTouch as EventListener],
    ['pointerup', trackTouch as EventListener],
    ['pointercancel', trackTouch as EventListener],
  ]
  onMounted(() => WINDOW_LISTENERS.forEach(([type, listener]) => window.addEventListener(type, listener)))
  onUnmounted(() => {
    stop()
    WINDOW_LISTENERS.forEach(([type, listener]) => window.removeEventListener(type, listener))
  })

  return {
    marqueeRect,
    isActive: () => gesture !== null,
    onBackgroundDown,
    startNodeDrag,
    startEndpointDrag,
    startCurveDrag,
  }
}
