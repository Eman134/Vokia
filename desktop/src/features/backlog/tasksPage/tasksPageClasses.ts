import { PAGE_INSET_CLASSES } from '../../../ui/pageLayout'

// Do md para cima a página não rola: cada coluna rola sozinha, e o cabeçalho e o "Novo pedido" ficam à vista.
// A folga da barra de ação sai da página e vai para o fim de cada coluna.
export const PAGE_CLASSES = `@container flex min-h-0 min-w-0 flex-1 flex-col gap-2.5 overflow-y-auto @[40rem]:gap-3 @[40rem]:overflow-hidden ${PAGE_INSET_CLASSES} @[40rem]:pb-0`
export const FILTER_ROW_CLASSES = 'flex flex-wrap items-center justify-between gap-2'
export const SEARCH_INPUT_CLASSES =
  'h-8 w-full min-w-0 flex-1 rounded-md border border-line bg-surface px-2.5 text-caption text-ink placeholder:text-muted focus:border-ink focus:outline-none @lg/page:max-w-xs'
export const FILTER_SELECT_CLASSES =
  'h-8 w-full cursor-pointer rounded-md border border-line bg-surface px-2 text-caption text-ink focus:border-ink focus:outline-none'
export const CLEAR_BUTTON_CLASSES = 'cursor-pointer rounded-md border border-line bg-surface-2 text-caption text-muted hover:text-ink'
export const COLUMN_HEADER_CLASSES = 'sticky top-0 z-10 flex min-w-0 items-center justify-between gap-1 bg-bg pb-1'
export const COLUMN_TITLE_CLASSES =
  'relative flex min-w-0 max-w-full items-baseline gap-1.5 pb-1 text-[clamp(0.8125rem,1.05vw,1.0625rem)] font-semibold text-ink'
export const COLUMN_COUNT_CLASSES = 'shrink-0 text-tiny @[56rem]:text-caption text-muted'
export const COLUMN_UNDERLINE_CLASSES = 'pointer-events-none absolute inset-x-0 bottom-0 h-1.5'
export const EMPTY_COLUMN_CLASSES = 'font-hand text-annotation text-faint'
export const GRID_SCROLL_CLASSES =
  'min-w-0 @[40rem]:min-h-0 @[40rem]:flex-1 @[40rem]:overflow-x-auto @[64rem]:overflow-x-visible'
const GRID_BASE_CLASSES =
  'grid min-w-0 grid-cols-1 items-start gap-2.5 @[64rem]:gap-3 @[40rem]:h-full @[40rem]:items-stretch'
export const GRID_EXPANDED_CLASSES = `${GRID_BASE_CLASSES} @[40rem]:grid-cols-[repeat(5,minmax(12.5rem,1fr))] @[64rem]:grid-cols-5`
export const GRID_COLLAPSED_CLASSES = `${GRID_BASE_CLASSES} @[40rem]:grid-cols-[repeat(4,minmax(12.5rem,1fr))_2.75rem] @[64rem]:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,1fr)_minmax(0,1fr)_2.75rem]`
export const COLUMN_CLASSES =
  'relative flex min-w-0 flex-col gap-1.5 rounded-md transition-colors @[64rem]:gap-2.5 @[40rem]:min-h-0 @[40rem]:overflow-y-auto @[40rem]:pb-bar-clearance @[40rem]:px-1'
export const COLLAPSED_STRIP_CLASSES =
  'relative flex min-w-0 rounded-md border border-line/60 bg-surface/60 transition-colors @[40rem]:min-h-0 @[40rem]:pb-bar-clearance'
export const DROP_ALLOWED_CLASSES = 'bg-accent-soft/25 ring-2 ring-accent/40'
export const DROP_REFUSED_CLASSES = 'opacity-65'
export const COLUMN_DIVIDER_CLASSES =
  'absolute inset-y-2 -left-2 hidden h-[calc(100%-1rem)] text-graphite-soft/75 @[40rem]:block'
export const ICON_BUTTON_CLASSES =
  'relative inline-flex size-6 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink'
export const BOARD_AREA_CLASSES = 'relative flex min-h-0 flex-1 flex-col'
export const EMPTY_BOARD_CLASSES = 'pointer-events-none absolute inset-0 flex items-center justify-center px-4 pb-14'
export const GROUP_LABEL_CLASSES = 'text-tiny font-semibold uppercase tracking-wide text-muted'
export const KBD_CLASSES = 'rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny'
export const STROKE_ICON_ATTRS = {
  fill: 'none',
  stroke: 'currentColor',
  'stroke-linecap': 'round',
  'stroke-linejoin': 'round',
  'aria-hidden': 'true',
} as const

export const DIVIDER_SEED_STEP = 11
export const DIVIDER_SEED_OFFSET = 3
