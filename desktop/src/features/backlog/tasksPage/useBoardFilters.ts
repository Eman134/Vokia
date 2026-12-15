import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoster } from '../../team/useRoster'
import {
  DEFAULT_INTERACTION_FILTER,
  DEFAULT_TIME_FILTER,
  matchesInteractionFilter,
  matchesSprintFilter,
  matchesTimeFilter,
  SPRINT_ALL_FILTER,
  type InteractionFilter,
  type TimeFilter,
} from '../backlogFilters'
import { isUnassigned, type BacklogItem } from '../backlogTypes'
import { ALL_FEATURES_VALUE } from '../tasksPageCopy'
import { useBacklog } from '../useBacklog'

export const ALL_FILTER_VALUE = '__all__'
export const UNASSIGNED_FILTER_VALUE = '__unassigned__'

// Filtros do quadro: cada um começa em "todos" e conta como ativo quando sai desse valor.
export function useBoardFilters() {
  const { t, locale } = useI18n()
  const backlog = useBacklog()
  const roster = useRoster()

  const searchQuery = ref('')
  const feature = ref<string>(ALL_FEATURES_VALUE)
  const owner = ref<string>(ALL_FILTER_VALUE)
  const tag = ref<string>(ALL_FILTER_VALUE)
  const type = ref<string>(ALL_FILTER_VALUE)
  const sprint = ref<string>(SPRINT_ALL_FILTER)
  const time = ref<TimeFilter>(DEFAULT_TIME_FILTER)
  const interaction = ref<InteractionFilter>(DEFAULT_INTERACTION_FILTER)

  const activeChecks = [
    () => feature.value !== ALL_FEATURES_VALUE,
    () => owner.value !== ALL_FILTER_VALUE,
    () => tag.value !== ALL_FILTER_VALUE,
    () => type.value !== ALL_FILTER_VALUE,
    () => sprint.value !== SPRINT_ALL_FILTER,
    () => time.value !== DEFAULT_TIME_FILTER,
    () => interaction.value !== DEFAULT_INTERACTION_FILTER,
  ]
  const activeCount = computed(() => activeChecks.filter((isActive) => isActive()).length)
  const hasActive = computed(() => searchQuery.value.trim() !== '' || activeCount.value > 0)

  function clear(): void {
    searchQuery.value = ''
    feature.value = ALL_FEATURES_VALUE
    owner.value = ALL_FILTER_VALUE
    tag.value = ALL_FILTER_VALUE
    type.value = ALL_FILTER_VALUE
    sprint.value = SPRINT_ALL_FILTER
    time.value = DEFAULT_TIME_FILTER
    interaction.value = DEFAULT_INTERACTION_FILTER
  }

  const topLevelItems = computed(() => backlog.items.filter((item) => !item.parent))
  const byLocale = (a: string, b: string) => a.localeCompare(b, locale.value)

  const featureOptions = computed(() => [
    { label: t('backlog.allFeatures'), value: ALL_FEATURES_VALUE },
    ...[...new Set(backlog.items.map((item) => item.feature).filter((name): name is string => Boolean(name)))]
      .sort(byLocale)
      .map((name) => ({ label: name, value: name })),
  ])
  const ownerName = (item: BacklogItem) => roster.profileOf(item.who)?.name ?? item.who
  const ownerOptions = computed(() => {
    const seen = new Map<string, string>()
    for (const item of topLevelItems.value) {
      if (!isUnassigned(item) && !seen.has(item.who)) seen.set(item.who, ownerName(item))
    }
    return [...seen].sort((a, b) => byLocale(a[1], b[1])).map(([value, label]) => ({ value, label }))
  })
  const tagOptions = computed(() => [...new Set(topLevelItems.value.flatMap((item) => item.tags))].sort(byLocale))

  // Um filtro de feature que deixou de existir (card apagado ou renomeado) volta a "todas".
  watch(featureOptions, (options) => {
    if (!options.some((option) => option.value === feature.value)) feature.value = ALL_FEATURES_VALUE
  })

  function matchesOwner(item: BacklogItem): boolean {
    if (owner.value === ALL_FILTER_VALUE) return true
    if (owner.value === UNASSIGNED_FILTER_VALUE) return isUnassigned(item)
    return item.who === owner.value
  }

  function matchesQuery(item: BacklogItem, query: string): boolean {
    if (!query) return true
    const haystack = [item.id, item.publicId, item.title, item.feature, isUnassigned(item) ? '' : ownerName(item), ...item.tags]
    return haystack.some((text) => text?.toLowerCase().includes(query) ?? false)
  }

  const visibleItems = computed(() => {
    const query = searchQuery.value.trim().toLowerCase()
    return topLevelItems.value.filter(
      (item) =>
        (feature.value === ALL_FEATURES_VALUE || item.feature === feature.value) &&
        matchesOwner(item) &&
        (tag.value === ALL_FILTER_VALUE || item.tags.includes(tag.value)) &&
        (type.value === ALL_FILTER_VALUE || item.type === type.value) &&
        matchesSprintFilter(item, sprint.value) &&
        matchesTimeFilter(item, time.value, backlog.activeSprint) &&
        matchesInteractionFilter(item, interaction.value) &&
        matchesQuery(item, query),
    )
  })

  return {
    searchQuery,
    feature,
    owner,
    tag,
    type,
    sprint,
    time,
    interaction,
    activeCount,
    hasActive,
    clear,
    topLevelItems,
    featureOptions,
    ownerOptions,
    tagOptions,
    visibleItems,
  }
}

export type BoardFilters = ReturnType<typeof useBoardFilters>
