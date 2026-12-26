export const PANEL_MIN_PX = 360
export const PAGE_MIN_PX = 360

export interface PanelSpace {
  // Sem espaço para a página ao lado, o panel fica com a área toda.
  hidePage: boolean
  // Sem espaço nem para o panel ao lado dela, a coluna Files passa a flutuar por cima.
  floatFiles: boolean
}

export function panelSpace(rowPx: number, filesPx: number, panelShown: boolean): PanelSpace {
  if (!panelShown || rowPx <= 0) return { hidePage: false, floatFiles: false }
  const floatFiles = filesPx > 0 && rowPx - filesPx < PANEL_MIN_PX
  return { hidePage: rowPx - (floatFiles ? 0 : filesPx) < PAGE_MIN_PX + PANEL_MIN_PX, floatFiles }
}
