export const ESTIMATED_ITEM_HEIGHT = 88
export const DEFAULT_ITEM_GAP = 8
export const DEFAULT_OVERSCAN_PX = 600
export const DEFAULT_VIEWPORT_HEIGHT = 800

export interface VirtualWindowOptions {
  listOffsetTop?: number
  gap?: number
  estimatedHeight?: number
  overscanPx?: number
  pinToEnd?: boolean
}

export interface VirtualWindow {
  startIndex: number
  endIndex: number
  paddingTop: number
  paddingBottom: number
  totalHeight: number
  offsets: number[]
}

export function computeVirtualWindow(
  keys: readonly string[],
  heights: ReadonlyMap<string, number>,
  scrollTop: number,
  viewportHeight: number,
  options: VirtualWindowOptions = {},
): VirtualWindow {
  const count = keys.length
  if (count === 0) {
    return {
      startIndex: 0,
      endIndex: 0,
      paddingTop: 0,
      paddingBottom: 0,
      totalHeight: 0,
      offsets: [],
    }
  }

  const gap = options.gap ?? DEFAULT_ITEM_GAP
  const estimatedHeight = options.estimatedHeight ?? ESTIMATED_ITEM_HEIGHT
  const overscanPx = options.overscanPx ?? DEFAULT_OVERSCAN_PX
  const listOffsetTop = options.listOffsetTop ?? 0
  const effectiveViewport = viewportHeight > 0 ? viewportHeight : DEFAULT_VIEWPORT_HEIGHT

  const offsets = new Array<number>(count)
  const itemHeights = new Array<number>(count)
  let cursor = 0
  for (let i = 0; i < count; i += 1) {
    offsets[i] = cursor
    const h = heights.get(keys[i]!) ?? estimatedHeight
    itemHeights[i] = h
    cursor += h + (i < count - 1 ? gap : 0)
  }
  const totalHeight = cursor

  const localScrollTop = options.pinToEnd
    ? Math.max(0, totalHeight - effectiveViewport)
    : Math.max(0, scrollTop - listOffsetTop)
  const minY = Math.max(0, localScrollTop - overscanPx)
  const maxY = localScrollTop + effectiveViewport + overscanPx

  // Binary search for the first item whose bottom edge reaches minY.
  let lo = 0
  let hi = count - 1
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (offsets[mid]! + itemHeights[mid]! < minY) {
      lo = mid + 1
    } else {
      hi = mid
    }
  }
  const startIndex = lo

  // Binary search for the first item whose top edge is past maxY.
  lo = startIndex + 1
  hi = count
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (offsets[mid]! <= maxY) {
      lo = mid + 1
    } else {
      hi = mid
    }
  }
  const endIndex = lo

  const paddingTop = offsets[startIndex]!
  const lastIndex = endIndex - 1
  const lastBottom = offsets[lastIndex]! + itemHeights[lastIndex]!
  const paddingBottom = Math.max(0, totalHeight - lastBottom)

  return {
    startIndex,
    endIndex,
    paddingTop,
    paddingBottom,
    totalHeight,
    offsets,
  }
}
