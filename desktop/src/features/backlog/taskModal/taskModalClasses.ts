import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'

export const TEXT_INPUT_CLASSES =
  'h-9 w-full rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint'
export const HEADER_PILL_CLASSES = `inline-flex cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 py-0.5 text-tiny font-medium text-muted hover:text-ink ${INK_FOCUS_CLASSES}`
export const POPOVER_CLASSES = 'absolute z-30 mt-1.5 rounded-md border border-line bg-surface p-1 shadow-paper'
const MENU_ITEM_BASE = `flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
export const MENU_ITEM_CLASSES = `${MENU_ITEM_BASE} text-ink hover:bg-hover`
export const MENU_ITEM_DANGER_CLASSES = `${MENU_ITEM_BASE} text-danger hover:bg-danger/10`
export const SELECT_CLASSES =
  'h-7 w-full cursor-pointer rounded-sm border border-line bg-surface px-2 text-caption text-ink focus:border-ink focus:outline-none disabled:cursor-not-allowed disabled:opacity-60'
export const SMALL_INPUT_CLASSES =
  'h-7 rounded-sm border border-line bg-surface px-2 text-caption text-ink outline-none focus:border-accent'
export const SECTION_HEADING_CLASSES = 'text-label font-semibold text-ink'
