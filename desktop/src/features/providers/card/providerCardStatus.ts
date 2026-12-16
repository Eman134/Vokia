import type { ProviderDiagnosticState, ProviderLoginState, ProviderWithStatus } from '../providersApi'

export interface StatusBadge {
  labelKey: string
  classes: string
  dot: string
}

export const STATUS_BADGES: Record<ProviderDiagnosticState, StatusBadge> = {
  connected: { labelKey: 'providers.status.connected', classes: 'bg-ok-soft text-ok', dot: 'bg-ok' },
  installed_signed_out: { labelKey: 'providers.status.signedOut', classes: 'bg-warn-soft text-warn-text', dot: 'bg-warn' },
  not_installed: { labelKey: 'providers.status.notInstalled', classes: 'bg-surface-2 text-muted', dot: 'bg-faint' },
  error: { labelKey: 'providers.status.error', classes: 'bg-surface-2 text-danger', dot: 'bg-danger' },
}

export const SOURCE_LABEL_KEYS: Record<string, string> = {
  path: 'providers.card.sourcePath',
  'known-dir': 'providers.card.sourceKnownDir',
  explicit: 'providers.card.sourceExplicit',
}

// Backends antigos não mandam `diagnosticState`: deriva-se do status de conexão.
export function diagnosticStateOf(provider: ProviderWithStatus): ProviderDiagnosticState {
  if (provider.diagnosticState) return provider.diagnosticState
  if (!provider.installed || provider.connectionStatus === 'missing') return 'not_installed'
  if (provider.connectionStatus === 'error') return 'error'
  if (provider.connectionStatus === 'signed-out') return 'installed_signed_out'
  return 'connected'
}

const AWAITING_PHASES: ReadonlySet<ProviderLoginState['phase']> = new Set(['awaiting-browser', 'awaiting-device-code', 'awaiting-paste-code'])

export function isAwaitingUser(state: ProviderLoginState | null): boolean {
  return state !== null && AWAITING_PHASES.has(state.phase)
}
