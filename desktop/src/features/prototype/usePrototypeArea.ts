import { computed, ref, type ComputedRef, type Ref } from 'vue'
import { requestFrame } from './frameChannel'
import type { AreaRect, CoveredElement, HtmlElementSelection, PrototypeArea, PrototypeAreaFrame } from './prototypeHtmlBridge'
import type { PrototypeDocument } from './prototypeTypes'
import { usePrototypeEditor } from './usePrototypeEditor'
import type { StageRect } from './usePrototypeOverlays'

const DRAG_SLOP_PX = 5
const PRIMARY_BUTTON_MASK = 1
const NOT_BACKGROUND_SELECTOR = '[data-no-pan], [data-proto-frame], [data-testid="prototype-inline-edit-box"]'

export interface AreaGesture {
  phase: 'start' | 'move' | 'end'
  clientX: number
  clientY: number
}

interface FrameAreaReply {
  scroll: { x: number; y: number }
  covered: (Record<string, unknown> & { share: number })[]
  more: number
  container: Record<string, unknown>
  near: Record<string, unknown>[]
}

interface AreaContext {
  stage: Ref<HTMLElement | undefined>
  zoom: ComputedRef<number>
  proto: ComputedRef<PrototypeDocument>
  frameRect: (frameId: string) => StageRect | null
  onStart: () => void
  onArea: (area: PrototypeArea, release: { clientX: number; clientY: number }) => void
}

// Interseção em coordenadas do frame (sem zoom), que são as mesmas do documento dentro do iframe.
function insideFrame(area: StageRect, frame: StageRect): AreaRect | null {
  const left = Math.max(area.x, frame.x)
  const top = Math.max(area.y, frame.y)
  const width = Math.min(area.x + area.width, frame.x + frame.width) - left
  const height = Math.min(area.y + area.height, frame.y + frame.height) - top
  return width > 0 && height > 0 ? { left: left - frame.x, top: top - frame.y, width, height } : null
}

function selectionFrom(frameId: string, data: Record<string, unknown>): HtmlElementSelection {
  return { ...(data as unknown as HtmlElementSelection), frameId }
}

// Retângulo arrastado com a ferramenta Selecionar, começando num frame ou no fundo do canvas. Ao soltar, cada frame
// alcançado descreve o que há na área.
export function usePrototypeArea({ stage, zoom, proto, frameRect, onStart, onArea }: AreaContext) {
  const editor = usePrototypeEditor()
  const origin = ref<{ x: number; y: number } | null>(null)
  const corner = ref<{ x: number; y: number } | null>(null)
  const marking = computed(() => corner.value !== null)
  const rect = computed<StageRect | null>(() => {
    const from = origin.value
    const to = corner.value
    if (!from || !to) return null
    return { x: Math.min(from.x, to.x), y: Math.min(from.y, to.y), width: Math.abs(to.x - from.x), height: Math.abs(to.y - from.y) }
  })
  // Arrasto que nasceu no fundo do canvas: os frames deixam de receber o ponteiro para não engolir o movimento.
  const fromBackground = ref(false)
  let swallowClick = false

  function stagePoint(clientX: number, clientY: number): { x: number; y: number } | null {
    const box = stage.value?.getBoundingClientRect()
    return box ? { x: (clientX - box.left) / zoom.value, y: (clientY - box.top) / zoom.value } : null
  }

  async function hitFrame(frameId: string, area: AreaRect): Promise<{ frame: PrototypeAreaFrame; more: number }> {
    const iframe = stage.value?.querySelector<HTMLIFrameElement>(`[data-frame-id="${CSS.escape(frameId)}"] iframe`)
    const reply = await requestFrame<FrameAreaReply>(iframe, 'area', { area })
    return {
      frame: {
        frameId,
        rect: area,
        scroll: reply?.scroll ?? { x: 0, y: 0 },
        covered: reply?.covered.map((data): CoveredElement => ({ ...selectionFrom(frameId, data), share: data.share })) ?? [],
        container: reply ? selectionFrom(frameId, reply.container) : null,
        near: reply?.near.map((data) => selectionFrom(frameId, data)) ?? [],
      },
      more: reply?.more ?? 0,
    }
  }

  async function finish(release: { clientX: number; clientY: number }): Promise<void> {
    const area = rect.value
    origin.value = null
    corner.value = null
    if (!area) return
    const reached = proto.value.frames.flatMap((frame) => {
      const placed = frameRect(frame.id)
      const inner = placed && insideFrame(area, placed)
      return inner ? [{ frameId: frame.id, inner }] : []
    })
    const hits = await Promise.all(reached.map(({ frameId, inner }) => hitFrame(frameId, inner)))
    const more = hits.reduce((total, hit) => total + hit.more, 0)
    onArea({ stage: area, more, frames: hits.map((hit) => hit.frame) }, release)
  }

  function onGesture({ phase, clientX, clientY }: AreaGesture): void {
    if (phase === 'start') {
      onStart()
      origin.value = stagePoint(clientX, clientY)
    }
    corner.value = stagePoint(clientX, clientY)
    if (phase === 'end') void finish({ clientX, clientY })
  }

  function onPointerDown(event: PointerEvent): void {
    swallowClick = false
    if (event.button !== 0 || editor.tool !== 'select' || (event.target as HTMLElement).closest(NOT_BACKGROUND_SELECTOR)) return
    const captor = event.currentTarget as HTMLElement
    captor.setPointerCapture(event.pointerId)
    const at = (phase: AreaGesture['phase'], e: PointerEvent): void => onGesture({ phase, clientX: e.clientX, clientY: e.clientY })
    function onMove(e: PointerEvent): void {
      if ((e.buttons & PRIMARY_BUTTON_MASK) === 0) return stop(e)
      if (!marking.value && Math.hypot(e.clientX - event.clientX, e.clientY - event.clientY) < DRAG_SLOP_PX) return
      if (!marking.value) {
        fromBackground.value = true
        at('start', event)
      }
      at('move', e)
    }
    const stop = (e: PointerEvent) => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', stop)
      window.removeEventListener('pointercancel', stop)
      if (!marking.value) return
      swallowClick = true
      fromBackground.value = false
      at('end', e)
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', stop)
    window.addEventListener('pointercancel', stop)
  }

  // Soltar no fundo ainda dispara um clique, que desfaria a seleção recém-feita.
  function consumeClick(): boolean {
    const ended = swallowClick
    swallowClick = false
    return ended
  }

  return { rect, marking, fromBackground, onGesture, onPointerDown, consumeClick }
}
