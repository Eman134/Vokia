import { onUnmounted, ref, type Ref } from 'vue'
import { useRoster } from '../../team/useRoster'
import type { Agent } from '../../team/events'
import { gatewayLabel } from '../gatewayLabels'
import type { GatewayKind } from '../orchestrationTypes'
import type { FlowDraft } from '../useFlowDraft'

const DRAG_THRESHOLD_PX = 4
const DROP_ZONE_SELECTOR = '[data-flow-canvas]'
const GATEWAY_DRAG_PREFIX = 'gateway:'

interface PaletteDrag {
  id: string
  startX: number
  startY: number
  x: number
  y: number
  movable: boolean
  dragging: boolean
}

interface CanvasTarget {
  toCanvasPoint(clientX: number, clientY: number): { x: number; y: number } | null | undefined
}

export function gatewayKindOfDrag(id: string): GatewayKind | null {
  return id.startsWith(GATEWAY_DRAG_PREFIX) ? (id.slice(GATEWAY_DRAG_PREFIX.length) as GatewayKind) : null
}

// Arrastar posiciona exatamente onde soltar; 1 clique adiciona automaticamente no próximo ponto livre
// (ou seleciona o agente caso ele já esteja no fluxo).
export function usePaletteDrag(
  draft: FlowDraft,
  canvas: Ref<CanvasTarget | null>,
  onSelectExisting?: (id: string) => void,
) {
  const roster = useRoster()
  const drag = ref<PaletteDrag | null>(null)

  function begin(id: string, movable: boolean, event: PointerEvent): void {
    drag.value = { id, startX: event.clientX, startY: event.clientY, x: event.clientX, y: event.clientY, movable, dragging: false }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onEnd)
    window.addEventListener('pointercancel', stop)
  }

  function startAgent(agent: Agent, event: PointerEvent): void {
    begin(agent, !draft.agents.value.includes(agent), event)
  }

  function startGateway(kind: GatewayKind, event: PointerEvent): void {
    begin(`${GATEWAY_DRAG_PREFIX}${kind}`, true, event)
  }

  function onMove(event: PointerEvent): void {
    const current = drag.value
    if (!current) return
    const moved = Math.hypot(event.clientX - current.startX, event.clientY - current.startY) > DRAG_THRESHOLD_PX
    drag.value = { ...current, x: event.clientX, y: event.clientY, dragging: current.dragging || (current.movable && moved) }
  }

  function onEnd(event: PointerEvent): void {
    const current = drag.value
    stop()
    if (!current) return
    const gatewayKind = gatewayKindOfDrag(current.id)
    // Clique simples (sem arrasto): adiciona com 1 clique no próximo ponto livre, ou seleciona se já estiver no fluxo.
    if (!current.dragging) {
      if (gatewayKind !== null) {
        const id = draft.addGateway(gatewayKind, draft.nextFreePoint())
        onSelectExisting?.(id)
      } else if (current.movable) {
        draft.addAgent(current.id, draft.nextFreePoint())
        onSelectExisting?.(current.id)
      } else {
        onSelectExisting?.(current.id)
      }
      return
    }
    if (!document.elementFromPoint(event.clientX, event.clientY)?.closest(DROP_ZONE_SELECTOR)) return
    const point = canvas.value?.toCanvasPoint(event.clientX, event.clientY)
    if (!point) return
    if (gatewayKind !== null) draft.addGateway(gatewayKind, point)
    else draft.addAgent(current.id, point)
  }

  function stop(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onEnd)
    window.removeEventListener('pointercancel', stop)
    drag.value = null
  }

  onUnmounted(stop)

  function label(id: string): string {
    const kind = gatewayKindOfDrag(id)
    return kind === null ? roster.nameOf(id) : gatewayLabel(kind)
  }

  // Cinza: já está no fluxo, ou está sendo arrastado para o fluxo. Ao soltar ou cancelar o arrasto, volta ao normal.
  function isGreyed(agent: Agent): boolean {
    return draft.agents.value.includes(agent) || (drag.value?.dragging === true && drag.value.id === agent)
  }

  return { drag, startAgent, startGateway, label, isGreyed }
}

export type PaletteDragState = ReturnType<typeof usePaletteDrag>
