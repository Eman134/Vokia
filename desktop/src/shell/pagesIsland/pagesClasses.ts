import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

export const SLIM_BUTTON_CLASSES = `grid size-8.5 shrink-0 cursor-pointer place-items-center rounded-full transition-colors motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
export const WIDE_ROW_CLASSES = `flex min-h-8 w-full min-w-0 cursor-pointer items-center gap-2 rounded-[14px] px-2.5 text-left text-caption transition-colors motion-reduce:transition-none ${INK_FOCUS_CLASSES}`

// Expandida, a ilha cobre a página: no layout ela ocupa só a largura compacta.
export const ISLAND_COMPACT_CLASSES = 'w-11.25'
export const ISLAND_EXPANDED_CLASSES = 'w-56.5'
export const ISLAND_OVERLAP_REM = (56.5 - 11.25) / 4

export const IDLE_CLASSES = 'text-muted hover:bg-hover hover:text-ink'
export const ACTIVE_CLASSES = 'bg-surface-2 text-ink'
