import { INK_FOCUS_CLASSES } from './handDrawn'

export const CONTROL_DEFAULT_BORDER_CLASSES = 'border-line'
export const CONTROL_ERROR_BORDER_CLASSES = 'border-danger'

export const INPUT_BASE_CLASSES =
  `h-9 w-full min-w-0 rounded-md border bg-surface px-3 text-ink placeholder:text-faint transition-colors enabled:hover:border-faint disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`

export const TEXTAREA_BASE_CLASSES =
  `w-full min-w-0 rounded-md border bg-surface px-3 py-2 text-ink placeholder:text-faint transition-colors enabled:hover:border-faint disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`

export const SELECT_BASE_CLASSES =
  `h-9 w-full min-w-0 appearance-none rounded-md border border-line bg-surface pl-3 pr-9 text-control text-ink transition-colors enabled:hover:border-faint disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`
