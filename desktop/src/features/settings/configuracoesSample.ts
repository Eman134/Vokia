import { i18n } from '../../i18n'

const t = (key: string) => i18n.global.t(key)

export type SettingsActionId = 'rever-onboarding' | 'abrir-estatisticas' | 'verificar-atualizacoes' | 'reindexar-grafo'

type SettingsAction = { readonly label: string; variant: 'quiet' | 'danger'; id?: SettingsActionId }

type SettingsControl =
  | { kind: 'theme' }
  | { kind: 'rail-mode' }
  | { kind: 'app-language' }
  | { kind: 'actionbar-mode' }
  | { kind: 'actionbar-show-flame' }
  | { kind: 'actionbar-show-steps' }
  | { kind: 'balloon-duration' }
  | { kind: 'permission-grant' }
  | { kind: 'execution-mode' }
  | { kind: 'auto-pause-on-limit' }
  | { kind: 'usage-pause-threshold' }
  | { kind: 'economy-level' }
  | { kind: 'economy-auto' }
  | { kind: 'auto-compact-percent' }
  | { kind: 'continuation-enabled' }
  | { kind: 'continuation-max-count' }
  | { kind: 'learning-mode' }
  | { kind: 'learning-turn-cadence' }
  | { kind: 'memory-graph-detail' }
  | { kind: 'notifications-enabled' }
  | { kind: 'update-check-interval' }
  | { kind: 'app-version' }
  | { kind: 'switch'; on: boolean }
  | { kind: 'segmented'; readonly options: readonly string[]; readonly selected: string }
  | { kind: 'select'; readonly options: readonly string[] }
  | { kind: 'input'; value: string; unit?: string }
  | { kind: 'value'; text: string; note: string }
  | { kind: 'code'; values: readonly string[]; tone?: 'ok' | 'danger' }
  | { kind: 'keys'; readonly keys: readonly string[] }
  | { kind: 'actions'; readonly actions: readonly SettingsAction[] }
  | { kind: 'erase-data' }

export type SettingsPanelEditor = 'routing-table' | 'economy-config'

interface SettingsMoment {
  label: string
  hint: string
  on: boolean
}

export type SettingsItem =
  | { kind: 'group'; readonly label: string; readonly hint?: string }
  | { kind: 'row'; readonly label: string; readonly hint?: string; control: SettingsControl }
  | { kind: 'panel'; readonly label: string; readonly hint?: string; editor: SettingsPanelEditor }
  | { kind: 'cli'; code: string; name: string; version: string; readonly status: string; detail: string; readonly action: string }
  | { kind: 'usage'; label: string; detail: string; percent: number }
  | { kind: 'live-usage' }
  | { kind: 'moments'; items: readonly SettingsMoment[] }
  | { kind: 'note'; readonly text: string }

interface SettingsSectionData {
  title: string
  readonly description: string
  readonly action?: string
  items: readonly SettingsItem[]
}

export const GENERAL_SECTION_TITLE = 'Geral'
export const PROVIDERS_SECTION_TITLE = 'Provedores'
export const SEARCH_SECTION_TITLE = 'Pesquisa'
export const MCP_SECTION_TITLE = 'Conectores'
export const ADVISOR_SECTION_TITLE = 'Advisor'
export const TRANSCRIPTION_SECTION_TITLE = 'Voz e transcrição'

const SECTION_LABEL_KEYS: Record<string, string> = {
  [GENERAL_SECTION_TITLE]: 'settings.sectionNames.general',
  'Barra de ação e avisos': 'settings.sectionNames.actionBar',
  'Atualizações': 'settings.sectionNames.updates',
  'Privacidade e dados': 'settings.sectionNames.privacy',
  [PROVIDERS_SECTION_TITLE]: 'settings.sectionNames.providers',
  [SEARCH_SECTION_TITLE]: 'settings.sectionNames.search',
  [MCP_SECTION_TITLE]: 'settings.sectionNames.mcp',
  [ADVISOR_SECTION_TITLE]: 'settings.sectionNames.advisor',
  [TRANSCRIPTION_SECTION_TITLE]: 'settings.sectionNames.transcription',
  'Execução': 'settings.sectionNames.execution',
  'Permissões': 'settings.sectionNames.permissions',
  'Memória e Skills': 'settings.sectionNames.memorySkills',
  'Uso e limites': 'settings.sectionNames.usageLimits',
}

export function settingsSectionLabel(sectionId: string): string {
  const key = SECTION_LABEL_KEYS[sectionId]
  return key ? t(key) : sectionId
}

export interface SettingsNavGroup {
  readonly label: string
  sections: readonly string[]
}

export const SETTINGS_NAV_GROUPS: readonly SettingsNavGroup[] = [
  {
    get label() {
      return t('settings.groups.app')
    },
    sections: [GENERAL_SECTION_TITLE, 'Barra de ação e avisos', 'Atualizações', 'Privacidade e dados'],
  },
  {
    get label() {
      return t('settings.groups.aiProviders')
    },
    sections: [PROVIDERS_SECTION_TITLE, SEARCH_SECTION_TITLE, MCP_SECTION_TITLE, TRANSCRIPTION_SECTION_TITLE],
  },
  {
    get label() {
      return t('settings.groups.flowSecurity')
    },
    sections: ['Execução', 'Permissões', ADVISOR_SECTION_TITLE, 'Memória e Skills', 'Uso e limites'],
  },
]

export const SETTINGS_SECTIONS: readonly SettingsSectionData[] = [
  {
    title: GENERAL_SECTION_TITLE,
    get description() {
      return t('settings.sections.general.description')
    },
    items: [
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.theme')
        },
        control: { kind: 'theme' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.railMode')
        },
        get hint() {
          return t('settings.sections.general.railModeHint')
        },
        control: { kind: 'rail-mode' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.language')
        },
        control: { kind: 'app-language' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.shortcuts')
        },
        get hint() {
          return t('settings.sections.general.shortcutsHint')
        },
        control: {
          kind: 'keys',
          get keys() {
            return ['⌘K', '@', t('settings.sections.general.spaceKey')]
          },
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.tour')
        },
        get hint() {
          return t('settings.sections.general.tourHint')
        },
        control: {
          kind: 'actions',
          actions: [
            {
              get label() {
                return t('settings.sections.general.reviewOnboarding')
              },
              variant: 'quiet',
              id: 'rever-onboarding',
            },
          ],
        },
      },
    ],
  },
  {
    title: PROVIDERS_SECTION_TITLE,
    get description() {
      return t('settings.sections.agents.description')
    },
    get action() {
      return t('settings.sections.agents.action')
    },
    items: [
      {
        kind: 'cli',
        code: 'CC',
        name: 'Claude Code',
        version: 'v2.1.4',
        get status() {
          return t('settings.sections.agents.loggedIn')
        },
        detail: '· plano Max · Opus e Sonnet',
        get action() {
          return t('settings.sections.agents.test')
        },
      },
      {
        kind: 'cli',
        code: 'CX',
        name: 'Codex',
        version: 'v0.48.0',
        get status() {
          return t('settings.sections.agents.loggedIn')
        },
        detail: '· conta ChatGPT Plus',
        get action() {
          return t('settings.sections.agents.test')
        },
      },
      {
        kind: 'cli',
        code: 'GH',
        name: 'GitHub CLI',
        version: 'v2.62',
        get status() {
          return t('settings.sections.agents.loggedInAs')
        },
        detail: '· clonar, PRs e issues',
        get action() {
          return t('settings.sections.agents.switchAccount')
        },
      },
      {
        kind: 'cli',
        code: 'G',
        name: 'Git',
        version: '2.47',
        get status() {
          return t('settings.sections.agents.ready')
        },
        detail: '· user.name Kayke',
        get action() {
          return t('settings.sections.agents.viewConfig')
        },
      },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.agents.defaultModelGroup')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.agents.leadership')
        },
        get hint() {
          return t('settings.sections.agents.leadershipHint')
        },
        control: { kind: 'select', options: ['Claude Code · Opus', 'Claude Code · Sonnet', 'Codex · GPT-5'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.agents.uiServices')
        },
        get hint() {
          return t('settings.sections.agents.uiServicesHint')
        },
        control: { kind: 'select', options: ['Claude Code · Sonnet', 'Codex · GPT-5', 'Claude Code · Opus'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.agents.quality')
        },
        get hint() {
          return t('settings.sections.agents.qualityHint')
        },
        control: { kind: 'select', options: ['Claude Code · Sonnet', 'Codex · GPT-5'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.agents.research')
        },
        get hint() {
          return t('settings.sections.agents.researchHint')
        },
        control: { kind: 'select', options: ['Codex · GPT-5', 'Claude Code · Sonnet'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.agents.microTasks')
        },
        get hint() {
          return t('settings.sections.agents.microTasksHint')
        },
        control: { kind: 'select', options: ['Claude Code · Haiku', 'Codex · GPT-5 mini', 'Claude Code · Sonnet'] },
      },
      {
        kind: 'note',
        get text() {
          return t('settings.sections.agents.note')
        },
      },
    ],
  },
  {
    title: 'Execução',
    get description() {
      return t('settings.sections.execution.description')
    },
    items: [
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.autoPauseOnLimit')
        },
        get hint() {
          return t('settings.sections.execution.autoPauseOnLimitHint')
        },
        control: { kind: 'auto-pause-on-limit' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.continuation')
        },
        get hint() {
          return t('settings.sections.execution.continuationHint')
        },
        control: { kind: 'continuation-enabled' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.continuationMax')
        },
        get hint() {
          return t('settings.sections.execution.continuationMaxHint')
        },
        control: { kind: 'continuation-max-count' },
      },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.execution.worktreesGroup')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.worktreesFolder')
        },
        get hint() {
          return t('settings.sections.execution.worktreesFolderHint')
        },
        control: { kind: 'code', values: ['.vokia/worktrees/'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.branchPrefix')
        },
        get hint() {
          return t('settings.sections.execution.branchPrefixHint')
        },
        control: { kind: 'code', values: ['vokia/'] },
      },
    ],
  },
  {
    title: 'Permissões',
    get description() {
      return t('settings.sections.permissions.description')
    },
    items: [
      {
        kind: 'group',
        get label() {
          return t('settings.sections.permissions.executionModeGroup')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.executionModeRow')
        },
        get hint() {
          return t('settings.sections.permissions.executionModeHint')
        },
        control: { kind: 'execution-mode' },
      },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.permissions.commandsGroup')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.commandApproval')
        },
        get hint() {
          return t('settings.sections.permissions.commandApprovalHint')
        },
        control: { kind: 'permission-grant' },
      },
      {
        kind: 'note',
        get text() {
          return t('settings.sections.permissions.note')
        },
      },
    ],
  },
  {
    title: 'Barra de ação e avisos',
    get description() {
      return t('settings.sections.actionBar.description')
    },
    items: [
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.nativeNotifications')
        },
        get hint() {
          return t('settings.sections.actionBar.nativeNotificationsHint')
        },
        control: { kind: 'notifications-enabled' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.barMode')
        },
        get hint() {
          return t('settings.sections.actionBar.barModeHint')
        },
        control: { kind: 'actionbar-mode' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.showFlame')
        },
        get hint() {
          return t('settings.sections.actionBar.showFlameHint')
        },
        control: { kind: 'actionbar-show-flame' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.showStepFlows')
        },
        get hint() {
          return t('settings.sections.actionBar.showStepFlowsHint')
        },
        control: { kind: 'actionbar-show-steps' },
      },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.actionBar.momentsGroup')
        },
      },
      {
        kind: 'moments',
        items: [],
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.balloonDuration')
        },
        get hint() {
          return t('settings.sections.actionBar.balloonDurationHint')
        },
        control: { kind: 'balloon-duration' },
      },
    ],
  },
  {
    title: 'Memória e Skills',
    get description() {
      return t('settings.sections.memorySkills.description')
    },
    items: [
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.autoReview')
        },
        get hint() {
          return t('settings.sections.memorySkills.autoReviewHint')
        },
        control: { kind: 'learning-mode' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.turnCadence')
        },
        get hint() {
          return t('settings.sections.memorySkills.turnCadenceHint')
        },
        control: { kind: 'learning-turn-cadence' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.graphDetail')
        },
        get hint() {
          return t('settings.sections.memorySkills.graphDetailHint')
        },
        control: { kind: 'memory-graph-detail' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.storageLocation')
        },
        get hint() {
          return t('settings.sections.memorySkills.storageLocationHint')
        },
        control: { kind: 'code', values: ['.vokia/memory/', '.vokia/artifacts/links.json'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.reindexGraph')
        },
        get hint() {
          return t('settings.sections.memorySkills.reindexSampleHint')
        },
        control: {
          kind: 'actions',
          actions: [
            {
              get label() {
                return t('settings.sections.memorySkills.reindexNow')
              },
              variant: 'quiet',
              id: 'reindexar-grafo',
            },
          ],
        },
      },
    ],
  },
  {
    title: 'Uso e limites',
    get description() {
      return t('settings.sections.usageLimits.description')
    },
    items: [
      { kind: 'live-usage' },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.usageLimits.groupLimits')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.pauseAtQuota')
        },
        get hint() {
          return t('settings.sections.usageLimits.pauseAtQuotaHint')
        },
        control: { kind: 'usage-pause-threshold' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.economyLevel')
        },
        get hint() {
          return t('settings.sections.usageLimits.economyLevelHint')
        },
        control: { kind: 'economy-level' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.economyAuto')
        },
        get hint() {
          return t('settings.sections.usageLimits.economyAutoHint')
        },
        control: { kind: 'economy-auto' },
      },
      {
        kind: 'panel',
        get label() {
          return t('settings.sections.usageLimits.economyConfig')
        },
        get hint() {
          return t('settings.sections.usageLimits.economyConfigHint')
        },
        editor: 'economy-config',
      },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.usageLimits.groupModels')
        },
      },
      {
        kind: 'panel',
        get label() {
          return t('settings.sections.usageLimits.routing')
        },
        get hint() {
          return t('settings.sections.usageLimits.routingHint')
        },
        editor: 'routing-table',
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.autoCompact')
        },
        get hint() {
          return t('settings.sections.usageLimits.autoCompactHint')
        },
        control: { kind: 'auto-compact-percent' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.fullReport')
        },
        get hint() {
          return t('settings.sections.usageLimits.fullReportHint')
        },
        control: {
          kind: 'actions',
          actions: [
            {
              get label() {
                return t('settings.sections.usageLimits.openStats')
              },
              variant: 'quiet',
              id: 'abrir-estatisticas',
            },
          ],
        },
      },
    ],
  },
  {
    title: 'Atualizações',
    get description() {
      return t('settings.sections.updates.description')
    },
    items: [
      {
        kind: 'row',
        get label() {
          return t('settings.sections.updates.installedVersion')
        },
        get hint() {
          return t('settings.sections.updates.installedVersionHint')
        },
        control: { kind: 'app-version' },
      },
      {
        kind: 'row',
        get label() {
          return t('updater.toast.checkIntervalLabel')
        },
        get hint() {
          return t('updater.toast.checkIntervalHint')
        },
        control: { kind: 'update-check-interval' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.updates.checkUpdate')
        },
        get hint() {
          return t('settings.sections.updates.checkUpdateHint')
        },
        control: {
          kind: 'actions',
          actions: [
            {
              get label() {
                return t('settings.sections.updates.checkNow')
              },
              variant: 'quiet',
              id: 'verificar-atualizacoes',
            },
          ],
        },
      },
    ],
  },
  {
    title: ADVISOR_SECTION_TITLE,
    get description() {
      return t('settings.sections.advisor.description')
    },
    items: [],
  },
  {
    title: SEARCH_SECTION_TITLE,
    get description() {
      return t('settings.sections.search.description')
    },
    items: [],
  },
  {
    title: MCP_SECTION_TITLE,
    get description() {
      return t('settings.sections.mcp.description')
    },
    items: [],
  },
  {
    title: 'Privacidade e dados',
    get description() {
      return t('settings.sections.privacy.description')
    },
    items: [
      {
        kind: 'row',
        get label() {
          return t('settings.sections.privacy.appData')
        },
        get hint() {
          return t('settings.sections.privacy.appDataHint')
        },
        control: { kind: 'code', values: ['~/.vokia'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.privacy.eraseData')
        },
        get hint() {
          return t('settings.sections.privacy.eraseDataHint')
        },
        control: { kind: 'erase-data' },
      },
    ],
  },
]
