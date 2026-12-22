import { DESIGN_FRAME_ID, type PrototypeFrame } from './prototypeTypes'

// Mesmo espaço que o backend usa ao posicionar frames novos (FRAME_GAP em commands/prototype/model.rs).
export const FRAME_GAP = 96
export const FRAME_GAP_Y = 88
// Altura da linha de título acima de cada frame (alça de arrasto + gap-2 até o iframe).
export const FRAME_HEADER_PX = 38
const STAGE_PADDING_PX = 48
const STAGE_BOTTOM_PADDING_PX = 144
const MAX_ROW_WIDTH_PX = 2400
const GO_TO_RE = /data-go-to\s*=\s*["']([^"']+)["']/g

export interface FramePosition {
  x: number
  y: number
}

interface PlacedBox {
  x: number
  y: number
  width: number
  height: number
}

function boxesOverlap(a: PlacedBox, b: PlacedBox, padX = 0, padY = 0): boolean {
  const aBottom = a.y + a.height + FRAME_HEADER_PX
  const bBottom = b.y + b.height + FRAME_HEADER_PX
  return a.x < b.x + b.width + padX && a.x + a.width + padX > b.x && a.y < bBottom + padY && aBottom > b.y - padY
}

function flowTargetsOf(frame: PrototypeFrame, validIds: Set<string>): string[] {
  const matches = Array.from((frame.html ?? '').matchAll(GO_TO_RE), (match) => match[1]!)
  return [...new Set(matches)].filter((id) => id !== frame.id && validIds.has(id))
}

// Ordena as telas em BFS seguindo links `data-go-to` para manter fluxos conectados lado a lado.
function orderScreensByFlow(screens: readonly PrototypeFrame[]): PrototypeFrame[] {
  if (screens.length <= 2) return [...screens]
  const byId = new Map(screens.map((frame) => [frame.id, frame]))
  const validIds = new Set(byId.keys())
  const visited = new Set<string>()
  const ordered: PrototypeFrame[] = []

  const visitFrom = (start: PrototypeFrame): void => {
    const queue = [start]
    visited.add(start.id)
    while (queue.length > 0) {
      const current = queue.shift()!
      ordered.push(current)
      for (const targetId of flowTargetsOf(current, validIds)) {
        if (visited.has(targetId)) continue
        const target = byId.get(targetId)
        if (!target) continue
        visited.add(targetId)
        queue.push(target)
      }
    }
  }

  for (const screen of screens) {
    if (!visited.has(screen.id)) visitFrom(screen)
  }
  return ordered
}

function idealColumns(count: number): number {
  if (count <= 3) return count
  return Math.min(4, Math.ceil(Math.sqrt(count)))
}

// Organiza os frames em grade dinâmica sem sobreposição, considerando largura, altura real (+ header) e fluxo `data-go-to`.
export function autoLayoutFrames(frames: readonly PrototypeFrame[]): Map<string, FramePosition> {
  const positions = new Map<string, FramePosition>()
  if (frames.length === 0) return positions

  const designFrame = frames.find((frame) => frame.id === DESIGN_FRAME_ID)
  const screens = orderScreensByFlow(frames.filter((frame) => frame.id !== DESIGN_FRAME_ID))
  const maxCols = idealColumns(screens.length)

  let cursorX = 0
  let cursorY = 0
  let col = 0
  let rowHeight = 0

  for (const frame of screens) {
    const wouldOverflow = col > 0 && (col >= maxCols || cursorX + frame.width > MAX_ROW_WIDTH_PX)
    if (wouldOverflow) {
      cursorX = 0
      cursorY += rowHeight + FRAME_GAP_Y
      col = 0
      rowHeight = 0
    }
    positions.set(frame.id, { x: Math.round(cursorX), y: Math.round(cursorY) })
    cursorX += frame.width + FRAME_GAP
    col += 1
    rowHeight = Math.max(rowHeight, frame.height + FRAME_HEADER_PX)
  }

  if (designFrame) {
    const designY = screens.length > 0 ? cursorY + rowHeight + FRAME_GAP_Y : 0
    positions.set(designFrame.id, { x: 0, y: Math.round(designY) })
  }

  return positions
}

// Empurra para baixo frames que estejam colidindo com outros já posicionados, mantendo a coluna aproximada.
function resolveOverlaps(frames: readonly PrototypeFrame[], initial: Map<string, FramePosition>): Map<string, FramePosition> {
  const resolved = new Map<string, FramePosition>()
  const placed: PlacedBox[] = []

  for (const frame of frames) {
    const pos = { ...(initial.get(frame.id) ?? { x: frame.x, y: frame.y }) }
    const box: PlacedBox = { x: pos.x, y: pos.y, width: frame.width, height: frame.height }
    let guard = 0
    while (guard < frames.length + 4) {
      const blocker = placed.find((other) => boxesOverlap(box, other, FRAME_GAP / 2, 0))
      if (!blocker) break
      box.y = Math.round(blocker.y + blocker.height + FRAME_HEADER_PX + FRAME_GAP_Y)
      guard += 1
    }
    resolved.set(frame.id, { x: box.x, y: box.y })
    placed.push(box)
  }

  return resolved
}

// Protótipos antigos têm todos os frames em (0, 0) ou coordenadas sobrepostas: organiza sem colisões.
export function framePositions(frames: readonly PrototypeFrame[]): Map<string, FramePosition> {
  if (frames.length === 0) return new Map()
  const allUnplaced = frames.length > 1 && frames.every((frame, index) => index === 0 || (frame.x === 0 && frame.y === 0))
  if (allUnplaced) return autoLayoutFrames(frames)

  const raw = new Map<string, FramePosition>(frames.map((frame) => [frame.id, { x: frame.x, y: frame.y }]))
  return resolveOverlaps(frames, raw)
}

export interface StageBounds {
  x: number
  y: number
  width: number
  height: number
}

// Caixa dos frames no palco, com as margens. Frames arrastados ou posicionados por agentes podem ter x/y negativos.
export function stageBounds(frames: readonly PrototypeFrame[], positions: Map<string, FramePosition>): StageBounds {
  const boxes = frames.map((frame) => ({ ...(positions.get(frame.id) ?? { x: frame.x, y: frame.y }), width: frame.width, height: frame.height }))
  if (boxes.length === 0) return { x: 0, y: 0, width: 0, height: 0 }
  const x = Math.min(...boxes.map((box) => box.x))
  const y = Math.min(...boxes.map((box) => box.y))
  const right = Math.max(...boxes.map((box) => box.x + box.width))
  const bottom = Math.max(...boxes.map((box) => box.y + box.height + FRAME_HEADER_PX))
  return { x, y, width: right - x + STAGE_PADDING_PX * 2, height: bottom - y + STAGE_PADDING_PX + STAGE_BOTTOM_PADDING_PX }
}

export const STAGE_PADDING = STAGE_PADDING_PX
// Largura dos painéis à direita do canvas; o botão Voltar da página se afasta por essa largura para não ficar sobre eles.
export const SIDE_PANEL_WIDTH_REM = 18
export const CODE_DRAWER_WIDTH_REM = 24
