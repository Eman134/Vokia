import { computed, onMounted, onUnmounted, ref, watch, type Ref } from 'vue'
import {
  clampView,
  contentFitsView,
  frameContent,
  visibleSize,
  ZOOM_MIN,
  ZOOM_STEP,
  zoomAt,
  type FlowPoint,
  type FlowLayout,
  type FlowView,
} from '../flowGraph'

interface ViewportElements {
  svg: Ref<SVGSVGElement | null>
  container: Ref<HTMLDivElement | null>
  layout: Ref<FlowLayout>
  // Durante um gesto a visão fica parada; ao soltar ela acompanha o desenho.
  isGestureActive: () => boolean
}

export function useFlowViewport({ svg, container, layout, isGestureActive }: ViewportElements) {
  const view = ref<FlowView>({ zoom: ZOOM_MIN, x: 0, y: 0 })
  // Proporção do container: a janela de visão tem a mesma proporção, então o desenho cobre a tela inteira.
  const aspect = ref(1)
  // Enquadramento só acompanha a largura do container e só enquanto o usuário não mexeu na visão.
  let zoomTouched = false
  let lastWidth = 0

  const viewSize = computed(() => visibleSize(view.value.zoom))
  const viewWidth = computed(() => viewSize.value * aspect.value)
  const viewBox = computed(() => `${view.value.x} ${view.value.y} ${viewWidth.value} ${viewSize.value}`)

  // Mudança de altura (ex.: a barra de Organizar aparecendo) não reenquadra; adicionar ou mover nós também não.
  const resizeObserver = new ResizeObserver(([entry]) => {
    if (!entry) return
    const { width, height } = entry.contentRect
    aspect.value = height > 0 ? width / height : 1
    if (zoomTouched || width === lastWidth) return
    lastWidth = width
    view.value = frameContent(layout.value, aspect.value)
  })

  // Coordenadas do desenho (já descontando zoom e pan): o getScreenCTM leva o viewBox em conta.
  function canvasPoint(clientX: number, clientY: number): FlowPoint | null {
    const element = svg.value
    const matrix = element?.getScreenCTM()
    if (!element || !matrix) return null
    const point = element.createSVGPoint()
    point.x = clientX
    point.y = clientY
    const local = point.matrixTransform(matrix.inverse())
    return { x: local.x, y: local.y }
  }

  // Deslocamento da visão em unidades do desenho: 1px de tela vale viewSize/largura do svg.
  function panBy(clientDx: number, clientDy: number): void {
    const element = svg.value
    if (!element) return
    const rect = element.getBoundingClientRect()
    zoomTouched = true
    view.value = clampView(
      {
        zoom: view.value.zoom,
        x: view.value.x - clientDx / (rect.width / viewWidth.value),
        y: view.value.y - clientDy / (rect.height / viewSize.value),
      },
      aspect.value,
    )
  }

  // Zoom com a roda, ancorado no cursor; dentro da faixa de zoom da área fixa.
  function onWheel(event: WheelEvent): void {
    event.preventDefault()
    const anchor = canvasPoint(event.clientX, event.clientY)
    if (!anchor) return
    zoomTouched = true
    view.value = zoomAt(view.value, event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP, anchor, aspect.value)
  }

  function zoomFromCentre(factor: number): void {
    const current = view.value
    zoomTouched = true
    view.value = zoomAt(current, factor, { x: current.x + viewWidth.value / 2, y: current.y + viewSize.value / 2 }, aspect.value)
  }

  // Volta a enquadrar nós, início e fim, como no zoom inicial.
  function recentre(): void {
    zoomTouched = false
    view.value = frameContent(layout.value, aspect.value)
  }

  function keepContentInView(): void {
    if (!contentFitsView(layout.value, view.value, aspect.value)) view.value = frameContent(layout.value, aspect.value)
  }

  watch(layout, () => {
    if (!isGestureActive()) keepContentInView()
  })
  onMounted(() => {
    if (container.value) resizeObserver.observe(container.value)
  })
  onUnmounted(() => resizeObserver.disconnect())

  return { viewBox, canvasPoint, panBy, onWheel, zoomFromCentre, recentre, keepContentInView }
}

export type FlowViewport = ReturnType<typeof useFlowViewport>
