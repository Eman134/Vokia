import { computed, ref, type Ref } from 'vue'
import type { StageBounds } from './prototypeLayout'
import { clampZoom, usePrototypeEditor, ZOOM_MAX, ZOOM_MIN } from './usePrototypeEditor'

const WHEEL_ZOOM_STEP = 0.1
const NO_PAN_SELECTOR = '[data-no-pan]'
const FOCUS_MARGIN_PX = 48
// Ajustar nunca amplia além do tamanho real: telas pequenas ficam em 100%.
const FIT_MAX_ZOOM = 1
const PRIMARY_BUTTON_MASK = 1
const MIDDLE_BUTTON_MASK = 4

// O botão do meio sempre move a tela; o esquerdo só na ferramenta Mão. A roda move a tela e Ctrl/⌘ + roda dá zoom em
// torno do cursor; sobre um frame a roda rola o conteúdo dele e só o zoom é repassado pela ponte do iframe.
export function useCanvasCamera(stage: Ref<HTMLElement | undefined>) {
  const editor = usePrototypeEditor()
  const panX = ref(0)
  const panY = ref(0)
  const zoomScale = computed(() => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, editor.zoom)))

  function panBy(dx: number, dy: number): void {
    panX.value += dx
    panY.value += dy
  }

  function onPointerDown(event: PointerEvent): void {
    const pans = event.button === 1 || (event.button === 0 && editor.tool === 'pan')
    if (!pans) return
    if (event.button === 0 && (event.target as HTMLElement).closest(NO_PAN_SELECTOR)) return
    event.preventDefault()
    // Com a captura, o soltar chega aqui mesmo com o cursor sobre um iframe.
    const captor = event.currentTarget as HTMLElement
    captor.setPointerCapture(event.pointerId)
    const heldMask = event.button === 1 ? MIDDLE_BUTTON_MASK : PRIMARY_BUTTON_MASK
    let lastX = event.clientX
    let lastY = event.clientY
    const stop = () => {
      if (captor.hasPointerCapture(event.pointerId)) captor.releasePointerCapture(event.pointerId)
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', stop)
      window.removeEventListener('pointercancel', stop)
      window.removeEventListener('blur', stop)
    }
    // Soltar o botão sobre um iframe (ou fora da janela) não entrega o pointerup aqui: o `buttons` do movimento seguinte decide.
    function onMove(e: PointerEvent): void {
      if ((e.buttons & heldMask) === 0) {
        stop()
        return
      }
      panBy(e.clientX - lastX, e.clientY - lastY)
      lastX = e.clientX
      lastY = e.clientY
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', stop)
    window.addEventListener('pointercancel', stop)
    window.addEventListener('blur', stop)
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

  return { panX, panY, zoomScale, panBy, onPointerDown, onWheel, zoomAt, fitView, focusStagePoint }
}
