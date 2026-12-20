import { i18n } from '../../../i18n'
import { actionButton, group, row, section } from './catalogItems'
import { SECTION_IDS } from './settingsCatalogTypes'

const GENERAL = 'settings.sections.general'
const ACTION_BAR = 'settings.sections.actionBar'
const UPDATES = 'settings.sections.updates'
const PRIVACY = 'settings.sections.privacy'
const COMMAND_PALETTE_KEY = '⌘K'
const MENTION_KEY = '@'
const APP_DATA_FOLDER = '~/.vokia'

export const GENERAL_SECTION = section(SECTION_IDS.general, `${GENERAL}.description`, [
  row(`${GENERAL}.theme`, { kind: 'theme' }),
  row(`${GENERAL}.railMode`, { kind: 'rail-mode' }, `${GENERAL}.railModeHint`),
  row(`${GENERAL}.language`, { kind: 'app-language' }),
  row(`${GENERAL}.prototypeAssemble`, { kind: 'prototype-assemble' }, `${GENERAL}.prototypeAssembleHint`),
  row(
    `${GENERAL}.shortcuts`,
    {
      kind: 'keys',
      get keys() {
        return [COMMAND_PALETTE_KEY, MENTION_KEY, i18n.global.t(`${GENERAL}.spaceKey`)]
      },
    },
    `${GENERAL}.shortcutsHint`,
  ),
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

export const UPDATES_SECTION = section(SECTION_IDS.updates, `${UPDATES}.description`, [
  row(`${UPDATES}.installedVersion`, { kind: 'app-version' }, `${UPDATES}.installedVersionHint`),
  row(`${UPDATES}.providerAutoUpdate`, { kind: 'provider-auto-update' }, `${UPDATES}.providerAutoUpdateHint`),
  row('updater.toast.checkIntervalLabel', { kind: 'update-check-interval' }, 'updater.toast.checkIntervalHint'),
  row(`${UPDATES}.checkUpdate`, actionButton(`${UPDATES}.checkNow`, 'verificar-atualizacoes'), `${UPDATES}.checkUpdateHint`),
])

export const PRIVACY_SECTION = section(SECTION_IDS.privacy, `${PRIVACY}.description`, [
  row(`${PRIVACY}.appData`, { kind: 'code', values: [APP_DATA_FOLDER] }, `${PRIVACY}.appDataHint`),
  row(`${PRIVACY}.eraseData`, { kind: 'erase-data' }, `${PRIVACY}.eraseDataHint`),
])
