import type { MemoryCategory } from './learningApi'

export const CATEGORY_BADGE_BASE_CLASSES =
  'inline-flex shrink-0 items-center rounded-sm px-1.5 py-0.5 text-tiny font-medium'

export const CATEGORY_BADGE_TONES: Record<MemoryCategory, string> = {
  decision: 'bg-accent-soft text-accent',
  architecture: 'bg-surface-2 text-ink',
  convention: 'bg-ok-soft text-ok',
  domain: 'bg-surface-2 text-muted',
  pitfall: 'bg-warn-soft text-warn-text',
  preference: 'bg-accent-soft text-accent',
}

export function categoryLabelKey(category: MemoryCategory): string {
  return `memory.categories.${category}`
}
