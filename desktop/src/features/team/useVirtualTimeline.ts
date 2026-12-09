import { computed, nextTick, onMounted, onUnmounted, ref, watch, type ComputedRef, type Ref } from 'vue'
import {
  computeVirtualWindow,
  DEFAULT_ITEM_GAP,
  DEFAULT_OVERSCAN_PX,
  ESTIMATED_ITEM_HEIGHT,
  type VirtualWindow,
} from './virtualTimeline'

const MAX_CACHED_HEIGHTS = 2000
const HEIGHT_CHANGE_EPSILON_PX = 0.5
const DEFAULT_LOAD_OLDER_THRESHOLD_PX = 240

export interface UseVirtualTimelineOptions {
  gap?: number
  estimatedHeight?: number
  overscanPx?: number
  loadOlderThresholdPx?: number
  onNearTop?: () => void
}

export function useVirtualTimeline<T extends { key: string }>(
  items: ComputedRef<readonly T[]>,
  scroller: Ref<HTMLElement | null>,
  listEl: Ref<HTMLElement | null>,
  followingEnd: Ref<boolean>,
  options: UseVirtualTimelineOptions = {},
) {
  const gap = options.gap ?? DEFAULT_ITEM_GAP
  const estimatedHeight = options.estimatedHeight ?? ESTIMATED_ITEM_HEIGHT
  const overscanPx = options.overscanPx ?? DEFAULT_OVERSCAN_PX
  const loadOlderThresholdPx = options.loadOlderThresholdPx ?? DEFAULT_LOAD_OLDER_THRESHOLD_PX

  const heights = new Map<string, number>()
  const measureVersion = ref(0)
  const scrollTop = ref(0)
  const viewportHeight = ref(0)
  const listOffsetTop = ref(0)

  let pendingMeasureBump = false
  let pendingCompensationDelta = 0
  let pendingCompensationFlush = false
  let unmounted = false
  let rafId: number | null = null
  let itemObserver: ResizeObserver | null = null
  let scrollerObserver: ResizeObserver | null = null
  const elementToKey = new WeakMap<Element, string>()
  const keyToElement = new Map<string, Element>()

  const keys = computed(() => items.value.map((item) => item.key))
  const indexByKey = computed(() => new Map(keys.value.map((key, index) => [key, index])))

  const virtualWindow = computed<VirtualWindow>(() => {
    void measureVersion.value
    return computeVirtualWindow(keys.value, heights, scrollTop.value, viewportHeight.value, {
      listOffsetTop: listOffsetTop.value,
      gap,
      estimatedHeight,
      overscanPx,
      pinToEnd: followingEnd.value,
    })
  })

  const visibleItems = computed<readonly T[]>(() => {
    const win = virtualWindow.value
    return items.value.slice(win.startIndex, win.endIndex)
  })

  function scheduleMeasureBump(): void {
    if (pendingMeasureBump || unmounted) return
    pendingMeasureBump = true
    const flush = () => {
      pendingMeasureBump = false
      rafId = null
      if (unmounted) return
      measureVersion.value += 1
      if (followingEnd.value && scroller.value) {
        void nextTick(() => {
          const el = scroller.value
          if (!unmounted && followingEnd.value && el) {
            el.scrollTop = el.scrollHeight
            scrollTop.value = el.scrollTop
          }
        })
      }
    }
    if (typeof requestAnimationFrame === 'function') {
      rafId = requestAnimationFrame(flush)
    } else {
      flush()
    }
  }

  function applyScrollCompensation(delta: number): void {
    const el = scroller.value
    if (delta === 0 || !el || followingEnd.value) return
    el.scrollTop += delta
    scrollTop.value = el.scrollTop
  }

  // Agrupa a compensação de vários itens montados no mesmo patch para não invalidar virtualWindow no meio do render.
  function scheduleScrollCompensation(delta: number): void {
    if (delta === 0 || unmounted) return
    pendingCompensationDelta += delta
    if (pendingCompensationFlush) return
    pendingCompensationFlush = true
    queueMicrotask(() => {
      pendingCompensationFlush = false
      const total = pendingCompensationDelta
      pendingCompensationDelta = 0
      if (!unmounted) {
        applyScrollCompensation(total)
      }
    })
  }

  function measureElementHeight(element: Element): number {
    return element.getBoundingClientRect().height
  }

  function updateMetrics(): void {
    const el = scroller.value
    if (!el) return
    scrollTop.value = el.scrollTop
    viewportHeight.value = el.clientHeight
    if (listEl.value) {
      listOffsetTop.value = listEl.value.offsetTop
    }
  }

  function onScroll(): void {
    const el = scroller.value
    if (!el) return
    scrollTop.value = el.scrollTop
    viewportHeight.value = el.clientHeight
    if (listEl.value) {
      listOffsetTop.value = listEl.value.offsetTop
    }
    if (el.scrollTop <= loadOlderThresholdPx && items.value.length > 0) {
      options.onNearTop?.()
    }
  }

  // Item acima do viewport que muda de altura empurra o conteúdo visível; devolve o quanto compensar no scroll.
  function recordHeight(key: string, height: number, scrollTopNow: number): number {
    const previous = heights.get(key)
    heights.set(key, height)
    if (followingEnd.value) return 0
    const index = indexByKey.value.get(key)
    if (index === undefined) return 0
    const itemTop = listOffsetTop.value + (virtualWindow.value.offsets[index] ?? 0)
    return itemTop < scrollTopNow ? height - (previous ?? estimatedHeight) : 0
  }

  function trimCacheIfNeeded(): void {
    if (heights.size <= MAX_CACHED_HEIGHTS) return
    const excess = heights.size - Math.floor(MAX_CACHED_HEIGHTS * 0.75)
    let removed = 0
    for (const key of heights.keys()) {
      heights.delete(key)
      removed += 1
      if (removed >= excess) break
    }
  }

  function observeItem(key: string, element: unknown): void {
    const prev = keyToElement.get(key)
    if (prev && prev !== element) {
      itemObserver?.unobserve(prev)
      keyToElement.delete(key)
    }
    if (element instanceof HTMLElement) {
      keyToElement.set(key, element)
      elementToKey.set(element, key)
      itemObserver?.observe(element)
      const measured = measureElementHeight(element)
      if (measured > 0 && Math.abs((heights.get(key) ?? -1) - measured) > HEIGHT_CHANGE_EPSILON_PX) {
        const el = scroller.value
        const delta = recordHeight(key, measured, el?.scrollTop ?? scrollTop.value)
        scheduleScrollCompensation(delta)
        trimCacheIfNeeded()
        scheduleMeasureBump()
      }
    }
  }

  async function scrollToIndex(index: number, align: 'center' | 'start' = 'center'): Promise<void> {
    const el = scroller.value
    if (!el || index < 0 || index >= items.value.length) return
    followingEnd.value = false
    const win = virtualWindow.value
    const itemTop = listOffsetTop.value + (win.offsets[index] ?? 0)
    const itemHeight = heights.get(keys.value[index]!) ?? estimatedHeight
    const targetTop =
      align === 'center'
        ? Math.max(0, itemTop - Math.max(0, el.clientHeight - itemHeight) / 2)
        : Math.max(0, itemTop)
    el.scrollTop = targetTop
    scrollTop.value = el.scrollTop
    await nextTick()
  }

  function syncScrollPosition(): void {
    const el = scroller.value
    if (!el) return
    scrollTop.value = el.scrollTop
    viewportHeight.value = el.clientHeight
  }

  onMounted(() => {
    updateMetrics()
    if (typeof ResizeObserver !== 'undefined') {
      itemObserver = new ResizeObserver((entries) => {
        let changed = false
        let aboveViewportDelta = 0
        const currentScrollTop = scroller.value?.scrollTop ?? scrollTop.value
        for (const entry of entries) {
          const key = elementToKey.get(entry.target)
          if (!key) continue
          const measured = measureElementHeight(entry.target)
          const boxHeight = measured > 0 ? measured : (entry.borderBoxSize?.[0]?.blockSize ?? entry.contentRect.height)
          if (boxHeight <= 0) continue
          const prevHeight = heights.get(key)
          if (prevHeight !== undefined && Math.abs(prevHeight - boxHeight) <= HEIGHT_CHANGE_EPSILON_PX) {
            continue
          }
          changed = true
          aboveViewportDelta += recordHeight(key, boxHeight, currentScrollTop)
        }
        applyScrollCompensation(aboveViewportDelta)
        if (changed) {
          trimCacheIfNeeded()
          scheduleMeasureBump()
        }
      })
      for (const element of keyToElement.values()) {
        itemObserver.observe(element)
      }

      scrollerObserver = new ResizeObserver(() => {
        updateMetrics()
      })
      if (scroller.value) {
        scrollerObserver.observe(scroller.value)
      }
    }
  })

  watch(scroller, (el, prev) => {
    if (prev) scrollerObserver?.unobserve(prev)
    if (el) {
      scrollerObserver?.observe(el)
      updateMetrics()
    }
  })

  onUnmounted(() => {
    unmounted = true
    pendingCompensationDelta = 0
    if (rafId !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(rafId)
      rafId = null
    }
    itemObserver?.disconnect()
    itemObserver = null
    scrollerObserver?.disconnect()
    scrollerObserver = null
    keyToElement.clear()
  })

  return {
    virtualWindow,
    visibleItems,
    onScroll,
    observeItem,
    scrollToIndex,
    syncScrollPosition,
  }
}
