import { i18n } from '../../i18n'

const t = (key: string) => i18n.global.t(key)

export type SettingsActionId = 'rever-onboarding' | 'abrir-estatisticas' | 'verificar-atualizacoes'

type SettingsAction = { readonly label: string; variant: 'quiet' | 'danger'; id?: SettingsActionId }

type SettingsControl =
  | { kind: 'theme' }
  | { kind: 'permission-grant' }
  | { kind: 'execution-mode' }
  | { kind: 'auto-pause-on-limit' }
  | { kind: 'usage-pause-threshold' }
  | { kind: 'economy-level' }
  | { kind: 'economy-auto' }
  | { kind: 'routing-table' }
  | { kind: 'economy-config' }
  | { kind: 'advisor-config' }
  | { kind: 'auto-compact-percent' }
  | { kind: 'continuation-enabled' }
  | { kind: 'continuation-max-count' }
  | { kind: 'learning-mode' }
  | { kind: 'learning-turn-cadence' }
  | { kind: 'notifications-enabled' }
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

interface SettingsMoment {
  label: string
  hint: string
  on: boolean
}

export type SettingsItem =
  | { kind: 'group'; readonly label: string; readonly hint?: string }
  | { kind: 'row'; readonly label: string; readonly hint?: string; control: SettingsControl }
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
export const AGENTS_SECTION_TITLE = 'Agentes e conexões'
export const FALLBACK_SECTION_TITLE = 'Fallback e roteamento'
export const SEARCH_SECTION_TITLE = 'Pesquisa'
export const MCP_SECTION_TITLE = 'Conexões MCP'

const SECTION_LABEL_KEYS: Record<string, string> = {
  [GENERAL_SECTION_TITLE]: 'settings.sectionNames.general',
  'Barra de ação e avisos': 'settings.sectionNames.actionBar',
  'Atualizações': 'settings.sectionNames.updates',
  'Privacidade e dados': 'settings.sectionNames.privacy',
  [AGENTS_SECTION_TITLE]: 'settings.sectionNames.agents',
  [FALLBACK_SECTION_TITLE]: 'settings.sectionNames.fallback',
  [SEARCH_SECTION_TITLE]: 'settings.sectionNames.search',
  [MCP_SECTION_TITLE]: 'settings.sectionNames.mcp',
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
    sections: [AGENTS_SECTION_TITLE, FALLBACK_SECTION_TITLE, SEARCH_SECTION_TITLE, MCP_SECTION_TITLE],
  },
  {
    get label() {
      return t('settings.groups.flowSecurity')
    },
    sections: ['Execução', 'Permissões', 'Memória e Skills', 'Uso e limites'],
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
          return t('settings.sections.general.language')
        },
        control: { kind: 'select', options: ['Português (Brasil)', 'English (US)'] },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.density')
        },
        get hint() {
          return t('settings.sections.general.densityHint')
        },
        control: {
          kind: 'segmented',
          get options() {
            return [t('settings.sections.general.densityComfortable'), t('settings.sections.general.densityCompact')]
          },
          get selected() {
            return t('settings.sections.general.densityComfortable')
          },
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.general.autostart')
        },
        get hint() {
          return t('settings.sections.general.autostartHint')
        },
        control: { kind: 'switch', on: false },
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
    title: AGENTS_SECTION_TITLE,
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
          return t('settings.sections.execution.concurrentAgents')
        },
        get hint() {
          return t('settings.sections.execution.concurrentAgentsHint')
        },
        control: { kind: 'input', value: '4' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.returnsBeforeAsking')
        },
        get hint() {
          return t('settings.sections.execution.returnsBeforeAskingHint')
        },
        control: {
          kind: 'input',
          value: '2',
          get unit() {
            return t('settings.sections.execution.timesUnit')
          },
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.maxTaskTime')
        },
        get hint() {
          return t('settings.sections.execution.maxTaskTimeHint')
        },
        control: { kind: 'input', value: '30', unit: 'min' },
      },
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
          return t('settings.sections.execution.needsMyOkGroup')
        },
        get hint() {
          return t('settings.sections.execution.needsMyOkHint')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.requestClassification')
        },
        get hint() {
          return t('settings.sections.execution.requestClassificationHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.featureProposal')
        },
        get hint() {
          return t('settings.sections.execution.featureProposalHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.eachBatch')
        },
        get hint() {
          return t('settings.sections.execution.eachBatchHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.mergePush')
        },
        get hint() {
          return t('settings.sections.execution.mergePushHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.requireTests')
        },
        get hint() {
          return t('settings.sections.execution.requireTestsHint')
        },
        control: { kind: 'switch', on: true },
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
      {
        kind: 'row',
        get label() {
          return t('settings.sections.execution.deleteCompletedWorktrees')
        },
        get hint() {
          return t('settings.sections.execution.deleteCompletedWorktreesHint')
        },
        control: { kind: 'switch', on: true },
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
          return t('settings.sections.permissions.askBeforeGroup')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.installDeps')
        },
        get hint() {
          return t('settings.sections.permissions.installDepsHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.gitPushPr')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.internetAccess')
        },
        get hint() {
          return t('settings.sections.permissions.internetAccessHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.outsideWorktree')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.deleteFiles')
        },
        control: { kind: 'switch', on: true },
      },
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
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.alwaysAllowed')
        },
        control: { kind: 'code', values: ['npm test', 'pnpm lint', 'git status'], tone: 'ok' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.permissions.alwaysBlocked')
        },
        control: { kind: 'code', values: ['rm -rf /', 'git push --force'], tone: 'danger' },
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
        control: {
          kind: 'segmented',
          get options() {
            return [
              t('settings.sections.actionBar.barModeAuto'),
              t('settings.sections.actionBar.barModeCompact'),
              t('settings.sections.actionBar.barModeAlwaysOpen'),
            ]
          },
          get selected() {
            return t('settings.sections.actionBar.barModeAuto')
          },
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.outsideApp')
        },
        get hint() {
          return t('settings.sections.actionBar.outsideAppHint')
        },
        control: {
          kind: 'segmented',
          get options() {
            return [
              t('settings.sections.actionBar.outsideOff'),
              t('settings.sections.actionBar.outsideTray'),
              t('settings.sections.actionBar.outsideTaskbar'),
              t('settings.sections.actionBar.outsideSide'),
            ]
          },
          get selected() {
            return t('settings.sections.actionBar.outsideTray')
          },
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.showFlame')
        },
        get hint() {
          return t('settings.sections.actionBar.showFlameHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.showStepFlows')
        },
        get hint() {
          return t('settings.sections.actionBar.showStepFlowsHint')
        },
        control: { kind: 'switch', on: true },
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
        control: { kind: 'input', value: '8', unit: 's' },
      },
      {
        kind: 'group',
        get label() {
          return t('settings.sections.actionBar.systemNotificationsGroup')
        },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.errorOrTestFail')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.batchOrFeatureDone')
        },
        control: { kind: 'switch', on: false },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.actionBar.dnd')
        },
        get hint() {
          return t('settings.sections.actionBar.dndHint')
        },
        control: {
          kind: 'segmented',
          get options() {
            return [
              t('settings.sections.actionBar.dndOff'),
              t('settings.sections.actionBar.dndNight'),
              t('settings.sections.actionBar.dndFocus'),
            ]
          },
          get selected() {
            return t('settings.sections.actionBar.dndNight')
          },
        },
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
          return t('settings.sections.memorySkills.confirmFact')
        },
        get hint() {
          return t('settings.sections.memorySkills.confirmFactHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.extractFromArtifacts')
        },
        get hint() {
          return t('settings.sections.memorySkills.extractFromArtifactsHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.learnPreferences')
        },
        get hint() {
          return t('settings.sections.memorySkills.learnPreferencesHint')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.updateGraphCommit')
        },
        control: { kind: 'switch', on: true },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.memorySkills.warnOutdatedArtifact')
        },
        get hint() {
          return t('settings.sections.memorySkills.warnOutdatedArtifactHint')
        },
        control: { kind: 'switch', on: true },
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
          return t('settings.sections.usageLimits.warnAt')
        },
        control: { kind: 'input', value: '75', unit: '%' },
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
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.routing')
        },
        get hint() {
          return t('settings.sections.usageLimits.routingHint')
        },
        control: { kind: 'routing-table' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.economyConfig')
        },
        get hint() {
          return t('settings.sections.usageLimits.economyConfigHint')
        },
        control: { kind: 'economy-config' },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.usageLimits.advisorConfig')
        },
        get hint() {
          return t('settings.sections.usageLimits.advisorConfigHint')
        },
        control: { kind: 'advisor-config' },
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
          return t('settings.sections.privacy.telemetry')
        },
        get hint() {
          return t('settings.sections.privacy.telemetryHint')
        },
        control: { kind: 'switch', on: false },
      },
      {
        kind: 'row',
        get label() {
          return t('settings.sections.privacy.errorReports')
        },
        get hint() {
          return t('settings.sections.privacy.errorReportsHint')
        },
        control: { kind: 'switch', on: false },
      },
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
          return t('settings.sections.privacy.configBackup')
        },
        get hint() {
          return t('settings.sections.privacy.configBackupHint')
        },
        control: {
          kind: 'actions',
          actions: [
            {
              get label() {
                return t('settings.sections.privacy.export')
              },
              variant: 'quiet',
            },
            {
              get label() {
                return t('settings.sections.privacy.import')
              },
              variant: 'quiet',
            },
          ],
        },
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
