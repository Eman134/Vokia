import { computed, ref, type Ref } from 'vue'

interface TooltipPosition {
  x: number
  y: number
  wrapperWidth: number
  placeBelow: boolean
}

export interface FloatingTooltipOptions {
  // Distância das bordas do gráfico a partir da qual o balão deixa de ficar centrado no ponto.
  edgeMargin: number
  offsetY: number
  // Perto do topo o balão abre para baixo, para não sair do gráfico.
  topThreshold: number
}

function tooltipStyle(pos: TooltipPosition, options: FloatingTooltipOptions): Record<string, string> {
  const top = `${pos.y}px`
  const translateY = pos.placeBelow ? `${options.offsetY}px` : `calc(-100% - ${options.offsetY}px)`
  if (pos.x < options.edgeMargin) {
    return { left: `${Math.max(0, pos.x - 12)}px`, top, transform: `translate(0, ${translateY})` }
  }
  if (pos.wrapperWidth - pos.x < options.edgeMargin) {
    return { right: `${Math.max(0, pos.wrapperWidth - pos.x - 12)}px`, top, transform: `translate(0, ${translateY})` }
  }
  return { left: `${pos.x}px`, top, transform: `translate(-50%, ${translateY})` }
}

// Balão que segue o ponteiro (ou um elemento) dentro do contêiner `wrapper` do gráfico.
export function useFloatingTooltip<T>(wrapper: Ref<HTMLElement | null>, options: FloatingTooltipOptions) {
  const hovered = ref<T | null>(null) as Ref<T | null>
  const position = ref<TooltipPosition | null>(null)

  function place(item: T, x: number, y: number, wrapperWidth: number): void {
    hovered.value = item
    position.value = { x, y, wrapperWidth, placeBelow: y < options.topThreshold }
  }

  function showAtPointer(item: T, event: MouseEvent): void {
    const rect = wrapper.value?.getBoundingClientRect()
    if (rect) place(item, event.clientX - rect.left, event.clientY - rect.top, rect.width)
  }

  function showAtElement(item: T, event: MouseEvent): void {
    const rect = wrapper.value?.getBoundingClientRect()
    const target = (event.currentTarget as Element | null)?.getBoundingClientRect()
    if (!rect || !target) return
    place(item, target.left - rect.left + target.width / 2, target.top - rect.top + target.height / 2, rect.width)
  }

  function hide(): void {
    hovered.value = null
    position.value = null
  }

  const style = computed(() => (position.value ? tooltipStyle(position.value, options) : {}))

  const visible = computed(() => hovered.value !== null && position.value !== null)

  return { hovered, visible, style, showAtPointer, showAtElement, hide }
}
