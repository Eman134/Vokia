import { actionButton, group, row, section } from './catalogItems'
import { SECTION_IDS } from './settingsCatalogTypes'

const GENERAL = 'settings.sections.general'
const ACTION_BAR = 'settings.sections.actionBar'
const UPDATES = 'settings.sections.updates'
const PRIVACY = 'settings.sections.privacy'
const COMMAND_KEY = /mac/i.test(navigator.platform) ? '⌘' : 'Ctrl+'
const SEARCH_KEY = `${COMMAND_KEY}K`
const QUICK_RUN_KEY = `${COMMAND_KEY}Shift+K`
const MENTION_KEY = '@'

export const GENERAL_SECTION = section(SECTION_IDS.general, `${GENERAL}.description`, [
  row(`${GENERAL}.language`, { kind: 'app-language' }, `${GENERAL}.languageHint`),
  row(`${GENERAL}.theme`, { kind: 'theme' }),
  row(`${GENERAL}.prototypeAssemble`, { kind: 'prototype-assemble' }, `${GENERAL}.prototypeAssembleHint`),
  row(`${GENERAL}.terminalHibernation`, { kind: 'terminal-hibernation' }, `${GENERAL}.terminalHibernationHint`),
  row(`${GENERAL}.shortcuts`, { kind: 'keys', keys: [SEARCH_KEY, QUICK_RUN_KEY, MENTION_KEY] }, `${GENERAL}.shortcutsHint`),
  row(`${GENERAL}.tour`, actionButton(`${GENERAL}.reviewOnboarding`, 'rever-onboarding'), `${GENERAL}.tourHint`),
])

export const ACTION_BAR_SECTION = section(SECTION_IDS.actionBar, `${ACTION_BAR}.description`, [
  row(`${ACTION_BAR}.nativeNotifications`, { kind: 'notifications-enabled' }, `${ACTION_BAR}.nativeNotificationsHint`),
  row(`${ACTION_BAR}.barMode`, { kind: 'actionbar-mode' }, `${ACTION_BAR}.barModeHint`),
  row(`${ACTION_BAR}.showFlame`, { kind: 'actionbar-show-flame' }, `${ACTION_BAR}.showFlameHint`),
  row(`${ACTION_BAR}.showStepFlows`, { kind: 'actionbar-show-steps' }, `${ACTION_BAR}.showStepFlowsHint`),
  group(`${ACTION_BAR}.momentsGroup`),
  { kind: 'moments' },
  row(`${ACTION_BAR}.balloonDuration`, { kind: 'balloon-duration' }, `${ACTION_BAR}.balloonDurationHint`),
])

export const PRIVACY_SECTION = section(SECTION_IDS.privacy, `${PRIVACY}.description`, [
  group(`${UPDATES}.group`),
  row(`${UPDATES}.installedVersion`, { kind: 'app-version' }, `${UPDATES}.installedVersionHint`),
  row(`${UPDATES}.providerAutoUpdate`, { kind: 'provider-auto-update' }, `${UPDATES}.providerAutoUpdateHint`),
  row('updater.toast.checkIntervalLabel', { kind: 'update-check-interval' }, 'updater.toast.checkIntervalHint'),
  row(`${UPDATES}.checkUpdate`, actionButton(`${UPDATES}.checkNow`, 'verificar-atualizacoes'), `${UPDATES}.checkUpdateHint`),
  group(`${PRIVACY}.group`),
  row(`${PRIVACY}.appData`, { kind: 'app-data-folder' }, `${PRIVACY}.appDataHint`),
  row(`${PRIVACY}.eraseData`, { kind: 'erase-data' }, `${PRIVACY}.eraseDataHint`),
])
