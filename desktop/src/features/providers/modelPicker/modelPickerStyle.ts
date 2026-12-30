import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { StateGlyphId, StateGlyphTone } from '../../../ui/stateGlyphs'
import type { ProviderRailStatus } from '../providerModelCatalog'

export interface ProviderStatusGlyph {
  state: StateGlyphId
  tone: StateGlyphTone
  still: boolean
}

// `connected` é o estado normal (sem glifo de atividade); os demais seguem o catálogo de estados de conexão e provedor.
export const STATUS_GLYPH: Partial<Record<ProviderRailStatus, ProviderStatusGlyph>> = {
  checking: { state: 'check', tone: 'muted', still: false },
  'signed-out': { state: 'signedOut', tone: 'warn', still: true },
  missing: { state: 'nocli', tone: 'muted', still: true },
  'limit-reached': { state: 'moon', tone: 'warn', still: false },
  error: { state: 'perror', tone: 'danger', still: true },
}

export const STATUS_TEXT_CLASSES: Record<ProviderRailStatus, string> = {
  connected: 'text-muted',
  checking: 'text-muted',
  'signed-out': 'text-warn-text',
  missing: 'text-muted',
  'limit-reached': 'text-danger',
  error: 'text-danger',
}

export const QUOTA_BAR_CLASSES: Record<'ink' | 'warn' | 'danger' | 'accent', string> = {
  ink: 'bg-ok',
  warn: 'bg-warn',
  danger: 'bg-danger',
  accent: 'bg-accent',
}

export const FOOTER_LINK_CLASSES = `inline-flex cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 text-caption font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
export const SEGMENT_ACTIVE_CLASSES = 'bg-surface text-ink shadow-seg'
export const SEGMENT_IDLE_CLASSES = 'text-muted hover:text-ink'
