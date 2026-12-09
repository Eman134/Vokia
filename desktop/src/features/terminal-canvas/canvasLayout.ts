import type { BacklogColumn, BacklogItem } from '../backlog/backlogTypes'

export const DEFAULT_TASK_W = 410
export const DEFAULT_TASK_H = 340
export const DEFAULT_TERM_W = 520
export const DEFAULT_TERM_H = 400
export const MIN_TERM_W = 380
export const MIN_TERM_H = 260
export const TASK_GAP_X = 220
export const TASK_GAP_Y = 150
export const COLLISION_GAP = 36
export const CANVAS_ORIGIN_X = 64
export const CANVAS_ORIGIN_Y = 136
export const MIN_CANVAS_X = 24
export const MIN_CANVAS_Y = 112

const LEGACY_DEFAULT_TERM_W = 416
const LEGACY_DEFAULT_TERM_H = 306

export const CANVAS_VISIBLE_COLUMNS: ReadonlySet<BacklogColumn> = new Set<BacklogColumn>([
  'Ready',
  'In progress',
  'In review',
])

export interface CanvasPoint {
  x: number
  y: number
}

export interface CanvasRect {
  x: number
  y: number
  w: number
  h: number
}

export function isCanvasVisibleTask(item: Pick<BacklogItem, 'parent' | 'column'>): boolean {
  if (item.parent) return false
  if (!item.column) return false
  return CANVAS_VISIBLE_COLUMNS.has(item.column)
}

function normalizeText(value: string): string {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim()
}

export function matchesCanvasSearch(
  item: Pick<BacklogItem, 'id' | 'publicId' | 'title' | 'description' | 'column'>,
  agentNames: readonly string[],
  rawQuery: string,
): boolean {
  const query = normalizeText(rawQuery)
  if (!query) return true
  const haystack = [
    item.title,
    item.id,
    item.publicId ?? '',
    item.column ?? '',
    item.description ?? '',
    ...agentNames,
  ]
    .map(normalizeText)
    .join(' ')
  return haystack.includes(query)
}

export function defaultTaskPosition(index: number): CanvasPoint {
  const col = index % 3
  const row = Math.floor(index / 3)
  return {
    x: CANVAS_ORIGIN_X + col * (DEFAULT_TASK_W + TASK_GAP_X),
    y: CANVAS_ORIGIN_Y + row * (DEFAULT_TASK_H + TASK_GAP_Y),
  }
}

export function rectsOverlap(a: CanvasRect, b: CanvasRect, gap = COLLISION_GAP): boolean {
  return !(
    a.x + a.w + gap <= b.x ||
    b.x + b.w + gap <= a.x ||
    a.y + a.h + gap <= b.y ||
    b.y + b.h + gap <= a.y
  )
}

export function findNonCollidingPosition(
  desired: CanvasPoint,
  size: { w: number; h: number },
  occupied: readonly CanvasRect[],
  gap = COLLISION_GAP,
): CanvasPoint {
  const clampedStart: CanvasPoint = {
    x: Math.max(MIN_CANVAS_X, Math.round(desired.x)),
    y: Math.max(MIN_CANVAS_Y, Math.round(desired.y)),
  }

  const fits = (x: number, y: number): boolean => {
    if (x < MIN_CANVAS_X || y < MIN_CANVAS_Y) return false
    const candidate: CanvasRect = { x, y, w: size.w, h: size.h }
    return !occupied.some((rect) => rectsOverlap(candidate, rect, gap))
  }

  if (fits(clampedStart.x, clampedStart.y)) {
    return clampedStart
  }

  const stepX = Math.round(size.w * 0.5)
  const stepY = Math.round(size.h * 0.5)

  for (let ring = 1; ring <= 16; ring += 1) {
    const candidates: CanvasPoint[] = []
    for (let dx = -ring; dx <= ring; dx += 1) {
      candidates.push({ x: clampedStart.x + dx * stepX, y: clampedStart.y + ring * stepY })
      candidates.push({ x: clampedStart.x + dx * stepX, y: clampedStart.y - ring * stepY })
    }
    for (let dy = -ring + 1; dy <= ring - 1; dy += 1) {
      candidates.push({ x: clampedStart.x + ring * stepX, y: clampedStart.y + dy * stepY })
      candidates.push({ x: clampedStart.x - ring * stepX, y: clampedStart.y + dy * stepY })
    }

    candidates.sort((a, b) => {
      const da = Math.hypot(a.x - clampedStart.x, a.y - clampedStart.y)
      const db = Math.hypot(b.x - clampedStart.x, b.y - clampedStart.y)
      return da - db
    })

    for (const candidate of candidates) {
      if (fits(candidate.x, candidate.y)) {
        return candidate
      }
    }
  }

  // Fallback seguro abaixo de todos os elementos existentes.
  const maxBottom = occupied.reduce((acc, rect) => Math.max(acc, rect.y + rect.h), MIN_CANVAS_Y)
  return { x: clampedStart.x, y: maxBottom + gap }
}

export function resolveTaskPositions(
  taskIds: readonly string[],
  savedPositions: Readonly<Record<string, CanvasPoint>>,
): Record<string, CanvasPoint> {
  const resolved: Record<string, CanvasPoint> = {}
  const occupied: CanvasRect[] = []

  taskIds.forEach((taskId, index) => {
    const desired = savedPositions[taskId] ?? defaultTaskPosition(index)
    const pos = findNonCollidingPosition(desired, { w: DEFAULT_TASK_W, h: DEFAULT_TASK_H }, occupied)
    resolved[taskId] = pos
    occupied.push({ x: pos.x, y: pos.y, w: DEFAULT_TASK_W, h: DEFAULT_TASK_H })
  })

  return resolved
}

export interface TerminalPlacementInput {
  key: string
  taskPos: CanvasPoint
  agentIndex: number
  agentCount: number
}

export interface SavedTerminalRect {
  x: number
  y: number
  w?: number
  h?: number
  customSize?: boolean
}

function resolvedTerminalSize(saved?: SavedTerminalRect): { w: number; h: number } {
  if (!saved) return { w: DEFAULT_TERM_W, h: DEFAULT_TERM_H }
  const isLegacyUntouched =
    saved.customSize !== true && saved.w === LEGACY_DEFAULT_TERM_W && saved.h === LEGACY_DEFAULT_TERM_H
  if (isLegacyUntouched) {
    return { w: DEFAULT_TERM_W, h: DEFAULT_TERM_H }
  }
  return {
    w: saved.w ?? DEFAULT_TERM_W,
    h: saved.h ?? DEFAULT_TERM_H,
  }
}

export function resolveTerminalRects(
  taskPositions: Readonly<Record<string, CanvasPoint>>,
  terminals: readonly TerminalPlacementInput[],
  savedRects: Readonly<Record<string, SavedTerminalRect>>,
): Record<string, CanvasRect> {
  const occupied: CanvasRect[] = Object.values(taskPositions).map((pos) => ({
    x: pos.x,
    y: pos.y,
    w: DEFAULT_TASK_W,
    h: DEFAULT_TASK_H,
  }))

  const resolved: Record<string, CanvasRect> = {}

  for (const term of terminals) {
    const saved = savedRects[term.key]
    const { w, h } = resolvedTerminalSize(saved)
    const colOffset = (term.agentIndex % 2) * (w + COLLISION_GAP)
    const rowOffset = Math.floor(term.agentIndex / 2) * (h + COLLISION_GAP)
    const desired: CanvasPoint = saved
      ? { x: saved.x, y: saved.y }
      : {
          x: Math.max(MIN_CANVAS_X, term.taskPos.x + colOffset - (term.agentCount > 1 ? 36 : 0)),
          y: term.taskPos.y + DEFAULT_TASK_H + COLLISION_GAP + 24 + rowOffset,
        }

    const pos = findNonCollidingPosition(desired, { w, h }, occupied)
    const rect: CanvasRect = { x: pos.x, y: pos.y, w, h }
    resolved[term.key] = rect
    occupied.push(rect)
  }

  return resolved
}

export interface FitCameraOptions {
  viewportW: number
  viewportH: number
  minScale: number
  maxAutoScale: number
  padLeft?: number
  padRight?: number
  padTop?: number
  padBottom?: number
}

export function computeFitCamera(
  rects: readonly CanvasRect[],
  options: FitCameraOptions,
): { x: number; y: number; scale: number } {
  const {
    viewportW,
    viewportH,
    minScale,
    maxAutoScale,
    padLeft = 48,
    padRight = 48,
    padTop = 104,
    padBottom = 76,
  } = options

  if (rects.length === 0 || viewportW <= 0 || viewportH <= 0) {
    return { x: 24, y: 16, scale: 1 }
  }

  let minX = Number.POSITIVE_INFINITY
  let minY = Number.POSITIVE_INFINITY
  let maxX = Number.NEGATIVE_INFINITY
  let maxY = Number.NEGATIVE_INFINITY

  for (const rect of rects) {
    minX = Math.min(minX, rect.x)
    minY = Math.min(minY, rect.y)
    maxX = Math.max(maxX, rect.x + rect.w)
    maxY = Math.max(maxY, rect.y + rect.h)
  }

  const contentW = Math.max(1, maxX - minX)
  const contentH = Math.max(1, maxY - minY)
  const availW = Math.max(120, viewportW - padLeft - padRight)
  const availH = Math.max(120, viewportH - padTop - padBottom)
  const rawScale = Math.min(availW / contentW, availH / contentH)
  const scale = Math.min(maxAutoScale, Math.max(minScale, +rawScale.toFixed(2)))

  const x = Math.round(padLeft + (availW - contentW * scale) / 2 - minX * scale)
  const y = Math.round(padTop + (availH - contentH * scale) / 2 - minY * scale)
  return { x, y, scale }
}
