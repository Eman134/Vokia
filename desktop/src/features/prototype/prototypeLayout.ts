import type { PrototypeFrame } from './prototypeTypes'

// Mesmo espaço que o backend usa ao posicionar frames novos (FRAME_GAP em commands/prototype/model.rs).
export const FRAME_GAP = 40
// Altura da linha de título acima de cada frame, que também é a alça de arrasto.
export const FRAME_HEADER_PX = 30
const STAGE_PADDING_PX = 40
const STAGE_BOTTOM_PADDING_PX = 144

export interface FramePosition {
  x: number
  y: number
}

// Protótipos salvos antes do canvas livre têm todos os frames em (0, 0): esses entram em fila, à direita do anterior.
export function framePositions(frames: readonly PrototypeFrame[]): Map<string, FramePosition> {
  const positions = new Map<string, FramePosition>()
  let nextX = 0
  frames.forEach((frame, index) => {
    const unplaced = index > 0 && frame.x === 0 && frame.y === 0
    const position = unplaced ? { x: nextX, y: 0 } : { x: frame.x, y: frame.y }
    positions.set(frame.id, position)
    nextX = Math.max(nextX, position.x + frame.width + FRAME_GAP)
  })
  return positions
}

export function stageSize(frames: readonly PrototypeFrame[], positions: Map<string, FramePosition>): { width: number; height: number } {
  let width = 0
  let height = 0
  for (const frame of frames) {
    const position = positions.get(frame.id) ?? { x: frame.x, y: frame.y }
    width = Math.max(width, position.x + frame.width)
    height = Math.max(height, position.y + frame.height + FRAME_HEADER_PX)
  }
  return { width: width + STAGE_PADDING_PX * 2, height: height + STAGE_PADDING_PX + STAGE_BOTTOM_PADDING_PX }
}

export const STAGE_PADDING = STAGE_PADDING_PX
// Largura dos painéis à direita do canvas; o botão Voltar da página se afasta por essa largura para não ficar sobre eles.
export const SIDE_PANEL_WIDTH_REM = 18
export const CODE_DRAWER_WIDTH_REM = 24
