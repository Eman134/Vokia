import type { FlowPoint } from './useFlowSelection'

export const GATEWAY_CHIP_ICON = 'M12 3l8 9-8 9-8-9z'

const MENU_OFFSET_PX = 8
const MENU_EDGE_MARGIN_PX = 12
const MENU_APPROX_HEIGHT_PX = 52

// Menu flutuante ao lado do clique, sem passar da borda da janela.
export function floatingMenuStyle(point: FlowPoint, approxWidth: number): Record<string, string> {
  const maxX = Math.max(MENU_EDGE_MARGIN_PX, window.innerWidth - approxWidth)
  const maxY = Math.max(MENU_EDGE_MARGIN_PX, window.innerHeight - MENU_APPROX_HEIGHT_PX)
  return { left: `${Math.min(maxX, point.x + MENU_OFFSET_PX)}px`, top: `${Math.min(maxY, point.y + MENU_OFFSET_PX)}px` }
}
