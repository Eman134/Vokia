import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjects } from '../../projects/useProjects'
import { useProviders } from '../../providers/useProviders'
import { useRoster } from '../../team/useRoster'
import { useUsageAnalytics, type PeriodPreset } from '../useUsageAnalytics'

export const ALL_VALUE = '__all__'

interface FilterOption {
  label: string
  value: string
}

function withAll(allLabel: string, entries: Map<string, string>): FilterOption[] {
  return [{ label: allLabel, value: ALL_VALUE }, ...[...entries].map(([value, label]) => ({ label, value }))]
}

// Filtros da página de estatísticas: o valor "todos" vira null no store de analytics.
export function useAnalyticsFilters() {
  const { t } = useI18n()
  const analytics = useUsageAnalytics()
  const projects = useProjects()
  const roster = useRoster()
  const providers = useProviders()
  const draftFrom = ref(analytics.customFrom)
  const draftTo = ref(analytics.customTo)

  const period = computed<PeriodPreset>({
    get: () => analytics.period,
    set: (value) => {
      if (value === 'custom') {
        draftFrom.value = analytics.customFrom
        draftTo.value = analytics.customTo
      }
      void analytics.setPeriod(value)
    },
  })

  const projectOptions = computed(() =>
    withAll(t('usage.analytics.allProjects'), new Map(projects.projects.map((p) => [String(p.id), p.name]))),
  )
  const project = computed<string>({
    get: () => (analytics.projectId === null ? ALL_VALUE : String(analytics.projectId)),
    set: (value) => void analytics.setProjectFilter(value === ALL_VALUE ? null : Number(value)),
  })

  // Agentes e provedores que só aparecem nos dados (removidos depois) continuam filtráveis.
  const agentOptions = computed(() => {
    const seen = new Map(roster.agents.map((agent) => [agent.id, agent.name]))
    for (const row of analytics.data?.byAgent ?? []) if (!seen.has(row.agentId)) seen.set(row.agentId, roster.nameOf(row.agentId))
    return withAll(t('usage.analytics.allAgents'), seen)
  })
  const agent = computed<string>({
    get: () => analytics.agentId ?? ALL_VALUE,
    set: (value) => void analytics.setAgentFilter(value === ALL_VALUE ? null : value),
  })

  const providerOptions = computed(() => {
    const seen = new Map(providers.providers.map((provider) => [provider.id, provider.label]))
    for (const row of analytics.data?.byProvider ?? []) if (!seen.has(row.providerId)) seen.set(row.providerId, row.providerId)
    return withAll(t('usage.analytics.allProviders'), seen)
  })
  const provider = computed<string>({
    get: () => analytics.providerId ?? ALL_VALUE,
    set: (value) => void analytics.setProviderFilter(value === ALL_VALUE ? null : value),
  })

  function applyCustomRange(): void {
    void analytics.applyCustomRange(draftFrom.value, draftTo.value)
  }

  return { period, draftFrom, draftTo, projectOptions, project, agentOptions, agent, providerOptions, provider, applyCustomRange }
}
