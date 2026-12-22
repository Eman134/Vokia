import { t } from '../../../i18n'

const MINUTE_MS = 60_000
const HOUR_MINUTES = 60
const DAY_MINUTES = 24 * HOUR_MINUTES

export function relativeTime(at: number, now: number): string {
  const minutes = Math.max(0, Math.floor((now - at) / MINUTE_MS))
  if (minutes < 1) return t('sidebar.ago.now')
  if (minutes < HOUR_MINUTES) return t('sidebar.ago.minutes', { count: minutes })
  if (minutes < DAY_MINUTES) return t('sidebar.ago.hours', { count: Math.floor(minutes / HOUR_MINUTES) })
  return t('sidebar.ago.days', { count: Math.floor(minutes / DAY_MINUTES) })
}
