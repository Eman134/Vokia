import { useI18n } from 'vue-i18n'
import { agentName } from '../agents'
import type { VokiaTaskResult } from '../events'
import { timeFormatterFor } from './useMessageMeta'

export function useTaskResultDetail() {
  const { t, locale } = useI18n()
  return (entry: VokiaTaskResult): string => {
    const turns = t('team.message.turnsCount', { count: entry.turns })
    const agents = entry.agents.map(agentName).join(', ')
    return [turns, agents, timeFormatterFor(locale.value).format(entry.time)].filter(Boolean).join(' · ')
  }
}
