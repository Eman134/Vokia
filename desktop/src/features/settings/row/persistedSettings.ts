import { i18n } from '../../../i18n'
import {
  ARTIFACT_TRIAGE_OPEN_SETTING_KEY,
  AUTO_COMPACT_PERCENT_SETTING_KEY,
  AUTO_PAUSE_ON_LIMIT_SETTING_KEY,
  CONTINUATION_ENABLED_SETTING_KEY,
  LEARNING_MODE_SETTING_KEY,
  LEARNING_TURN_CADENCE_SETTING_KEY,
  MEMORY_GRAPH_DETAIL_SETTING_KEY,
  NOTIFICATIONS_ENABLED_SETTING_KEY,
  PROVIDER_AUTO_UPDATE_SETTING_KEY,
  TERMINAL_HIBERNATION_SETTING_KEY,
  TURN_USAGE_ALERT_SETTING_KEY,
  USAGE_PAUSE_THRESHOLD_SETTING_KEY,
} from '../settingsApi'
import { formatTokenCount } from '../../team/messageUsageFormat'
import type { PersistedSettingSpec } from './usePersistedSetting'

const t = (key: string) => i18n.global.t(key)
const TRUE = 'true'
const FALSE = 'false'
const OFF = 'off'

export interface ChoiceOption {
  label: string
  value: string
}

export interface ChoiceSettingSpec extends PersistedSettingSpec {
  widget: 'switch' | 'segmented'
  labelKey?: string
  testId?: string
  // Lido na renderização para acompanhar a troca de idioma.
  options?: () => readonly ChoiceOption[]
}

function oneOf(choices: readonly string[]) {
  return (stored: string | undefined) => (stored !== undefined && choices.includes(stored) ? stored : null)
}

function percentOptions(choices: readonly string[]): () => readonly ChoiceOption[] {
  return () => choices.map((value) => ({ label: value === OFF ? t('common.off') : `${value}%`, value }))
}

function switchSpec(key: string, initial: boolean, errorStem: string, labelKey: string, testId?: string): ChoiceSettingSpec {
  return {
    widget: 'switch',
    key,
    initial: initial ? TRUE : FALSE,
    parse: oneOf([TRUE, FALSE]),
    readErrorKey: `settings.errors.read${errorStem}`,
    saveErrorKey: `settings.errors.save${errorStem}`,
    labelKey,
    testId,
  }
}

// Espelha PERMISSION_GRANT_VALUES de src-tauri/src/db.rs.
const PERMISSION_GRANT_KEY = 'permission_grant'
const GRANT_CHOICES = ['session', 'once'] as const
const PAUSE_THRESHOLD_CHOICES = ['85', '90', '95', OFF] as const
const AUTO_COMPACT_CHOICES = ['50', '60', '70', '80', '90', OFF] as const
// Espelha TURN_USAGE_ALERT_VALUES de src-tauri/src/db/settings.rs.
const TURN_USAGE_ALERT_CHOICES = ['1000000', '3000000', '5000000', OFF] as const
// Espelha TERMINAL_HIBERNATION_VALUES de src-tauri/src/db/settings.rs.
const HIBERNATION_CHOICES = ['15', '30', '60', OFF] as const
const LEARNING_MODES = ['ask', OFF, 'auto'] as const
const LEARNING_CADENCES = ['10', '20', '40', '0'] as const
const LEARNING_CADENCE_OFF = '0'
const MEMORY_GRAPH_DETAILS = ['minimal', 'balanced', 'detailed'] as const

export const CHOICE_SETTINGS = {
  'notifications-enabled': switchSpec(NOTIFICATIONS_ENABLED_SETTING_KEY, true, 'Notifications', 'settings.nativeNotificationsLabel'),
  'auto-pause-on-limit': switchSpec(AUTO_PAUSE_ON_LIMIT_SETTING_KEY, false, 'AutoPause', 'settings.autoPauseOnLimitLabel', 'auto-pause-on-limit-switch'),
  'continuation-enabled': switchSpec(CONTINUATION_ENABLED_SETTING_KEY, true, 'Continuation', 'settings.continuationEnabledLabel', 'continuation-enabled-switch'),
  'provider-auto-update': switchSpec(PROVIDER_AUTO_UPDATE_SETTING_KEY, true, 'ProviderAutoUpdate', 'settings.providerAutoUpdateLabel', 'provider-auto-update-switch'),
  'artifact-triage-open': switchSpec(ARTIFACT_TRIAGE_OPEN_SETTING_KEY, false, 'ArtifactTriageOpen', 'settings.artifactTriageOpenLabel', 'artifact-triage-open-switch'),
  'permission-grant': {
    widget: 'segmented',
    key: PERMISSION_GRANT_KEY,
    initial: 'session',
    parse: oneOf(GRANT_CHOICES),
    readErrorKey: 'settings.errors.readGrant',
    saveErrorKey: 'settings.errors.saveGrant',
    labelKey: 'settings.commandApprovalLabel',
    options: () => [
      { label: t('settings.grantSession'), value: 'session' },
      { label: t('settings.grantOnce'), value: 'once' },
    ],
  },
  'usage-pause-threshold': {
    widget: 'segmented',
    key: USAGE_PAUSE_THRESHOLD_SETTING_KEY,
    initial: '90',
    parse: oneOf(PAUSE_THRESHOLD_CHOICES),
    readErrorKey: 'settings.errors.readUsageThreshold',
    saveErrorKey: 'settings.errors.saveUsageThreshold',
    labelKey: 'settings.usagePauseThresholdLabel',
    testId: 'usage-pause-threshold-segmented',
    options: percentOptions(PAUSE_THRESHOLD_CHOICES),
  },
  'auto-compact-percent': {
    widget: 'segmented',
    key: AUTO_COMPACT_PERCENT_SETTING_KEY,
    initial: '70',
    parse: oneOf(AUTO_COMPACT_CHOICES),
    readErrorKey: 'settings.errors.readAutoCompact',
    saveErrorKey: 'settings.errors.saveAutoCompact',
    labelKey: 'settings.autoCompactLabel',
    testId: 'auto-compact-segmented',
    options: percentOptions(AUTO_COMPACT_CHOICES),
  },
  'turn-usage-alert': {
    widget: 'segmented',
    key: TURN_USAGE_ALERT_SETTING_KEY,
    initial: '3000000',
    parse: oneOf(TURN_USAGE_ALERT_CHOICES),
    readErrorKey: 'settings.errors.readTurnUsageAlert',
    saveErrorKey: 'settings.errors.saveTurnUsageAlert',
    labelKey: 'settings.turnUsageAlertLabel',
    testId: 'turn-usage-alert-segmented',
    options: () =>
      TURN_USAGE_ALERT_CHOICES.map((value) => ({ label: value === OFF ? t('common.off') : formatTokenCount(Number(value)), value })),
  },
  'terminal-hibernation': {
    widget: 'segmented',
    key: TERMINAL_HIBERNATION_SETTING_KEY,
    initial: '30',
    parse: oneOf(HIBERNATION_CHOICES),
    readErrorKey: 'settings.errors.readTerminalHibernation',
    saveErrorKey: 'settings.errors.saveTerminalHibernation',
    labelKey: 'settings.terminalHibernationLabel',
    testId: 'terminal-hibernation-segmented',
    options: () => HIBERNATION_CHOICES.map((value) => ({ label: value === OFF ? t('common.off') : `${value} min`, value })),
  },
  'learning-mode': {
    widget: 'segmented',
    key: LEARNING_MODE_SETTING_KEY,
    initial: 'ask',
    parse: oneOf(LEARNING_MODES),
    readErrorKey: 'settings.errors.readLearningMode',
    saveErrorKey: 'settings.errors.saveLearningMode',
    labelKey: 'settings.learningModeLabel',
    testId: 'learning-mode-segmented',
    options: () => [
      { label: t('settings.learningAsk'), value: 'ask' },
      { label: t('settings.learningOff'), value: OFF },
      { label: t('settings.learningAuto'), value: 'auto' },
    ],
  },
  'learning-turn-cadence': {
    widget: 'segmented',
    key: LEARNING_TURN_CADENCE_SETTING_KEY,
    initial: '20',
    parse: oneOf(LEARNING_CADENCES),
    readErrorKey: 'settings.errors.readLearningCadence',
    saveErrorKey: 'settings.errors.saveLearningCadence',
    labelKey: 'settings.learningCadenceLabel',
    testId: 'learning-turn-cadence-segmented',
    options: () => LEARNING_CADENCES.map((value) => ({ label: value === LEARNING_CADENCE_OFF ? t('settings.learningOff') : value, value })),
  },
  'memory-graph-detail': {
    widget: 'segmented',
    key: MEMORY_GRAPH_DETAIL_SETTING_KEY,
    initial: 'balanced',
    parse: oneOf(MEMORY_GRAPH_DETAILS),
    readErrorKey: 'settings.errors.readGraphDetail',
    saveErrorKey: 'settings.errors.saveGraphDetail',
    testId: 'memory-graph-detail-segmented',
    options: () => [
      { label: t('settings.sections.memorySkills.detailMinimal'), value: 'minimal' },
      { label: t('settings.sections.memorySkills.detailBalanced'), value: 'balanced' },
      { label: t('settings.sections.memorySkills.detailDetailed'), value: 'detailed' },
    ],
  },
} satisfies Record<string, ChoiceSettingSpec>

export type ChoiceSettingKind = keyof typeof CHOICE_SETTINGS

export function isChoiceSetting(kind: string): kind is ChoiceSettingKind {
  return kind in CHOICE_SETTINGS
}
