import { computed, ref } from 'vue'
import { usePrototypeEditor, ZOOM_MAX, ZOOM_MIN, ZOOM_RESET } from './usePrototypeEditor'

const WHEEL_ZOOM_STEP = 0.1
const NO_PAN_SELECTOR = '[data-no-pan]'
const FOCUS_MARGIN_PX = 48

// Arrastar com o botão esquerdo (ou do meio) move a tela; Ctrl/⌘ + roda dá zoom.
export function useCanvasCamera() {
  const editor = usePrototypeEditor()
  const panX = ref(0)
  const panY = ref(0)
  const zoomScale = computed(() => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, editor.zoom)))

  function panBy(dx: number, dy: number): void {
    panX.value += dx
    panY.value += dy
  }

  function onPointerDown(event: PointerEvent): void {
    if (event.button !== 0 && event.button !== 1) return
    if ((event.target as HTMLElement).closest(NO_PAN_SELECTOR)) return
    event.preventDefault()
    let lastX = event.clientX
    let lastY = event.clientY
    const onMove = (e: PointerEvent) => {
      panBy(e.clientX - lastX, e.clientY - lastY)
      lastX = e.clientX
      lastY = e.clientY
    }
    const onUp = () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
  }

  function onWheel(event: WheelEvent): void {
    if (!event.ctrlKey && !event.metaKey) return
    event.preventDefault()
    editor.zoomBy(event.deltaY < 0 ? WHEEL_ZOOM_STEP : -WHEEL_ZOOM_STEP)
  }

  function resetCamera(): void {
    panX.value = 0
    panY.value = 0
    editor.zoom = ZOOM_RESET
  }

  // Leva um ponto do palco (coordenadas sem zoom) para o canto superior esquerdo visível.
  function focusStagePoint(x: number, y: number): void {
    panX.value = FOCUS_MARGIN_PX - x * zoomScale.value
    panY.value = FOCUS_MARGIN_PX - y * zoomScale.value
  }

  return { panX, panY, zoomScale, panBy, onPointerDown, onWheel, resetCamera, focusStagePoint }
}
