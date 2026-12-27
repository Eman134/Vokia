import { computed, ref, type Ref } from 'vue'
import type { StageBounds } from './prototypeLayout'
import { clampZoom, usePrototypeEditor, ZOOM_MAX, ZOOM_MIN } from './usePrototypeEditor'

const WHEEL_ZOOM_STEP = 0.1
const NO_PAN_SELECTOR = '[data-no-pan]'
const FOCUS_MARGIN_PX = 48
// Ajustar nunca amplia além do tamanho real: telas pequenas ficam em 100%.
const FIT_MAX_ZOOM = 1
const MIDDLE_BUTTON = 1
const RIGHT_BUTTON = 2
const HELD_MASKS = [1, 4, 2]
// O direito parado abre o menu de contexto: só passa a mover a tela depois deste tanto.
const RIGHT_PAN_SLOP_PX = 4

// Arraste que nasceu dentro de um frame, contado pela ponte dele em pixels da janela.
export type FramePanGesture =
  | { phase: 'start'; button: number; clientX: number; clientY: number }
  | { phase: 'move'; dx: number; dy: number }
  | { phase: 'end' }

// Segurar o botão do meio ou o direito sempre move a tela; o esquerdo só na ferramenta Mão. A roda move a tela e Ctrl/⌘ + roda dá zoom em
// torno do cursor; sobre um frame a roda rola o conteúdo dele e só o zoom é repassado pela ponte do iframe.
export function useCanvasCamera(stage: Ref<HTMLElement | undefined>) {
  const editor = usePrototypeEditor()
  const panX = ref(0)
  const panY = ref(0)
  // Enquanto a tela é arrastada os frames deixam de receber o ponteiro, senão engoliriam o movimento e o menu.
  const panning = ref(false)
  let held: { stop: () => void; moveBy: (dx: number, dy: number) => void } | null = null
  const zoomScale = computed(() => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, editor.zoom)))

  function panBy(dx: number, dy: number): void {
    panX.value += dx
    panY.value += dy
  }

  function pansWith(event: PointerEvent): boolean {
    if (event.button === MIDDLE_BUTTON || event.button === RIGHT_BUTTON) return true
    return event.button === 0 && editor.tool === 'pan' && !(event.target as HTMLElement).closest(NO_PAN_SELECTOR)
  }

  function swallowMenu(event: MouseEvent): void {
    if (!panning.value) return
    event.preventDefault()
    event.stopPropagation()
  }

  // Conduz um arraste do começo ao fim, tenha ele nascido no fundo do canvas ou dentro de um frame.
  function hold(button: number, clientX: number, clientY: number, released?: () => void): void {
    held?.stop()
    let lastX = clientX
    let lastY = clientY
    let ownsPointer = false
    panning.value = button !== RIGHT_BUTTON
    const moveBy = (dx: number, dy: number): void => {
      panning.value = true
      panBy(dx, dy)
      lastX += dx
      lastY += dy
    }
    function onMove(e: PointerEvent): void {
      if ((e.buttons & HELD_MASKS[button]!) === 0) return stop()
      ownsPointer = true
      const dx = e.clientX - lastX
      const dy = e.clientY - lastY
      if (panning.value || Math.hypot(dx, dy) >= RIGHT_PAN_SLOP_PX) moveBy(dx, dy)
    }
    function stop(): void {
      held = null
      released?.()
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', stop)
      window.removeEventListener('pointercancel', stop)
      window.removeEventListener('blur', stop)
      // O contextmenu do botão direito vem logo depois do soltar, no mesmo passo.
      setTimeout(() => {
        if (held) return
        window.removeEventListener('contextmenu', swallowMenu, true)
        panning.value = false
      })
    }
    // Quando o ponteiro passa a chegar à tela, o aviso atrasado do frame repetiria um trecho já andado.
    held = { stop, moveBy: (dx, dy) => { if (!ownsPointer) moveBy(dx, dy) } }
    window.addEventListener('contextmenu', swallowMenu, true)
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', stop)
    window.addEventListener('pointercancel', stop)
    window.addEventListener('blur', stop)
  }

  // Na fase de captura do canvas: vale também sobre títulos, comentários e caixas que param o evento.
  function onPointerDown(event: PointerEvent): void {
    if (!pansWith(event)) return
    const { button, pointerId } = event
    if (button !== RIGHT_BUTTON) event.preventDefault()
    // Com a captura, o soltar chega aqui mesmo com o cursor sobre um iframe.
    const captor = event.currentTarget as HTMLElement
    captor.setPointerCapture(pointerId)
    hold(button, event.clientX, event.clientY, () => {
      if (captor.hasPointerCapture(pointerId)) captor.releasePointerCapture(pointerId)
    })
  }

  function onFramePan(gesture: FramePanGesture): void {
    if (gesture.phase === 'start') hold(gesture.button, gesture.clientX, gesture.clientY)
    else if (gesture.phase === 'move') held?.moveBy(gesture.dx, gesture.dy)
    else held?.stop()
  }

  // O ponto do palco sob o cursor fica parado: o palco escala a partir do canto, então o pan compensa.
  function zoomAt(clientX: number, clientY: number, deltaY: number): void {
    const before = zoomScale.value
    editor.zoomBy(deltaY < 0 ? WHEEL_ZOOM_STEP : -WHEEL_ZOOM_STEP)
    const after = zoomScale.value
    const rect = stage.value?.getBoundingClientRect()
    if (!rect || after === before) return
    panX.value += ((clientX - rect.left) / before) * (before - after)
    panY.value += ((clientY - rect.top) / before) * (before - after)
  }

  function onWheel(event: WheelEvent): void {
    event.preventDefault()
    if (event.ctrlKey || event.metaKey) zoomAt(event.clientX, event.clientY, event.deltaY)
    else panBy(-event.deltaX, -event.deltaY)
  }

  // Enquadra o palco inteiro na área visível, centralizado.
  function fitView(content: StageBounds): void {
    const viewport = stage.value?.parentElement
    if (!viewport || content.width <= 0 || content.height <= 0) return
    const { clientHeight } = viewport
    const clientWidth = viewport.clientWidth - editor.coveredRightPx
    const fit = Math.min(clientWidth / content.width, clientHeight / content.height, FIT_MAX_ZOOM)
    editor.zoom = clampZoom(Math.floor(fit * 100) / 100)
    panX.value = Math.max(0, (clientWidth - content.width * zoomScale.value) / 2) - content.x * zoomScale.value
    panY.value = Math.max(0, (clientHeight - content.height * zoomScale.value) / 2) - content.y * zoomScale.value
  }

  // Leva um ponto do palco (coordenadas sem zoom) para o canto superior esquerdo visível.
  function focusStagePoint(x: number, y: number): void {
    panX.value = FOCUS_MARGIN_PX - x * zoomScale.value
    panY.value = FOCUS_MARGIN_PX - y * zoomScale.value
  }

  return { panX, panY, zoomScale, panning, panBy, onPointerDown, onFramePan, onWheel, zoomAt, fitView, focusStagePoint }
}
