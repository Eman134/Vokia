import { computed, nextTick, ref, watch, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useDismiss } from '../../../ui/useDismiss'
import { EFFORT_LABELS } from '../../providers/providerModelCatalog'
import type { ReasoningEffort } from '../../team/teamApi'
import type { EphemeralMember } from './ephemeralApi'
import {
  loadRecentTargets,
  saveRecentTargets,
  updateRecentModelEffort,
  upsertRecentTarget,
  type RecentTargetEntry,
} from './recentTargets'
import {
  MAX_DEFAULT_MODELS,
  buildModelEffortsMap,
  effortTargetKey,
  filterAgentsByQuery,
  filterProviderGroups,
  filterTeamsByQuery,
  membersMatchTeam,
  recentEffortKey,
  resolveEffectiveEffort,
} from './threadTargetFilter'
import {
  useThreadTargetCatalog,
  type ThreadAgentOption,
  type ThreadModelSelection,
  type ThreadTeamOption,
} from './useThreadTargetCatalog'

export { effortTargetKey, recentEffortKey }

interface PendingEffortFocus {
  key: string
  providerId: string
  model: string
  nonce: number
}

export interface ThreadTargetPickerProps {
  projectId?: number | null
  providerId?: string | null
  model?: string | null
  effort?: string | null
  members: EphemeralMember[]
}

export function useThreadTargetPicker(
  props: ThreadTargetPickerProps,
  refs: {
    rootEl: Ref<HTMLElement | undefined>
    triggerEl: Ref<HTMLElement | null>
    labelEl: Ref<HTMLElement | undefined>
    popoverEl: Ref<HTMLElement | null>
    searchEl: Ref<HTMLInputElement | undefined>
  },
  onSelect: (payload: ThreadModelSelection) => void,
) {
  const { t } = useI18n()
  const catalog = useThreadTargetCatalog(() => props.projectId)

  const open = ref(false)
  const compact = ref(false)
  const activeRail = ref<string>('all')
  const query = ref('')
  const showAllModels = ref(false)
  const selectedEffort = ref<ReasoningEffort>((props.effort as ReasoningEffort | null) ?? 'medium')
  const recentTargets = ref<RecentTargetEntry[]>(loadRecentTargets())
  const highlightedEffortKey = ref<string | null>(null)
  const pendingEffortFocus = ref<PendingEffortFocus | null>(null)
  let effortFocusNonce = 0

  watch(
    () => props.effort,
    (next) => {
      if (next) selectedEffort.value = next as ReasoningEffort
    },
  )

  function clearEffortFocus(): void {
    pendingEffortFocus.value = null
    highlightedEffortKey.value = null
  }

  function scheduleEffortFocus(
    source: 'recent' | 'provider',
    providerId: string,
    modelId: string,
    levels: readonly ReasoningEffort[],
  ): void {
    if (levels.length === 0) {
      clearEffortFocus()
      return
    }
    const key = effortTargetKey(source, providerId, modelId)
    effortFocusNonce += 1
    pendingEffortFocus.value = { key, providerId, model: modelId, nonce: effortFocusNonce }
  }

  function recordRecent(entry: RecentTargetEntry): void {
    const next = upsertRecentTarget(recentTargets.value, entry)
    recentTargets.value = next
    saveRecentTargets(next)
  }

  const providerGroups = computed(() =>
    catalog.buildProviderGroups(props.providerId ?? null, props.model ?? null),
  )
  const modelEffortsMap = computed(() => buildModelEffortsMap(providerGroups.value))

  function effortsForModel(providerId: string | null, modelId: string | null): readonly ReasoningEffort[] {
    if (!providerId || !modelId) return []
    return modelEffortsMap.value.get(`${providerId}:${modelId}`) ?? []
  }

  function levelsForRecent(entry: RecentTargetEntry): readonly ReasoningEffort[] {
    return entry.kind === 'model' ? effortsForModel(entry.providerId, entry.model) : []
  }

  function effectiveEffortFor(levels: readonly ReasoningEffort[], preferred?: ReasoningEffort | null): ReasoningEffort {
    return resolveEffectiveEffort(levels, selectedEffort.value, preferred)
  }

  const normalizedQuery = computed(() => query.value.trim().toLowerCase())
  const filteredTeams = computed(() => filterTeamsByQuery(catalog.teams.value, normalizedQuery.value))
  const filteredAgents = computed(() => filterAgentsByQuery(catalog.agents.value, normalizedQuery.value))
  const visibleProviderGroups = computed(() =>
    filterProviderGroups(providerGroups.value, activeRail.value, normalizedQuery.value),
  )

  const activeProviderModels = computed(() => {
    const group = visibleProviderGroups.value[0]
    if (!group) return []
    return showAllModels.value || normalizedQuery.value
      ? group.models
      : group.models.slice(0, MAX_DEFAULT_MODELS)
  })

  const hasMoreModels = computed(() => {
    const group = visibleProviderGroups.value[0]
    return Boolean(group && !showAllModels.value && !normalizedQuery.value && group.models.length > MAX_DEFAULT_MODELS)
  })

  const currentProviderLabel = computed(() => {
    const found = providerGroups.value.find((g) => g.id === (props.providerId ?? 'claude'))
    return found?.label ?? (props.providerId ?? 'Claude')
  })

  const agentCountLabel = (count: number): string => t('workHub.target.agentCount', { count })

  const triggerLabel = computed(() => {
    if (props.members.length > 1) return agentCountLabel(props.members.length)
    if (props.members.length === 1) return props.members[0].agentName ?? props.members[0].agentId
    return props.model || currentProviderLabel.value
  })

  const activeModelEfforts = computed(() =>
    props.members.length === 0 && props.model ? effortsForModel(props.providerId ?? 'claude', props.model) : [],
  )
  const showsEffort = computed(() => activeModelEfforts.value.length > 0)
  const activeEffortLabel = computed(() => EFFORT_LABELS[effectiveEffortFor(activeModelEfforts.value)])
  const triggerTitle = computed(() =>
    showsEffort.value ? `${triggerLabel.value} ${activeEffortLabel.value}` : triggerLabel.value,
  )

  const isTeamActive = (team: ThreadTeamOption): boolean => membersMatchTeam(props.members, team.members)

  function isAgentActive(item: ThreadAgentOption): boolean {
    return (
      props.members.length === 1 &&
      props.members[0].agentId === item.agent.id &&
      (props.members[0].projectId ?? null) === item.projectId
    )
  }

  function isModelActive(providerId: string, modelId: string): boolean {
    return props.members.length === 0 && (props.providerId ?? 'claude') === providerId && props.model === modelId
  }

  function isRecentActive(entry: RecentTargetEntry): boolean {
    if (entry.kind === 'model') {
      return entry.providerId !== null && entry.model !== null && isModelActive(entry.providerId, entry.model)
    }
    if (entry.kind === 'team') return membersMatchTeam(props.members, entry.members)
    const member = entry.members[0]
    return (
      props.members.length === 1 &&
      Boolean(member) &&
      props.members[0].agentId === member.agentId &&
      (props.members[0].projectId ?? null) === (member.projectId ?? null)
    )
  }

  function toggle(): void {
    compact.value = refs.labelEl.value?.offsetParent === null
    open.value = !open.value
  }

  function close(): void {
    if (!open.value) return
    open.value = false
    clearEffortFocus()
    refs.triggerEl.value?.focus()
  }

  function pickRecent(entry: RecentTargetEntry): void {
    if (entry.kind === 'model' && entry.providerId && entry.model) {
      const levels = effortsForModel(entry.providerId, entry.model)
      const finalEffort = levels.length > 0 ? effectiveEffortFor(levels, entry.effort) : null
      if (finalEffort) selectedEffort.value = finalEffort
      recordRecent({ ...entry, effort: finalEffort })
      onSelect({ kind: 'model', providerId: entry.providerId, model: entry.model, effort: finalEffort, members: [], label: entry.label })
      scheduleEffortFocus('recent', entry.providerId, entry.model, levels)
      return
    }
    clearEffortFocus()
    onSelect({ kind: entry.kind, providerId: entry.providerId, model: entry.model, effort: entry.effort, members: entry.members, label: entry.label })
    recordRecent(entry)
    close()
  }

  function pickTeam(team: ThreadTeamOption): void {
    clearEffortFocus()
    recordRecent({
      key: `team:${team.key}`,
      kind: 'team',
      label: team.name,
      subtitle: `${team.projectName} · ${agentCountLabel(team.agentCount)}`,
      providerId: null,
      model: null,
      effort: null,
      members: team.members,
    })
    onSelect({ kind: 'team', providerId: null, model: null, effort: null, members: team.members, label: team.name })
    close()
  }

  function pickAgent(item: ThreadAgentOption): void {
    clearEffortFocus()
    recordRecent({
      key: `agent:${item.key}`,
      kind: 'agent',
      label: item.agent.name,
      subtitle: item.agent.role || item.projectName,
      providerId: null,
      model: null,
      effort: null,
      members: [item.member],
    })
    onSelect({ kind: 'agent', providerId: null, model: null, effort: null, members: [item.member], label: item.agent.name })
    close()
  }

  function pickModel(providerId: string, modelId: string, displayName: string, effort: ReasoningEffort | null): void {
    const levels = effortsForModel(providerId, modelId)
    const finalEffort = levels.length > 0 ? effectiveEffortFor(levels, effort) : null
    if (finalEffort) selectedEffort.value = finalEffort
    recordRecent({
      key: `model:${providerId}:${modelId}`,
      kind: 'model',
      label: displayName,
      subtitle: providerId,
      providerId,
      model: modelId,
      effort: finalEffort,
      members: [],
    })
    onSelect({ kind: 'model', providerId, model: modelId, effort: finalEffort, members: [], label: displayName })
    scheduleEffortFocus('provider', providerId, modelId, levels)
  }

  function pickEffort(providerId: string, modelId: string, displayName: string, effort: ReasoningEffort): void {
    selectedEffort.value = effort
    const nextRecents = updateRecentModelEffort(recentTargets.value, providerId, modelId, effort)
    recentTargets.value = nextRecents
    saveRecentTargets(nextRecents)
    onSelect({ kind: 'model', providerId, model: modelId, effort, members: [], label: displayName })
  }

  function pickRecentEffort(entry: RecentTargetEntry, effort: ReasoningEffort): void {
    if (!entry.providerId || !entry.model) return
    pickEffort(entry.providerId, entry.model, entry.label, effort)
  }

  function switchRail(id: string): void {
    activeRail.value = id
    showAllModels.value = false
    clearEffortFocus()
    void nextTick(() => refs.searchEl.value?.focus())
  }

  useDismiss({
    active: () => open.value,
    roots: () => [refs.rootEl.value, refs.popoverEl.value],
    onOutside: () => {
      open.value = false
      clearEffortFocus()
    },
    onEscape: close,
  })

  watch(
    [open, () => props.providerId, () => props.model, () => props.members.length, pendingEffortFocus],
    async () => {
      const target = pendingEffortFocus.value
      if (!open.value || !target || !isModelActive(target.providerId, target.model)) return
      await nextTick()
      if (pendingEffortFocus.value?.nonce !== target.nonce) return
      const container = refs.popoverEl.value
      if (!container) return
      const effortRoot = Array.from(container.querySelectorAll<HTMLElement>('[data-effort-target]')).find(
        (el) => el.dataset.effortTarget === target.key,
      )
      if (!effortRoot) return
      highlightedEffortKey.value = target.key
      pendingEffortFocus.value = null
      effortRoot.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' })
      effortRoot.querySelector<HTMLElement>('[role="slider"]')?.focus({ preventScroll: true })
    },
    { flush: 'post' },
  )

  watch(query, clearEffortFocus)

  watch(open, async (isOpen) => {
    if (!isOpen) return
    query.value = ''
    showAllModels.value = false
    clearEffortFocus()
    await catalog.ensureLoaded(true)
    await nextTick()
    refs.searchEl.value?.focus()
  })

  return {
    open,
    compact,
    activeRail,
    query,
    showAllModels,
    recentTargets,
    highlightedEffortKey,
    providerGroups,
    normalizedQuery,
    filteredTeams,
    filteredAgents,
    visibleProviderGroups,
    activeProviderModels,
    hasMoreModels,
    triggerLabel,
    showsEffort,
    activeEffortLabel,
    triggerTitle,
    agentCountLabel,
    levelsForRecent,
    effectiveEffortFor,
    isTeamActive,
    isAgentActive,
    isModelActive,
    isRecentActive,
    toggle,
    close,
    pickRecent,
    pickTeam,
    pickAgent,
    pickModel,
    pickEffort,
    pickRecentEffort,
    switchRail,
  }
}
