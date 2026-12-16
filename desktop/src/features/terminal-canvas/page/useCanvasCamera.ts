import { computed, ref, type Ref } from 'vue'
import { computeFitCamera, DEFAULT_TASK_W, type CanvasPoint, type CanvasRect } from '../canvasLayout'

const HOME = { x: 24, y: 16 }
const DEFAULT_SCALE = 1
const MIN_SCALE = 0.4
const MAX_SCALE = 1.8
const MAX_AUTO_FIT_SCALE = 1.15
const OVERVIEW_THRESHOLD = 0.56
const SCALE_DECIMALS = 2
// Centralizar deixa o cartão logo abaixo do cabeçalho e da barra de ferramentas.
const CENTERED_TOP_PX = 112
const FALLBACK_LEFT_PX = 80
const FALLBACK_TOP_PX = 110

export function useCanvasCamera(viewport: Ref<HTMLElement | null>) {
  const camX = ref(HOME.x)
  const camY = ref(HOME.y)
  const camScale = ref(DEFAULT_SCALE)
  const isOverview = computed(() => camScale.value < OVERVIEW_THRESHOLD)

  function centerOn(position: CanvasPoint): void {
    const element = viewport.value
    if (element && element.clientWidth > 0) {
      camX.value = Math.round(element.clientWidth / 2 - (position.x + DEFAULT_TASK_W / 2) * camScale.value)
      camY.value = Math.round(CENTERED_TOP_PX - position.y * camScale.value)
      return
    }
    camX.value = Math.round(FALLBACK_LEFT_PX - position.x * camScale.value)
    camY.value = Math.round(FALLBACK_TOP_PX - position.y * camScale.value)
  }

  function fit(rects: readonly CanvasRect[]): void {
    const element = viewport.value
    if (!element || rects.length === 0) {
      camX.value = HOME.x
      camY.value = HOME.y
      camScale.value = DEFAULT_SCALE
      return
    }
    const fitted = computeFitCamera(rects, { viewportW: element.clientWidth, viewportH: element.clientHeight, minScale: MIN_SCALE, maxAutoScale: MAX_AUTO_FIT_SCALE })
    camX.value = fitted.x
    camY.value = fitted.y
    camScale.value = fitted.scale
  }

  // Sem âncora o zoom é pelo centro da tela; com ela (roda do mouse), o ponto sob o cursor fica parado.
  function zoomAt(delta: number, anchorClientX?: number, anchorClientY?: number): void {
    const clamped = Math.min(MAX_SCALE, Math.max(MIN_SCALE, +(camScale.value + delta).toFixed(SCALE_DECIMALS)))
    const element = viewport.value
    if (!element || clamped === camScale.value) {
      camScale.value = clamped
      return
    }
    const bounds = element.getBoundingClientRect()
    const px = anchorClientX !== undefined ? anchorClientX - bounds.left : bounds.width / 2
    const py = anchorClientY !== undefined ? anchorClientY - bounds.top : bounds.height / 2
    const worldX = (px - camX.value) / camScale.value
    const worldY = (py - camY.value) / camScale.value
    camScale.value = clamped
    camX.value = Math.round(px - worldX * clamped)
    camY.value = Math.round(py - worldY * clamped)
  }

  return { camX, camY, camScale, isOverview, centerOn, fit, zoomAt }
}

export type CanvasCamera = ReturnType<typeof useCanvasCamera>
