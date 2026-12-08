import type { BacklogColumn, BacklogItem } from '../backlog/backlogTypes'

export const DEFAULT_TASK_W = 344
export const DEFAULT_TASK_H = 310
export const DEFAULT_TERM_W = 416
export const DEFAULT_TERM_H = 306
export const TASK_GAP_X = 124
export const TASK_GAP_Y = 122
export const COLLISION_GAP = 32
export const CANVAS_ORIGIN_X = 64
export const CANVAS_ORIGIN_Y = 136
export const MIN_CANVAS_X = 24
export const MIN_CANVAS_Y = 112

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
    const w = saved?.w ?? DEFAULT_TERM_W
    const h = saved?.h ?? DEFAULT_TERM_H
    const colOffset = (term.agentIndex % 2) * (w + COLLISION_GAP)
    const rowOffset = Math.floor(term.agentIndex / 2) * (h + COLLISION_GAP)
    const desired: CanvasPoint = saved
      ? { x: saved.x, y: saved.y }
      : {
          x: Math.max(MIN_CANVAS_X, term.taskPos.x + colOffset - (term.agentCount > 1 ? 32 : 0)),
          y: term.taskPos.y + DEFAULT_TASK_H + COLLISION_GAP + 24 + rowOffset,
        }

    const pos = findNonCollidingPosition(desired, { w, h }, occupied)
    const rect: CanvasRect = { x: pos.x, y: pos.y, w, h }
    resolved[term.key] = rect
    occupied.push(rect)
  }

  return resolved
}
