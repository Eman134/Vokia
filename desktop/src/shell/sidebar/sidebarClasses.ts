import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

export const ROW_CLASSES = `group/row relative flex min-h-7 w-full min-w-0 cursor-pointer items-center gap-2 rounded-md px-2 text-left text-caption transition-colors motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
export const ICON_BUTTON_CLASSES = `relative grid size-6.5 shrink-0 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
export const ICON_BUTTON_ON_CLASSES = 'bg-surface-2 text-ink'
export const POPOVER_CLASSES = 'absolute z-50 flex flex-col rounded-md border border-line bg-surface p-1 shadow-paper'
export const POPOVER_HEADING_CLASSES = 'px-2 pt-1 pb-1.5 text-tiny font-medium text-muted'
export const POPOVER_DIVIDER_CLASSES = 'mx-1 my-1 h-px shrink-0 bg-line'
export const POPOVER_ROW_CLASSES = `flex min-h-7 w-full min-w-0 cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-left text-caption text-ink transition-colors hover:bg-hover motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
export const POPOVER_COMPACT_ROW_CLASSES = `flex min-h-6.5 w-full min-w-0 cursor-pointer items-center gap-2 rounded-sm px-1.5 text-left text-tiny text-ink transition-colors hover:bg-hover motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
export const NEEDS_YOU_DOT_CLASSES = 'size-1.5 shrink-0 rounded-full bg-accent'
// A coluna do horário tem a largura do maior texto da lista: os ícones se alinham entre as linhas sem sobrar espaço.
export const ROW_LIST_CLASSES = 'grid grid-cols-[minmax(0,1fr)_auto] *:col-span-full'
export const ROW_IN_LIST_CLASSES = 'grid! grid-cols-subgrid gap-x-1.5!'
export const ROW_TIME_CLASSES = 'min-w-5 whitespace-nowrap text-right text-tiny font-normal tabular-nums text-muted'
export const SEE_MORE_CLASSES = `flex min-h-6 w-full cursor-pointer items-center rounded-md px-2 text-left text-tiny text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
