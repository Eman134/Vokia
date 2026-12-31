export const CONTROL_DEFAULT_BORDER_CLASSES = 'border-line'
export const CONTROL_ERROR_BORDER_CLASSES = 'border-danger'

// Inputs ativam :focus-visible também no clique; borda em tinta + anel sutil evitam o outline grosso de 2px.
export const CONTROL_FOCUS_CLASSES =
  'focus:outline-none focus:border-ink/55 focus:ring-2 focus:ring-ink/10 aria-invalid:focus:border-danger aria-invalid:focus:ring-danger/15'

export const INPUT_BASE_CLASSES =
  `h-9 w-full min-w-0 rounded-md border bg-surface px-3 text-ink placeholder:text-faint transition-[border-color,box-shadow] enabled:hover:border-faint disabled:cursor-not-allowed disabled:opacity-40 ${CONTROL_FOCUS_CLASSES}`

export const TEXTAREA_BASE_CLASSES =
  `w-full min-w-0 rounded-md border bg-surface px-3 py-2 text-ink placeholder:text-faint transition-[border-color,box-shadow] enabled:hover:border-faint disabled:cursor-not-allowed disabled:opacity-40 ${CONTROL_FOCUS_CLASSES}`

export const SELECT_BASE_CLASSES =
  `h-9 w-full min-w-0 appearance-none rounded-md border border-line bg-surface pl-3 pr-9 text-control text-ink transition-[border-color,box-shadow] enabled:hover:border-faint disabled:cursor-not-allowed disabled:opacity-40 ${CONTROL_FOCUS_CLASSES}`
