<script setup lang="ts">
import { computed, onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import packageJson from '../../../package.json'
import { applyAppLanguage, LANGUAGE_OPTIONS, normalizeAppLanguage, type AppLanguage } from '../../i18n'
import { useGraphScan } from '../memory/useGraphScan'
import { useAppPreferences, type ActionBarMode } from './useAppPreferences'
import ThemeSwitch from '../theme/ThemeSwitch.vue'
import { useFeed } from '../team/useFeed'
import { useTheme } from '../theme/useTheme'
import { useAvatarProfiles } from '../identities/useAvatarProfiles'
import { useProjects } from '../projects/useProjects'
import BypassWarning from '../permissions/BypassWarning.vue'
import { EXECUTION_MODE_INFO, EXECUTION_MODES, type ExecutionMode } from '../permissions/executionModes'
import { useExecutionMode } from '../permissions/useExecutionMode'
import { useModeChoice } from '../permissions/useModeChoice'
import { useConsole } from '../console/useConsole'
import { MOMENT_DEFINITIONS, useMoments } from '../balloon/useMoments'
import { useGuidedTour } from '../onboarding/useGuidedTour'
import { useUpdater } from '../updater/useUpdater'
import type { UpdateIntervalHours } from '../updater/updaterSchedule'
import { ECONOMY_AUTO_MODES, ECONOMY_LEVELS, useEconomy } from '../usage/useEconomy'
import RoutingTableEditor from '../routing/RoutingTableEditor.vue'
import EconomyConfigEditor from '../usage/EconomyConfigEditor.vue'
import { useUsage } from '../usage/useUsage'
import { primaryWindowsOf, providerDisplayName, renewsLabel } from '../usage/usagePlans'
import { useNavigation } from '../../shell/useNavigation'
import { useRail } from '../../shell/useRail'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiProgress from '../../ui/UiProgress.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { SettingsActionId, SettingsItem } from './configuracoesSample'
import {
  APP_LANGUAGE_SETTING_KEY,
  AUTO_PAUSE_ON_LIMIT_SETTING_KEY,
  CONTINUATION_ENABLED_SETTING_KEY,
  CONTINUATION_MAX_COUNT_SETTING_KEY,
  LEARNING_MODE_SETTING_KEY,
  LEARNING_TURN_CADENCE_SETTING_KEY,
  MEMORY_GRAPH_DETAIL_SETTING_KEY,
  NOTIFICATIONS_ENABLED_SETTING_KEY,
  USAGE_PAUSE_THRESHOLD_SETTING_KEY,
  AUTO_COMPACT_PERCENT_SETTING_KEY,
  eraseAllData,
  fetchSettings,
  saveSetting,
} from './settingsApi'

const { t } = useI18n()
const props = defineProps<{ item: SettingsItem }>()
const projects = useProjects()
const consoleStore = useConsole()
const feed = useFeed()
const executionMode = useExecutionMode()
const modeProjectId = computed(() => projects.selected?.id ?? null)
const { warningOpen: bypassWarningOpen, choose: chooseMode, acceptWarning: acceptBypassWarning } = useModeChoice(modeProjectId)
const projectMode = computed(() => executionMode.modeOf(modeProjectId.value))
const MODE_OPTIONS = computed(() => EXECUTION_MODES.map((mode) => ({ label: EXECUTION_MODE_INFO[mode].label, value: mode })))
const theme = useTheme()
const avatarProfiles = useAvatarProfiles()
const navigation = useNavigation()
const rail = useRail()
const RAIL_MODE_OPTIONS = computed(() => [
  { label: t('settings.sections.general.railExpanded'), value: 'expanded' },
  { label: t('settings.sections.general.railCollapsed'), value: 'collapsed' },
])
const railModeValue = computed(() => (rail.requested ? 'expanded' : 'collapsed'))
function chooseRailMode(value: string): void {
  rail.setExpanded(value === 'expanded')
}
const updater = useUpdater()
const usage = useUsage()
const moments = useMoments()
const prefs = useAppPreferences()
const graphScan = useGraphScan()
const ONBOARDING_PAGE = 'onboarding'
const ACTION_HANDLERS: Record<SettingsActionId, () => void> = {
  'rever-onboarding': () => {
    useGuidedTour().resetTour()
    navigation.goTo(ONBOARDING_PAGE)
  },
  'abrir-estatisticas': () => navigation.goTo('estatisticas'),
  'verificar-atualizacoes': () => void updater.check({ silent: false, presentation: 'modal' }),
  'reindexar-grafo': () => {
    if (projects.selected) {
      void graphScan.startScan(projects.selected)
    }
  },
}

// Espelha PERMISSION_GRANT_VALUES de src-tauri/src/db.rs.
const PERMISSION_GRANT_KEY = 'permission_grant'
const GRANT_CHOICES = ['session', 'once'] as const
type GrantChoice = (typeof GRANT_CHOICES)[number]
const DEFAULT_GRANT: GrantChoice = 'session'
const GRANT_OPTIONS = computed(() => [
  { label: t('settings.grantSession'), value: 'session' as GrantChoice },
  { label: t('settings.grantOnce'), value: 'once' as GrantChoice },
])
const UPDATE_INTERVAL_OPTIONS = computed(() => [
  { label: t('updater.toast.interval1h'), value: '1' },
  { label: t('updater.toast.interval4h'), value: '4' },
  { label: t('updater.toast.interval12h'), value: '12' },
  { label: t('updater.toast.interval24h'), value: '24' },
  { label: t('updater.toast.intervalOff'), value: '0' },
])
const ERROR_CLASSES = 'text-small text-danger'
const STACK_CLASSES = 'flex flex-col items-end gap-1'
// Limita a largura do controle: a mensagem de confirmação é longa e, sem limite, empurra o rótulo para uma coluna estreita.
const ERASE_CLASSES = `${STACK_CLASSES} max-w-md`

const grant = ref<GrantChoice>(DEFAULT_GRANT)
const grantError = ref<string | null>(null)
const autoPauseOnLimit = ref(false)
const autoPauseError = ref<string | null>(null)
const appLanguage = ref<AppLanguage>('auto')
const appLanguageError = ref<string | null>(null)
const LANGUAGE_SELECT_OPTIONS = computed(() =>
  LANGUAGE_OPTIONS.map((opt) => ({
    value: opt.value,
    label: opt.labelKey ? t(opt.labelKey) : opt.label,
  })),
)
const BAR_MODE_OPTIONS = computed((): readonly { label: string; value: ActionBarMode }[] => [
  { label: t('settings.sections.actionBar.barModeAuto'), value: 'auto' },
  { label: t('settings.sections.actionBar.barModeAlwaysOpen'), value: 'always-open' },
])

async function loadAppLanguageSetting(): Promise<void> {
  try {
    const all = await fetchSettings()
    appLanguage.value = normalizeAppLanguage(all[APP_LANGUAGE_SETTING_KEY])
  } catch {
    // Mantém padrão.
  }
}

async function chooseAppLanguage(next: string | undefined): Promise<void> {
  const normalized = normalizeAppLanguage(next)
  const prev = appLanguage.value
  appLanguage.value = normalized
  applyAppLanguage(normalized)
  appLanguageError.value = null
  try {
    await saveSetting(APP_LANGUAGE_SETTING_KEY, normalized)
  } catch (cause) {
    appLanguage.value = prev
    applyAppLanguage(prev)
    appLanguageError.value = cause instanceof Error ? cause.message : String(cause)
  }
}

const notificationsEnabled = ref(true)
const notificationsError = ref<string | null>(null)
const PAUSE_THRESHOLD_CHOICES = ['85', '90', '95', 'off'] as const
type PauseThresholdChoice = (typeof PAUSE_THRESHOLD_CHOICES)[number]
const economy = useEconomy()
const ECONOMY_LEVEL_OPTIONS = computed(() =>
  ECONOMY_LEVELS.map((value) => ({ label: t(`economy.level.${value}.label`), value })),
)
const ECONOMY_AUTO_OPTIONS = computed(() =>
  ECONOMY_AUTO_MODES.map((value) => ({ label: t(`settings.economyAuto.${value}`), value })),
)
const PAUSE_THRESHOLD_OPTIONS = computed((): readonly { label: string; value: PauseThresholdChoice }[] => [
  { label: '85%', value: '85' },
  { label: '90%', value: '90' },
  { label: '95%', value: '95' },
  { label: t('common.off'), value: 'off' },
])
const AUTO_COMPACT_CHOICES = ['50', '60', '70', '80', '90', 'off'] as const
type AutoCompactChoice = (typeof AUTO_COMPACT_CHOICES)[number]
const DEFAULT_AUTO_COMPACT: AutoCompactChoice = '70'
const AUTO_COMPACT_OPTIONS = computed((): readonly { label: string; value: AutoCompactChoice }[] =>
  AUTO_COMPACT_CHOICES.map((value) => ({ label: value === 'off' ? t('common.off') : `${value}%`, value })),
)
const autoCompact = ref<AutoCompactChoice>(DEFAULT_AUTO_COMPACT)
const autoCompactError = ref<string | null>(null)
const usagePauseThreshold = ref<PauseThresholdChoice>('90')
const usagePauseThresholdError = ref<string | null>(null)
const DEFAULT_CONTINUATION_ENABLED = true
const DEFAULT_CONTINUATION_MAX_COUNT = 5
const MIN_CONTINUATION_MAX_COUNT = 0
const MAX_CONTINUATION_MAX_COUNT = 50
const continuationEnabled = ref(DEFAULT_CONTINUATION_ENABLED)
const continuationEnabledError = ref<string | null>(null)
const continuationMaxCount = ref(DEFAULT_CONTINUATION_MAX_COUNT)
const continuationMaxCountError = ref<string | null>(null)
const LEARNING_MODES = ['ask', 'off', 'auto'] as const
type LearningModeChoice = (typeof LEARNING_MODES)[number]
const DEFAULT_LEARNING_MODE: LearningModeChoice = 'ask'
const LEARNING_MODE_OPTIONS = computed((): readonly { label: string; value: LearningModeChoice }[] => [
  { label: t('settings.learningAsk'), value: 'ask' },
  { label: t('settings.learningOff'), value: 'off' },
  { label: t('settings.learningAuto'), value: 'auto' },
])
const LEARNING_CADENCES = ['10', '20', '40', '0'] as const
type LearningCadenceChoice = (typeof LEARNING_CADENCES)[number]
const DEFAULT_LEARNING_CADENCE: LearningCadenceChoice = '20'
const LEARNING_CADENCE_OPTIONS = computed((): readonly { label: string; value: LearningCadenceChoice }[] => [
  { label: '10', value: '10' },
  { label: '20', value: '20' },
  { label: '40', value: '40' },
  { label: t('settings.learningOff'), value: '0' },
])
const learningMode = ref<LearningModeChoice>(DEFAULT_LEARNING_MODE)
const learningModeError = ref<string | null>(null)
const learningCadence = ref<LearningCadenceChoice>(DEFAULT_LEARNING_CADENCE)
const learningCadenceError = ref<string | null>(null)
const erasing = ref(false)
const eraseError = ref<string | null>(null)

async function eraseEverything(): Promise<void> {
  erasing.value = true
  eraseError.value = null
  try {
    await eraseAllData()
  } catch (error) {
    eraseError.value = t('settings.errors.eraseFailed', { error: String(error) })
    erasing.value = false
    return
  }
  consoleStore.forgetAll()
  try {
    await projects.load()
    await feed.restoreHistory()
    await theme.load()
    await avatarProfiles.load()
    navigation.goTo(ONBOARDING_PAGE)
  } catch (error) {
    eraseError.value = t('settings.errors.eraseReloadFailed', { error: String(error) })
  } finally {
    erasing.value = false
  }
}

function isGrantChoice(value: string | undefined): value is GrantChoice {
  return GRANT_CHOICES.some((choice) => choice === value)
}

async function loadGrant(): Promise<void> {
  try {
    const stored = (await fetchSettings())[PERMISSION_GRANT_KEY]
    if (isGrantChoice(stored)) {
      grant.value = stored
    }
  } catch (error) {
    grantError.value = t('settings.errors.readGrant', { error: String(error) })
  }
}

async function chooseGrant(next: GrantChoice): Promise<void> {
  grant.value = next
  try {
    await saveSetting(PERMISSION_GRANT_KEY, next)
    grantError.value = null
  } catch (error) {
    grantError.value = t('settings.errors.saveGrant', { error: String(error) })
  }
}

async function loadAutoPauseOnLimit(): Promise<void> {
  try {
    const stored = (await fetchSettings())[AUTO_PAUSE_ON_LIMIT_SETTING_KEY]
    autoPauseOnLimit.value = stored === 'true'
  } catch (error) {
    autoPauseError.value = t('settings.errors.readAutoPause', { error: String(error) })
  }
}

async function toggleAutoPauseOnLimit(next: boolean): Promise<void> {
  autoPauseOnLimit.value = next
  try {
    await saveSetting(AUTO_PAUSE_ON_LIMIT_SETTING_KEY, next ? 'true' : 'false')
    autoPauseError.value = null
  } catch (error) {
    autoPauseOnLimit.value = !next
    autoPauseError.value = t('settings.errors.saveAutoPause', { error: String(error) })
  }
}

async function loadContinuationEnabled(): Promise<void> {
  try {
    const stored = (await fetchSettings())[CONTINUATION_ENABLED_SETTING_KEY]
    continuationEnabled.value = stored === undefined ? DEFAULT_CONTINUATION_ENABLED : stored === 'true'
  } catch (error) {
    continuationEnabledError.value = t('settings.errors.readContinuation', { error: String(error) })
  }
}

async function toggleContinuationEnabled(next: boolean): Promise<void> {
  continuationEnabled.value = next
  try {
    await saveSetting(CONTINUATION_ENABLED_SETTING_KEY, next ? 'true' : 'false')
    continuationEnabledError.value = null
  } catch (error) {
    continuationEnabled.value = !next
    continuationEnabledError.value = t('settings.errors.saveContinuation', { error: String(error) })
  }
}

async function loadContinuationMaxCount(): Promise<void> {
  try {
    const stored = (await fetchSettings())[CONTINUATION_MAX_COUNT_SETTING_KEY]
    const parsed = stored !== undefined ? Number.parseInt(stored, 10) : DEFAULT_CONTINUATION_MAX_COUNT
    if (!Number.isNaN(parsed) && parsed >= MIN_CONTINUATION_MAX_COUNT && parsed <= MAX_CONTINUATION_MAX_COUNT) {
      continuationMaxCount.value = parsed
    }
  } catch (error) {
    continuationMaxCountError.value = t('settings.errors.readContinuationMax', { error: String(error) })
  }
}

async function commitContinuationMaxCount(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement
  const raw = Number.parseInt(input.value, 10)
  if (Number.isNaN(raw)) {
    input.value = String(continuationMaxCount.value)
    return
  }
  const clamped = Math.min(MAX_CONTINUATION_MAX_COUNT, Math.max(MIN_CONTINUATION_MAX_COUNT, raw))
  const previous = continuationMaxCount.value
  continuationMaxCount.value = clamped
  input.value = String(clamped)
  try {
    await saveSetting(CONTINUATION_MAX_COUNT_SETTING_KEY, String(clamped))
    continuationMaxCountError.value = null
  } catch (error) {
    continuationMaxCount.value = previous
    input.value = String(previous)
    continuationMaxCountError.value = t('settings.errors.saveContinuationMax', { error: String(error) })
  }
}

async function loadLearningMode(): Promise<void> {
  try {
    const stored = (await fetchSettings())[LEARNING_MODE_SETTING_KEY]
    if (LEARNING_MODES.some((m) => m === stored)) {
      learningMode.value = stored as LearningModeChoice
    }
  } catch (error) {
    learningModeError.value = t('settings.errors.readLearningMode', { error: String(error) })
  }
}

async function chooseLearningMode(next: string): Promise<void> {
  if (!LEARNING_MODES.some((m) => m === next)) return
  const prev = learningMode.value
  learningMode.value = next as LearningModeChoice
  try {
    await saveSetting(LEARNING_MODE_SETTING_KEY, next)
    learningModeError.value = null
  } catch (error) {
    learningMode.value = prev
    learningModeError.value = t('settings.errors.saveLearningMode', { error: String(error) })
  }
}

async function loadLearningCadence(): Promise<void> {
  try {
    const stored = (await fetchSettings())[LEARNING_TURN_CADENCE_SETTING_KEY]
    if (LEARNING_CADENCES.some((c) => c === stored)) {
      learningCadence.value = stored as LearningCadenceChoice
    }
  } catch (error) {
    learningCadenceError.value = t('settings.errors.readLearningCadence', { error: String(error) })
  }
}

const MEMORY_GRAPH_DETAILS = ['minimal', 'balanced', 'detailed'] as const
type MemoryGraphDetailChoice = (typeof MEMORY_GRAPH_DETAILS)[number]
const MEMORY_GRAPH_DETAIL_OPTIONS = computed(() => [
  { label: t('settings.sections.memorySkills.detailMinimal'), value: 'minimal' },
  { label: t('settings.sections.memorySkills.detailBalanced'), value: 'balanced' },
  { label: t('settings.sections.memorySkills.detailDetailed'), value: 'detailed' },
])
const memoryGraphDetail = ref<MemoryGraphDetailChoice>('balanced')
const memoryGraphDetailError = ref<string | null>(null)

async function loadMemoryGraphDetail(): Promise<void> {
  try {
    const stored = (await fetchSettings())[MEMORY_GRAPH_DETAIL_SETTING_KEY]
    if (MEMORY_GRAPH_DETAILS.some((d) => d === stored)) {
      memoryGraphDetail.value = stored as MemoryGraphDetailChoice
    }
  } catch (error) {
    memoryGraphDetailError.value = String(error)
  }
}

async function chooseMemoryGraphDetail(next: string): Promise<void> {
  if (!MEMORY_GRAPH_DETAILS.some((d) => d === next)) return
  const prev = memoryGraphDetail.value
  memoryGraphDetail.value = next as MemoryGraphDetailChoice
  try {
    await saveSetting(MEMORY_GRAPH_DETAIL_SETTING_KEY, next)
    memoryGraphDetailError.value = null
  } catch (error) {
    memoryGraphDetail.value = prev
    memoryGraphDetailError.value = String(error)
  }
}

async function chooseLearningCadence(next: string): Promise<void> {
  if (!LEARNING_CADENCES.some((c) => c === next)) return
  const prev = learningCadence.value
  learningCadence.value = next as LearningCadenceChoice
  try {
    await saveSetting(LEARNING_TURN_CADENCE_SETTING_KEY, next)
    learningCadenceError.value = null
  } catch (error) {
    learningCadence.value = prev
    learningCadenceError.value = t('settings.errors.saveLearningCadence', { error: String(error) })
  }
}

async function loadUsagePauseThreshold(): Promise<void> {
  try {
    const stored = (await fetchSettings())[USAGE_PAUSE_THRESHOLD_SETTING_KEY]
    if (PAUSE_THRESHOLD_CHOICES.some((c) => c === stored)) {
      usagePauseThreshold.value = stored as PauseThresholdChoice
    }
  } catch (error) {
    usagePauseThresholdError.value = t('settings.errors.readUsageThreshold', { error: String(error) })
  }
}

async function chooseUsagePauseThreshold(next: PauseThresholdChoice): Promise<void> {
  const prev = usagePauseThreshold.value
  usagePauseThreshold.value = next
  try {
    await saveSetting(USAGE_PAUSE_THRESHOLD_SETTING_KEY, next)
    usagePauseThresholdError.value = null
  } catch (error) {
    usagePauseThreshold.value = prev
    usagePauseThresholdError.value = t('settings.errors.saveUsageThreshold', { error: String(error) })
  }
}

async function loadAutoCompact(): Promise<void> {
  try {
    const stored = (await fetchSettings())[AUTO_COMPACT_PERCENT_SETTING_KEY]
    if (AUTO_COMPACT_CHOICES.some((choice) => choice === stored)) {
      autoCompact.value = stored as AutoCompactChoice
    }
  } catch (error) {
    autoCompactError.value = t('settings.errors.readUsageThreshold', { error: String(error) })
  }
}

async function chooseAutoCompact(next: AutoCompactChoice): Promise<void> {
  const previous = autoCompact.value
  autoCompact.value = next
  try {
    await saveSetting(AUTO_COMPACT_PERCENT_SETTING_KEY, next)
    autoCompactError.value = null
  } catch (error) {
    autoCompact.value = previous
    autoCompactError.value = t('settings.errors.saveUsageThreshold', { error: String(error) })
  }
}

async function loadNotificationsEnabled(): Promise<void> {
  try {
    const stored = (await fetchSettings())[NOTIFICATIONS_ENABLED_SETTING_KEY]
    notificationsEnabled.value = stored === undefined ? true : stored === 'true'
  } catch (error) {
    notificationsError.value = t('settings.errors.readNotifications', { error: String(error) })
  }
}

async function toggleNotificationsEnabled(next: boolean): Promise<void> {
  notificationsEnabled.value = next
  try {
    await saveSetting(NOTIFICATIONS_ENABLED_SETTING_KEY, next ? 'true' : 'false')
    notificationsError.value = null
  } catch (error) {
    notificationsEnabled.value = !next
    notificationsError.value = t('settings.errors.saveNotifications', { error: String(error) })
  }
}

onMounted(() => {
  if (props.item.kind === 'row' && props.item.control.kind === 'app-version') {
    void updater.ensureVersion()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'permission-grant') {
    void loadGrant()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'auto-pause-on-limit') {
    void loadAutoPauseOnLimit()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'usage-pause-threshold') {
    void loadUsagePauseThreshold()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'auto-compact-percent') {
    void loadAutoCompact()
  }
  if (props.item.kind === 'row' && (props.item.control.kind === 'economy-level' || props.item.control.kind === 'economy-auto')) {
    void economy.load()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'continuation-enabled') {
    void loadContinuationEnabled()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'continuation-max-count') {
    void loadContinuationMaxCount()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'learning-mode') {
    void loadLearningMode()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'learning-turn-cadence') {
    void loadLearningCadence()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'memory-graph-detail') {
    void loadMemoryGraphDetail()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'app-language') {
    void loadAppLanguageSetting()
  }
  if (
    props.item.kind === 'row' &&
    (props.item.control.kind === 'actionbar-mode' ||
      props.item.control.kind === 'actionbar-show-flame' ||
      props.item.control.kind === 'actionbar-show-steps' ||
      props.item.control.kind === 'balloon-duration') &&
    !prefs.loaded
  ) {
    void prefs.load()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'notifications-enabled') {
    void loadNotificationsEnabled()
  }
  if (props.item.kind === 'row' && props.item.control.kind === 'execution-mode' && modeProjectId.value !== null) {
    void executionMode.load(modeProjectId.value)
  }
  if (props.item.kind === 'moments' && !moments.loaded) {
    void moments.load()
  }
})

const ROW_CLASSES = 'flex flex-wrap items-center gap-x-3.5 gap-y-2 border-t border-line py-3'
const PANEL_BODY_CLASSES = 'mb-3 rounded-md bg-surface-2/60 p-4'
const PANEL_EDITORS = { 'routing-table': RoutingTableEditor, 'economy-config': EconomyConfigEditor }
const panelOpen = ref(false)
const panelBodyId = useId()
const CONTROL_CLASSES = 'flex max-w-full flex-none flex-wrap items-center justify-end gap-2'
const INPUT_CLASSES =
  'h-9 w-18 rounded-md border border-line bg-surface px-2.5 text-control text-ink disabled:opacity-40'
const CLI_ROW_CLASSES = 'grid grid-cols-[40px_minmax(0,1fr)] items-center gap-3.5 border-t border-line py-3 sm:grid-cols-[40px_minmax(0,1fr)_auto]'
const CLI_CODE_CLASSES = 'grid size-10 place-items-center rounded-md bg-surface-2 font-mono text-label font-medium'
const MOMENTS_CLASSES = 'grid grid-cols-1 gap-2 border-t border-line py-3 sm:grid-cols-3'
const MOMENT_CLASSES = 'flex items-center gap-2.5 rounded-md border px-3 py-2.5'
const MOMENT_ON_CLASSES = HAND_SELECTED_CLASSES
const MOMENT_OFF_CLASSES = 'border-line bg-surface'
const CODE_CLASSES: Record<'plain' | 'ok' | 'danger', string> = {
  plain: 'font-mono text-caption text-muted',
  ok: 'rounded-sm bg-ok-soft px-2 py-0.5 font-mono text-small text-ok',
  danger: 'rounded-sm bg-danger/10 px-2 py-0.5 font-mono text-small text-danger',
}
const KEY_CLASSES = 'rounded-sm border border-line bg-surface-2 px-1.5 font-mono text-small text-ink'

function toOptions(labels: readonly string[]) {
  return labels.map((label) => ({ label, value: label }))
}
</script>

<template>
  <div v-if="item.kind === 'group'" class="flex flex-col gap-0.5 pt-4 pb-1">
    <span class="text-small font-semibold text-muted">{{ item.label }}</span>
    <span v-if="item.hint" class="text-small text-muted">{{ item.hint }}</span>
  </div>

  <p v-else-if="item.kind === 'note'" class="pt-3 text-caption text-muted">{{ item.text }}</p>

  <div v-else-if="item.kind === 'cli'" :class="CLI_ROW_CLASSES">
    <span :class="CLI_CODE_CLASSES" aria-hidden="true">{{ item.code }}</span>
    <div class="flex min-w-0 flex-col gap-1">
      <span class="flex items-baseline gap-2">
        <span class="text-control font-semibold">{{ item.name }}</span>
        <span class="text-caption text-muted">{{ item.version }}</span>
      </span>
      <span class="flex flex-wrap items-center gap-1.5 text-caption text-ink">
        <span class="size-1.75 rounded-full bg-ok" aria-hidden="true" />
        {{ item.status }}
        <span class="text-muted">{{ item.detail }}</span>
      </span>
    </div>
    <UiButton variant="quiet" size="sm" disabled>{{ item.action }}</UiButton>
  </div>

  <div v-else-if="item.kind === 'usage'" class="flex flex-col gap-2 border-t border-line py-3">
    <div class="flex items-baseline gap-2">
      <span class="text-control">{{ item.label }}</span>
      <span class="ml-auto text-caption text-muted">{{ item.detail }}</span>
    </div>
    <UiProgress :value="item.percent" />
  </div>

  <div v-else-if="item.kind === 'live-usage'" class="flex flex-col gap-3 border-t border-line py-3">
    <template v-if="usage.providerList.length > 0">
      <template v-for="provider in usage.providerList" :key="provider.providerId">
        <div
          v-for="window in primaryWindowsOf(provider)"
          :key="`${provider.providerId}-${window.label}`"
          class="flex flex-col gap-1.5"
        >
          <div class="flex items-baseline gap-2">
            <span class="text-control">{{ providerDisplayName(provider) }} · {{ window.label }}</span>
            <span class="ml-auto text-caption text-muted">
              {{ window.percent }}% · {{ renewsLabel(window.resetsAt, Date.now()) }}
            </span>
          </div>
          <UiProgress :value="window.percent" />
        </div>
      </template>
    </template>
    <p v-else class="text-caption text-muted">{{ t('settings.noPlanUsage') }}</p>
  </div>

  <div v-else-if="item.kind === 'panel'" :data-testid="`settings-panel-${item.editor}`">
    <div :class="ROW_CLASSES">
      <div class="flex min-w-0 flex-1 basis-48 flex-col gap-0.5">
        <span class="text-control">{{ item.label }}</span>
        <span v-if="item.hint" class="text-small text-muted">{{ item.hint }}</span>
      </div>
      <UiButton
        variant="quiet"
        size="sm"
        :aria-expanded="panelOpen"
        :aria-controls="panelBodyId"
        @press="panelOpen = !panelOpen"
      >
        {{ panelOpen ? t('settings.panelClose') : t('settings.panelOpen') }}
      </UiButton>
    </div>
    <div v-if="panelOpen" :id="panelBodyId" :class="PANEL_BODY_CLASSES">
      <component :is="PANEL_EDITORS[item.editor]" />
    </div>
  </div>

  <div v-else-if="item.kind === 'moments'" :class="MOMENTS_CLASSES">
    <div
      v-for="moment in MOMENT_DEFINITIONS"
      :key="moment.kind"
      :class="[MOMENT_CLASSES, moments.preferences[moment.kind] ? MOMENT_ON_CLASSES : MOMENT_OFF_CLASSES]"
    >
      <div class="flex min-w-0 flex-1 flex-col gap-0.5">
        <span class="text-control">{{ moment.label }}</span>
        <span class="text-small text-muted">{{ moment.hint }}</span>
      </div>
      <UiSwitch
        :model-value="moments.preferences[moment.kind]"
        :label="moment.label"
        @update:model-value="moments.setEnabled(moment.kind, $event)"
      />
    </div>
    <p v-if="moments.saveError" role="alert" :class="ERROR_CLASSES">{{ moments.saveError }}</p>
  </div>

  <div v-else :class="ROW_CLASSES">
    <div class="flex min-w-0 flex-1 basis-48 flex-col gap-0.5">
      <span class="text-control">{{ item.label }}</span>
      <span v-if="item.hint" class="text-small text-muted">{{ item.hint }}</span>
    </div>

    <div :class="CONTROL_CLASSES">
      <ThemeSwitch v-if="item.control.kind === 'theme'" />
      <UiSegmented
        v-else-if="item.control.kind === 'rail-mode'"
        :options="RAIL_MODE_OPTIONS"
        :model-value="railModeValue"
        :label="item.label"
        @update:model-value="chooseRailMode"
      />
      <div v-else-if="item.control.kind === 'app-version'" :class="STACK_CLASSES">
        <div class="flex items-baseline gap-1.5">
          <b class="text-control text-ink">{{ updater.currentVersion ?? packageJson.version }}</b>
          <span class="text-small text-muted">
            {{ updater.checking ? t('settings.checking') : (updater.readyText ?? (updater.status === 'idle' ? t('settings.upToDate') : updater.status)) }}
          </span>
        </div>
        <p v-if="updater.checkError" role="alert" :class="ERROR_CLASSES">{{ updater.checkError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'app-language'" :class="STACK_CLASSES">
        <UiSelect
          :options="LANGUAGE_SELECT_OPTIONS"
          :model-value="appLanguage"
          :label="item.label"
          @update:model-value="chooseAppLanguage"
        />
        <p v-if="appLanguageError" role="alert" :class="ERROR_CLASSES">{{ appLanguageError }}</p>
      </div>
      <UiSegmented
        v-else-if="item.control.kind === 'actionbar-mode'"
        :options="BAR_MODE_OPTIONS"
        :model-value="prefs.actionBarMode"
        :label="item.label"
        @update:model-value="void prefs.setActionBarMode($event as ActionBarMode)"
      />
      <UiSelect
        v-else-if="item.control.kind === 'update-check-interval'"
        :options="UPDATE_INTERVAL_OPTIONS"
        :model-value="String(updater.checkIntervalHours)"
        :label="item.label"
        @update:model-value="updater.setCheckIntervalHours(Number($event) as UpdateIntervalHours)"
      />
      <UiSwitch
        v-else-if="item.control.kind === 'actionbar-show-flame'"
        :model-value="prefs.actionBarShowFlame"
        :label="item.label"
        @update:model-value="void prefs.setActionBarShowFlame($event)"
      />
      <UiSwitch
        v-else-if="item.control.kind === 'actionbar-show-steps'"
        :model-value="prefs.actionBarShowSteps"
        :label="item.label"
        @update:model-value="void prefs.setActionBarShowSteps($event)"
      />
      <div v-else-if="item.control.kind === 'balloon-duration'" class="flex items-center gap-2">
        <input
          type="number"
          min="3"
          max="60"
          :value="prefs.balloonDurationSec"
          :aria-label="item.label"
          :class="INPUT_CLASSES"
          @change="void prefs.setBalloonDurationSec(Number(($event.target as HTMLInputElement).value))"
        />
        <span class="text-caption text-muted">s</span>
      </div>
      <div v-else-if="item.control.kind === 'notifications-enabled'" :class="STACK_CLASSES">
        <UiSwitch
          :model-value="notificationsEnabled"
          :label="t('settings.nativeNotificationsLabel')"
          @update:model-value="toggleNotificationsEnabled"
        />
        <p v-if="notificationsError" role="alert" :class="ERROR_CLASSES">{{ notificationsError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'permission-grant'" :class="STACK_CLASSES">
        <UiSegmented
          :options="GRANT_OPTIONS"
          :model-value="grant"
          :label="t('settings.commandApprovalLabel')"
          @update:model-value="chooseGrant"
        />
        <p v-if="grantError" role="alert" :class="ERROR_CLASSES">{{ grantError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'execution-mode'" :class="STACK_CLASSES" data-testid="execution-mode-setting">
        <span v-if="modeProjectId === null" class="text-small text-muted">{{ t('settings.selectProject') }}</span>
        <UiSelect
          v-else
          :model-value="projectMode"
          :options="MODE_OPTIONS"
          :label="t('settings.executionModeLabel')"
          @update:model-value="chooseMode($event as ExecutionMode)"
        />
        <p v-if="modeProjectId !== null" class="text-small" :class="EXECUTION_MODE_INFO[projectMode].warn ? 'text-warn-text' : 'text-muted'">
          {{ EXECUTION_MODE_INFO[projectMode].description }}
        </p>
        <p v-if="executionMode.error" role="alert" :class="ERROR_CLASSES">{{ executionMode.error }}</p>
        <BypassWarning v-model:open="bypassWarningOpen" @accept="acceptBypassWarning" />
      </div>
      <div v-else-if="item.control.kind === 'auto-pause-on-limit'" :class="STACK_CLASSES">
        <UiSwitch
          :model-value="autoPauseOnLimit"
          :label="t('settings.autoPauseOnLimitLabel')"
          data-testid="auto-pause-on-limit-switch"
          @update:model-value="toggleAutoPauseOnLimit"
        />
        <p v-if="autoPauseError" role="alert" :class="ERROR_CLASSES">{{ autoPauseError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'usage-pause-threshold'" :class="STACK_CLASSES">
        <UiSegmented
          :options="PAUSE_THRESHOLD_OPTIONS"
          :model-value="usagePauseThreshold"
          :label="t('settings.usagePauseThresholdLabel')"
          data-testid="usage-pause-threshold-segmented"
          @update:model-value="chooseUsagePauseThreshold"
        />
        <p v-if="usagePauseThresholdError" role="alert" :class="ERROR_CLASSES">{{ usagePauseThresholdError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'economy-level'" :class="STACK_CLASSES">
        <UiSegmented
          :options="ECONOMY_LEVEL_OPTIONS"
          :model-value="economy.level"
          :label="t('settings.economyLevelLabel')"
          data-testid="economy-level-segmented"
          @update:model-value="economy.setLevel"
        />
        <p v-if="economy.error" role="alert" :class="ERROR_CLASSES">{{ economy.error }}</p>
      </div>
      <div v-else-if="item.control.kind === 'auto-compact-percent'" :class="STACK_CLASSES">
        <UiSegmented
          :options="AUTO_COMPACT_OPTIONS"
          :model-value="autoCompact"
          :label="t('settings.autoCompactLabel')"
          data-testid="auto-compact-segmented"
          @update:model-value="chooseAutoCompact"
        />
        <p v-if="autoCompactError" role="alert" :class="ERROR_CLASSES">{{ autoCompactError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'economy-auto'" :class="STACK_CLASSES">
        <UiSegmented
          :options="ECONOMY_AUTO_OPTIONS"
          :model-value="economy.auto"
          :label="t('settings.economyAutoLabel')"
          data-testid="economy-auto-segmented"
          @update:model-value="economy.setAuto"
        />
      </div>
      <div v-else-if="item.control.kind === 'continuation-enabled'" :class="STACK_CLASSES">
        <UiSwitch
          :model-value="continuationEnabled"
          :label="t('settings.continuationEnabledLabel')"
          data-testid="continuation-enabled-switch"
          @update:model-value="toggleContinuationEnabled"
        />
        <p v-if="continuationEnabledError" role="alert" :class="ERROR_CLASSES">{{ continuationEnabledError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'continuation-max-count'" :class="STACK_CLASSES">
        <div class="flex items-center gap-2">
          <input
            :value="continuationMaxCount"
            type="number"
            :min="MIN_CONTINUATION_MAX_COUNT"
            :max="MAX_CONTINUATION_MAX_COUNT"
            :aria-label="item.label"
            data-testid="continuation-max-count-input"
            :class="[INPUT_CLASSES, INK_FOCUS_CLASSES]"
            @change="commitContinuationMaxCount"
          />
          <span class="text-caption text-muted">{{ t('settings.turnsUnit') }}</span>
        </div>
        <p v-if="continuationMaxCountError" role="alert" :class="ERROR_CLASSES">{{ continuationMaxCountError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'learning-mode'" :class="STACK_CLASSES">
        <UiSegmented
          :options="LEARNING_MODE_OPTIONS"
          :model-value="learningMode"
          :label="t('settings.learningModeLabel')"
          data-testid="learning-mode-segmented"
          @update:model-value="chooseLearningMode"
        />
        <p v-if="learningModeError" role="alert" :class="ERROR_CLASSES">{{ learningModeError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'learning-turn-cadence'" :class="STACK_CLASSES">
        <UiSegmented
          :options="LEARNING_CADENCE_OPTIONS"
          :model-value="learningCadence"
          :label="t('settings.learningCadenceLabel')"
          data-testid="learning-turn-cadence-segmented"
          @update:model-value="chooseLearningCadence"
        />
        <p v-if="learningCadenceError" role="alert" :class="ERROR_CLASSES">{{ learningCadenceError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'memory-graph-detail'" :class="STACK_CLASSES">
        <UiSegmented
          :options="MEMORY_GRAPH_DETAIL_OPTIONS"
          :model-value="memoryGraphDetail"
          :label="item.label"
          data-testid="memory-graph-detail-segmented"
          @update:model-value="chooseMemoryGraphDetail"
        />
        <p v-if="memoryGraphDetailError" role="alert" :class="ERROR_CLASSES">{{ memoryGraphDetailError }}</p>
      </div>
      <div v-else-if="item.control.kind === 'erase-data'" :class="ERASE_CLASSES">
        <UiConfirm
          :label="t('settings.eraseLabel')"
          :message="t('settings.eraseMessage')"
          :confirm-label="t('settings.eraseConfirm')"
          :busy="erasing"
          @confirm="eraseEverything"
        />
        <p v-if="eraseError" role="alert" :class="ERROR_CLASSES">{{ eraseError }}</p>
      </div>
      <UiSwitch v-else-if="item.control.kind === 'switch'" :model-value="item.control.on" :label="item.label" disabled />
      <UiSegmented
        v-else-if="item.control.kind === 'segmented'"
        :options="toOptions(item.control.options)"
        :model-value="item.control.selected"
        :label="item.label"
        disabled
      />
      <UiSelect
        v-else-if="item.control.kind === 'select'"
        :options="toOptions(item.control.options)"
        :model-value="item.control.options[0]"
        :label="item.label"
        disabled
      />
      <template v-else-if="item.control.kind === 'input'">
        <input :value="item.control.value" :aria-label="item.label" :class="INPUT_CLASSES" disabled />
        <span v-if="item.control.unit" class="text-caption text-muted">{{ item.control.unit }}</span>
      </template>
      <template v-else-if="item.control.kind === 'value'">
        <span class="text-control font-medium">{{ item.control.text }}</span>
        <span class="text-caption text-muted">{{ item.control.note }}</span>
      </template>
      <template v-else-if="item.control.kind === 'code'">
        <span v-for="value in item.control.values" :key="value" :class="CODE_CLASSES[item.control.tone ?? 'plain']">
          {{ value }}
        </span>
      </template>
      <template v-else-if="item.control.kind === 'keys'">
        <kbd v-for="key in item.control.keys" :key="key" :class="KEY_CLASSES">{{ key }}</kbd>
      </template>
      <div v-else-if="item.control.kind === 'actions'" :class="STACK_CLASSES">
        <div class="flex flex-wrap items-center justify-end gap-2">
          <UiButton
            v-for="action in item.control.actions"
            :key="action.label"
            :variant="action.variant"
            size="sm"
            :disabled="!action.id || (action.id === 'verificar-atualizacoes' && updater.checking) || (action.id === 'reindexar-grafo' && (!projects.selected || graphScan.scanningProjectId !== null))"
            @press="action.id && ACTION_HANDLERS[action.id]()"
          >
            {{ action.id === 'verificar-atualizacoes' && updater.checking ? t('settings.checking') : action.label }}
          </UiButton>
        </div>
        <template v-if="item.control.actions.some((a) => a.id === 'verificar-atualizacoes')">
          <p v-if="updater.checkError" role="alert" :class="ERROR_CLASSES">{{ updater.checkError }}</p>
          <p v-else-if="updater.readyText" class="text-small text-ok">{{ updater.readyText }}</p>
          <p v-else-if="updater.upToDate" class="text-small text-muted">{{ t('settings.upToDate') }}</p>
        </template>
      </div>
    </div>
  </div>
</template>
