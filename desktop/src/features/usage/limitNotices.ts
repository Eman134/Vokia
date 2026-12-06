import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import type { BalloonItem } from '../balloon/balloonTypes'
import type { MascotLook } from '../brand/mascotArt'
import { PROVIDERS_SECTION_TITLE } from '../settings/configuracoesSample'
import { useEconomy } from './useEconomy'
import { PAUSE_THRESHOLD, WARN_THRESHOLD, renewsLabel } from './usagePlans'

export type LimitLevel = 'none' | 'warn75' | 'pause90'
export type LimitNoticeKind = Exclude<LimitLevel, 'none'> | 'renewed'

export const LIMIT_LEVELS: readonly LimitLevel[] = ['none', 'warn75', 'pause90']

export const LIMIT_MASCOT: Record<LimitNoticeKind, MascotLook> = {
  warn75: 'precisa-de-voce',
  pause90: 'pausado',
  renewed: 'atualizacao-pronta',
}

export interface LimitContext {
  fiveHourPercent: number
  sevenDayPercent: number
  resetsAt: number
  nowMs: number
}

export function levelOf(percent: number | null): LimitLevel {
  if (percent === null) return 'none'
  if (percent >= PAUSE_THRESHOLD) return 'pause90'
  if (percent >= WARN_THRESHOLD) return 'warn75'
  return 'none'
}

export function buildLimitBalloon(kind: LimitNoticeKind, context: LimitContext): BalloonItem {
  const { fiveHourPercent, sevenDayPercent, resetsAt, nowMs } = context
  const id = `limit:${kind}:${resetsAt}`
  const mascot = LIMIT_MASCOT[kind]
  const source = 'uso do plano' as const

  if (kind === 'warn75') {
    return {
      id,
      kind: 'limit',
      source,
      title: '75%',
      text: t('usage.notice.warn75Text', {
        percent: fiveHourPercent,
        renews: renewsLabel(resetsAt, nowMs),
      }),
      mascot,
      actions: [
        {
          id: 'economy',
          label: t('usage.notice.economyMode'),
          primary: true,
          run: async () => {
            await useEconomy().setLevel('economic')
            return t('economy.enabledConfirm')
          },
        },
        { id: 'later', label: t('usage.notice.notNow') },
      ],
    }
  }

  if (kind === 'pause90') {
    return {
      id,
      kind: 'limit',
      source,
      title: t('usage.notice.pause90Title'),
      text: t('usage.notice.pause90Text', {
        percent: fiveHourPercent,
        renews: renewsLabel(resetsAt, nowMs),
      }),
      mascot,
      actions: [
        {
          id: 'fallback',
          label: t('usage.notice.configureFallback'),
          primary: true,
          run: () => {
            useNavigation().openSettingsSection(PROVIDERS_SECTION_TITLE)
          },
        },
        { id: 'wait', label: t('usage.notice.wait') },
      ],
    }
  }

  return {
    id,
    kind: 'limit',
    source,
    title: t('usage.notice.renewedTitle'),
    text: t('usage.notice.renewedText', {
      fiveHour: fiveHourPercent,
      sevenDay: sevenDayPercent,
    }),
    mascot,
    actions: [{ id: 'ok', label: 'Ok' }],
  }
}
