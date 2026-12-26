import { onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'
import type { TourCardSide, TourStep } from './tourSteps'

interface Point {
  left: number
  top: number
}
interface Size {
  width: number
  height: number
}
export type Box = Point & Size

const CARD_GAP = 16
const WINDOW_MARGIN = 12
// O alvo muda de lugar sem evento próprio (ilha animada, painel aberto, troca de página): a posição é relida em intervalos.
const TRACK_INTERVAL_MS = 120
const SIDES: readonly TourCardSide[] = ['right', 'left', 'below', 'above']

function visibleBox(selectors: readonly string[]): Box | null {
  for (const selector of selectors) {
    for (const element of document.querySelectorAll(selector)) {
      const { left, top, width, height } = element.getBoundingClientRect()
      if (width > 0 && height > 0) return { left, top, width, height }
    }
  }
  return null
}

function clamp(value: number, limit: number): number {
  return Math.max(WINDOW_MARGIN, Math.min(value, limit))
}

// Primeiro lado, a partir do preferido, em que o cartão cabe sem cobrir o alvo; null quando não cabe em nenhum.
function placeCard(target: Box, card: Size, preferred: TourCardSide): Point | null {
  const maxLeft = window.innerWidth - card.width - WINDOW_MARGIN
  const maxTop = window.innerHeight - card.height - WINDOW_MARGIN
  const alignedTop = clamp(target.top, maxTop)
  const centeredLeft = clamp(target.left + (target.width - card.width) / 2, maxLeft)
  const spots: Record<TourCardSide, Point> = {
    right: { left: target.left + target.width + CARD_GAP, top: alignedTop },
    left: { left: target.left - card.width - CARD_GAP, top: alignedTop },
    below: { left: centeredLeft, top: target.top + target.height + CARD_GAP },
    above: { left: centeredLeft, top: target.top - card.height - CARD_GAP },
  }
  const fits = ({ left, top }: Point): boolean => left >= WINDOW_MARGIN && left <= maxLeft && top >= WINDOW_MARGIN && top <= maxTop
  return [preferred, ...SIDES].map((side) => spots[side]).find(fits) ?? null
}

function samePlace<T extends Point>(left: T | null, right: T | null): boolean {
  return JSON.stringify(left) === JSON.stringify(right)
}

// Acompanha o elemento destacado pela etapa e posiciona o cartão ao lado dele.
export function useTourPlacement(step: () => TourStep | null, card: Ref<HTMLElement | null>) {
  const highlight = ref<Box | null>(null)
  const position = ref<Point | null>(null)
  let timer: ReturnType<typeof setInterval> | undefined

  function update(): void {
    const current = step()
    const target = current ? visibleBox(current.targets) : null
    const size = card.value ? { width: card.value.offsetWidth, height: card.value.offsetHeight } : null
    const spot = current && target && size ? placeCard(target, size, current.side) : null
    if (!samePlace(highlight.value, target)) highlight.value = target
    if (!samePlace(position.value, spot)) position.value = spot
  }

  function stopTracking(): void {
    clearInterval(timer)
    timer = undefined
  }

  watch(
    step,
    (current) => {
      stopTracking()
      update()
      if (current) timer = setInterval(update, TRACK_INTERVAL_MS)
    },
    { immediate: true, flush: 'post' },
  )
  onMounted(() => window.addEventListener('resize', update))
  onBeforeUnmount(() => {
    stopTracking()
    window.removeEventListener('resize', update)
  })

  return { highlight, position }
}
