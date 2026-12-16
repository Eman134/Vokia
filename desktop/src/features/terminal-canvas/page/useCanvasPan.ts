import { onUnmounted, ref, type Ref } from 'vue'
import type { CanvasCamera } from './useCanvasCamera'

const WHEEL_ZOOM_STEP = 0.08
const PAN_BUTTONS = new Set([0, 1])
const SELECTABLE_TARGET_SELECTOR = 'input, textarea, select, [data-terminal-selectable]'
const CANVAS_ITEM_SELECTOR = '[data-canvas-task-id], [data-canvas-terminal-key], [data-canvas-chrome]'
const MIDDLE_BUTTON_IGNORED_SELECTOR = 'input, textarea, select, button'
const SCROLLABLE_SELECTOR = '.overflow-y-auto'

export function clearBrowserSelection(): void {
  window.getSelection()?.removeAllRanges()
}

function isSelectableTarget(target: EventTarget | null): boolean {
  const element = target instanceof Element ? target : target instanceof Node ? target.parentElement : null
  return Boolean(element?.closest(SELECTABLE_TARGET_SELECTOR))
}

// Arrastar o fundo (botão esquerdo) ou qualquer ponto (botão do meio) move a câmera; a roda dá zoom.
export function useCanvasPan(viewport: Ref<HTMLElement | null>, camera: CanvasCamera, isInteracting: () => boolean) {
  const panning = ref(false)
  let panStart: { x: number; y: number; cx: number; cy: number; pointerId: number } | null = null

  function onMouseDown(event: MouseEvent): void {
    if (!PAN_BUTTONS.has(event.button) || isSelectableTarget(event.target)) return
    const focused = document.activeElement
    if (focused instanceof HTMLElement && focused.matches('input, textarea, select') && !(event.target as HTMLElement | null)?.closest('button')) focused.blur()
    event.preventDefault()
  }

  function onSelectStart(event: Event): void {
    if (isInteracting() || !isSelectableTarget(event.target)) event.preventDefault()
  }

  function onPointerDown(event: PointerEvent): void {
    if (!PAN_BUTTONS.has(event.button)) return
    const target = event.target as HTMLElement | null
    if (event.button === 0 && target?.closest(CANVAS_ITEM_SELECTOR)) return
    if (event.button === 1 && target?.closest(MIDDLE_BUTTON_IGNORED_SELECTOR)) return
    event.preventDefault()
    clearBrowserSelection()
    panning.value = true
    panStart = { x: event.clientX, y: event.clientY, cx: camera.camX.value, cy: camera.camY.value, pointerId: event.pointerId }
    try {
      viewport.value?.setPointerCapture(event.pointerId)
    } catch {
      // Alguns ambientes sintéticos não suportam pointer capture.
    }
  }

  function onPointerMove(event: PointerEvent): void {
    if (!panning.value || !panStart) return
    camera.camX.value = panStart.cx + (event.clientX - panStart.x)
    camera.camY.value = panStart.cy + (event.clientY - panStart.y)
  }

  function onPointerUp(): void {
    if (panStart !== null) {
      try {
        if (viewport.value?.hasPointerCapture(panStart.pointerId)) viewport.value.releasePointerCapture(panStart.pointerId)
      } catch {
        // Ignora se a captura já foi liberada pelo navegador.
      }
    }
    panning.value = false
    panStart = null
  }

  function onWheel(event: WheelEvent): void {
    if ((event.target as HTMLElement | null)?.closest(SCROLLABLE_SELECTOR) && !event.ctrlKey) return
    event.preventDefault()
    camera.zoomAt(event.deltaY < 0 ? WHEEL_ZOOM_STEP : -WHEEL_ZOOM_STEP, event.clientX, event.clientY)
  }

  onUnmounted(onPointerUp)

  return { panning, onMouseDown, onSelectStart, onPointerDown, onPointerMove, onPointerUp, onWheel }
}
