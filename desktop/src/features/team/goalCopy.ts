import { t } from '../../i18n'
import type { VokiaGoalState } from './events'

export function goalNotice(event: VokiaGoalState): string | null {
  if (event.state === null) {
    return event.reason === '' ? null : event.reason
  }
  const label = t(`team.goal.states.${event.state}`)
  const verdict = t('team.goal.verdict', { label })
  return event.reason === '' ? verdict : `${verdict} ${event.reason}`
}
