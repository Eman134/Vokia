import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../../ui/handDrawn'

export const ROW_BASE_CLASSES = 'flex min-w-0 cursor-pointer items-center gap-2 overflow-hidden rounded-md border-[1.5px] px-2.5 py-1.5 text-left transition-colors'
export const ROW_ACTIVE_CLASSES = HAND_SELECTED_CLASSES
export const ROW_INACTIVE_CLASSES = 'border-transparent hover:border-line/70 hover:bg-surface-2/70'
export const SECTION_CARD_CLASSES = 'flex flex-col divide-y divide-line overflow-hidden rounded-md border border-line bg-surface'
export const SECTION_TITLE_CLASSES = 'px-1 text-tiny font-semibold uppercase tracking-wider text-muted'
export const IDENTITY_INPUT_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface px-2.5 text-caption text-ink placeholder:text-faint disabled:bg-surface-2 disabled:text-muted ${INK_FOCUS_CLASSES}`
export const MINI_CARDS_GRID_CLASSES = 'grid grid-cols-1 gap-1.5 @sm:grid-cols-2 @3xl:grid-cols-3'
export const FRAME_CLASSES = 'shrink-0 p-0.5'
