export type SettingsActionId = 'rever-onboarding' | 'verificar-atualizacoes' | 'reindexar-grafo'

export type SettingsAction = { readonly label: string; variant: 'quiet' | 'danger'; id?: SettingsActionId }

export type SettingsControl =
  | { kind: 'theme' }
  | { kind: 'app-language' }
  | { kind: 'actionbar-mode' }
  | { kind: 'actionbar-show-flame' }
  | { kind: 'actionbar-show-steps' }
  | { kind: 'balloon-duration' }
  | { kind: 'prototype-assemble' }
  | { kind: 'permission-grant' }
  | { kind: 'artifact-triage-open' }
  | { kind: 'execution-mode' }
  | { kind: 'auto-pause-on-limit' }
  | { kind: 'usage-pause-threshold' }
  | { kind: 'economy-level' }
  | { kind: 'economy-auto' }
  | { kind: 'auto-compact-percent' }
  | { kind: 'turn-usage-alert' }
  | { kind: 'continuation-enabled' }
  | { kind: 'continuation-max-count' }
  | { kind: 'learning-mode' }
  | { kind: 'learning-turn-cadence' }
  | { kind: 'memory-graph-detail' }
  | { kind: 'notifications-enabled' }
  | { kind: 'provider-auto-update' }
  | { kind: 'terminal-hibernation' }
  | { kind: 'update-check-interval' }
  | { kind: 'app-version' }
  | { kind: 'code'; values: readonly string[]; tone?: 'ok' | 'danger' }
  | { kind: 'keys'; readonly keys: readonly string[] }
  | { kind: 'actions'; readonly actions: readonly SettingsAction[] }
  | { kind: 'app-data-folder' }
  | { kind: 'erase-data' }

export type SettingsPanelEditor = 'routing-table' | 'economy-config' | 'command-allowlist'

export type SettingsItem =
  | { kind: 'group'; readonly label: string; readonly hint?: string }
  | { kind: 'row'; readonly label: string; readonly hint?: string; control: SettingsControl }
  | { kind: 'panel'; readonly label: string; readonly hint?: string; editor: SettingsPanelEditor }
  | { kind: 'live-usage' }
  | { kind: 'moments' }
  | { kind: 'note'; readonly text: string }

export interface SettingsSectionData {
  title: string
  readonly description: string
  items: readonly SettingsItem[]
  // Termos extras para a busca achar seções que desenham um componente próprio em vez de itens.
  readonly keywords?: readonly string[]
}

// Os ids das seções são os nomes em pt-BR por histórico (preferências salvas e links internos usam esses valores).
export const SECTION_IDS = {
  general: 'Geral',
  projects: 'Projetos',
  actionBar: 'Barra de ação e avisos',
  privacy: 'Privacidade e dados',
  providers: 'Provedores',
  search: 'Pesquisa',
  mcp: 'Conectores',
  transcription: 'Voz e transcrição',
  permissions: 'Permissões',
  advisor: 'Advisor',
  memorySkills: 'Memória e Skills',
  usageLimits: 'Uso e limites',
} as const
