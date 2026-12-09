export interface PaletteAnchorRect {
  top: number
  left: number
  bottom: number
  right: number
}

export interface ViewportSize {
  width: number
  height: number
}

const PALETTE_GAP = 8
const VIEWPORT_PADDING = 12
const PREFERRED_MAX_WIDTH = 608 // 38rem
const MIN_SPACE_BELOW = 240
const MIN_MAX_HEIGHT = 180

/** Computes fixed positioning styles for the terminal model palette relative to an optional trigger rect. */
export function computePalettePositionStyle(
  anchor: PaletteAnchorRect | null,
  viewport: ViewportSize,
): Record<string, string> {
  if (!anchor) {
    return {
      left: 'calc(var(--rail-w, 88px) + 12px)',
      bottom: '5rem',
      maxWidth: 'calc(100vw - var(--rail-w, 88px) - 24px)',
    }
  }

  const maxAllowedWidth = Math.max(240, Math.min(PREFERRED_MAX_WIDTH, viewport.width - VIEWPORT_PADDING * 2))
  const left = Math.max(
    VIEWPORT_PADDING,
    Math.min(Math.round(anchor.left), Math.round(viewport.width - maxAllowedWidth - VIEWPORT_PADDING)),
  )

  const spaceBelow = viewport.height - anchor.bottom - VIEWPORT_PADDING
  const spaceAbove = anchor.top - VIEWPORT_PADDING
  const style: Record<string, string> = {
    left: `${left}px`,
    maxWidth: `${maxAllowedWidth}px`,
  }

  if (spaceBelow >= MIN_SPACE_BELOW || spaceBelow >= spaceAbove) {
    style.top = `${Math.max(VIEWPORT_PADDING, Math.round(anchor.bottom + PALETTE_GAP))}px`
    style.maxHeight = `${Math.max(MIN_MAX_HEIGHT, Math.round(spaceBelow - PALETTE_GAP))}px`
  } else {
    style.bottom = `${Math.max(VIEWPORT_PADDING, Math.round(viewport.height - anchor.top + PALETTE_GAP))}px`
    style.maxHeight = `${Math.max(MIN_MAX_HEIGHT, Math.round(spaceAbove - PALETTE_GAP))}px`
  }

  return style
}
