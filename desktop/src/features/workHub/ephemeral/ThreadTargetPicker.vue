<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { useAnchoredPopover } from '../../../ui/useAnchoredPopover'
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search } from 'lucide-vue-next'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import { EFFORT_LABELS } from '../../providers/providerModelCatalog'
import { useProviders } from '../../providers/useProviders'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import type { ReasoningEffort } from '../../team/teamApi'
import type { EphemeralMember } from './ephemeralApi'
import {
  loadRecentTargets,
  saveRecentTargets,
  updateRecentModelEffort,
  upsertRecentTarget,
  type RecentTargetEntry,
} from './recentTargets'
import ThreadModelRow from './ThreadModelRow.vue'
import ThreadRecentSection from './ThreadRecentSection.vue'
import ThreadTargetRail from './ThreadTargetRail.vue'
import {
  useThreadTargetCatalog,
  type ThreadAgentOption,
  type ThreadModelSelection,
  type ThreadTeamOption,
} from './useThreadTargetCatalog'
import { useDismiss } from '../../../ui/useDismiss'

const MAX_DEFAULT_MODELS = 6
const POPOVER_WIDE_CLASSES = 'h-[380px] w-[460px]'
const POPOVER_COMPACT_CLASSES = 'h-[340px] w-72'

interface PendingEffortFocus {
  key: string
  providerId: string
  model: string
  nonce: number
}

const { t } = useI18n()
const props = withDefaults(
  defineProps<{
    projectId?: number | null
    providerId?: string | null
    model?: string | null
    effort?: string | null
    members?: EphemeralMember[]
  }>(),
  {
    projectId: undefined,
    providerId: 'claude',
    model: null,
    effort: null,
    members: () => [],
  },
)

const emit = defineEmits<{
  select: [payload: ThreadModelSelection]
}>()

const providersStore = useProviders()
const catalog = useThreadTargetCatalog(() => props.projectId)

const open = ref(false)
const activeRail = ref<string>('all')
const query = ref('')
const showAllModels = ref(false)
const selectedEffort = ref<ReasoningEffort>((props.effort as ReasoningEffort | null) ?? 'medium')
watch(
  () => props.effort,
  (next) => {
    if (next) selectedEffort.value = next as ReasoningEffort
  },
)
const recentTargets = ref<RecentTargetEntry[]>(loadRecentTargets())
const highlightedEffortKey = ref<string | null>(null)
const pendingEffortFocus = ref<PendingEffortFocus | null>(null)
let effortFocusNonce = 0

function effortTargetKey(source: 'recent' | 'provider', providerId: string, modelId: string): string {
  return `${source}:${providerId}:${modelId}`
}

function recentEffortKey(entry: RecentTargetEntry): string {
  return effortTargetKey('recent', entry.providerId ?? '', entry.model ?? '')
}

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

const rootEl = ref<HTMLElement>()
const triggerEl = ref<HTMLElement | null>(null)
const labelEl = ref<HTMLElement>()
const popoverEl = ref<HTMLElement | null>(null)
const compact = ref(false)
const { style: popoverStyle } = useAnchoredPopover(triggerEl, popoverEl, () => 'right')
const searchEl = ref<HTMLInputElement>()

const providerGroups = computed(() =>
  catalog.buildProviderGroups(props.providerId ?? null, props.model ?? null),
)

const modelEffortsMap = computed(() => {
  const map = new Map<string, readonly ReasoningEffort[]>()
  for (const group of providerGroups.value) {
    for (const model of group.models) {
      map.set(`${group.id}:${model.baseModelId}`, model.supportedEfforts)
    }
  }
  return map
})

function effortsForModel(providerId: string | null, modelId: string | null): readonly ReasoningEffort[] {
  if (!providerId || !modelId) return []
  return modelEffortsMap.value.get(`${providerId}:${modelId}`) ?? []
}

function levelsForRecent(entry: RecentTargetEntry): readonly ReasoningEffort[] {
  if (entry.kind !== 'model') return []
  return effortsForModel(entry.providerId, entry.model)
}

function effectiveEffortFor(levels: readonly ReasoningEffort[], preferred?: ReasoningEffort | null): ReasoningEffort {
  if (preferred && levels.includes(preferred)) return preferred
  if (levels.includes(selectedEffort.value)) return selectedEffort.value
  if (levels.includes('medium')) return 'medium'
  return levels[0] ?? selectedEffort.value
}

const normalizedQuery = computed(() => query.value.trim().toLowerCase())

const filteredTeams = computed(() => {
  if (!normalizedQuery.value) return catalog.teams.value
  return catalog.teams.value.filter(
    (t) =>
      t.name.toLowerCase().includes(normalizedQuery.value) ||
      t.projectName.toLowerCase().includes(normalizedQuery.value) ||
      t.members.some((m) => (m.agentName ?? m.agentId).toLowerCase().includes(normalizedQuery.value)),
  )
})

const filteredAgents = computed(() => {
  if (!normalizedQuery.value) return catalog.agents.value
  return catalog.agents.value.filter(
    (a) =>
      a.agent.name.toLowerCase().includes(normalizedQuery.value) ||
      a.agent.role.toLowerCase().includes(normalizedQuery.value) ||
      a.projectName.toLowerCase().includes(normalizedQuery.value),
  )
})

const visibleProviderGroups = computed(() => {
  const source =
    activeRail.value === 'all'
      ? providerGroups.value
      : providerGroups.value.filter((g) => g.id === activeRail.value)
  return source
    .map((group) => {
      const models = normalizedQuery.value
        ? group.models.filter(
            (m) =>
              m.baseModelId.toLowerCase().includes(normalizedQuery.value) ||
              m.displayName.toLowerCase().includes(normalizedQuery.value) ||
              group.label.toLowerCase().includes(normalizedQuery.value),
          )
        : group.models
      return { ...group, models }
    })
    .filter((group) => group.models.length > 0 || activeRail.value === group.id)
})

const activeProviderModels = computed(() => {
  const group = visibleProviderGroups.value[0]
  if (!group) return []
  return showAllModels.value || normalizedQuery.value
    ? group.models
    : group.models.slice(0, MAX_DEFAULT_MODELS)
})

const hasMoreModels = computed(() => {
  const group = visibleProviderGroups.value[0]
  if (!group || showAllModels.value || normalizedQuery.value) return false
  return group.models.length > MAX_DEFAULT_MODELS
})

const currentProviderLabel = computed(() => {
  const found = providerGroups.value.find((g) => g.id === (props.providerId ?? 'claude'))
  return found?.label ?? (props.providerId ?? 'Claude')
})

function agentCountLabel(count: number): string {
  return t('workHub.target.agentCount', { count })
}

const triggerLabel = computed(() => {
  if (props.members.length > 1) return agentCountLabel(props.members.length)
  if (props.members.length === 1) return props.members[0].agentName ?? props.members[0].agentId
  if (props.model) return props.model
  return currentProviderLabel.value
})

const activeModelEfforts = computed(() =>
  props.members.length === 0 && props.model ? effortsForModel(props.providerId ?? 'claude', props.model) : [],
)
const showsEffort = computed(() => activeModelEfforts.value.length > 0)
const activeEffortLabel = computed(() => EFFORT_LABELS[effectiveEffortFor(activeModelEfforts.value)])
const triggerTitle = computed(() =>
  showsEffort.value ? `${triggerLabel.value} ${activeEffortLabel.value}` : triggerLabel.value,
)

function membersMatchTeam(members: readonly EphemeralMember[]): boolean {
  if (props.members.length < 2 || props.members.length !== members.length) return false
  const currentIds = new Set(props.members.map((m) => `${m.projectId}:${m.agentId}`))
  return members.every((m) => currentIds.has(`${m.projectId}:${m.agentId}`))
}

function isTeamActive(team: ThreadTeamOption): boolean {
  return membersMatchTeam(team.members)
}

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
  if (entry.kind === 'team') return membersMatchTeam(entry.members)
  const member = entry.members[0]
  return (
    props.members.length === 1 &&
    Boolean(member) &&
    props.members[0].agentId === member.agentId &&
    (props.members[0].projectId ?? null) === (member.projectId ?? null)
  )
}

function toggle(): void {
  // O rótulo some quando o compositor está estreito (container query): o mesmo sinal decide o modo da janela.
  compact.value = labelEl.value?.offsetParent === null
  open.value = !open.value
}

function close(): void {
  if (!open.value) return
  open.value = false
  clearEffortFocus()
  triggerEl.value?.focus()
}

function pickRecent(entry: RecentTargetEntry): void {
  if (entry.kind === 'model' && entry.providerId && entry.model) {
    const levels = effortsForModel(entry.providerId, entry.model)
    const finalEffort = levels.length > 0 ? effectiveEffortFor(levels, entry.effort) : null
    if (finalEffort) selectedEffort.value = finalEffort
    const updatedEntry: RecentTargetEntry = { ...entry, effort: finalEffort }
    recordRecent(updatedEntry)
    emit('select', {
      kind: 'model',
      providerId: entry.providerId,
      model: entry.model,
      effort: finalEffort,
      members: [],
      label: entry.label,
    })
    scheduleEffortFocus('recent', entry.providerId, entry.model, levels)
    return
  }

  clearEffortFocus()
  emit('select', {
    kind: entry.kind,
    providerId: entry.providerId,
    model: entry.model,
    effort: entry.effort,
    members: entry.members,
    label: entry.label,
  })
  recordRecent(entry)
  close()
}

function pickTeam(team: ThreadTeamOption): void {
  clearEffortFocus()
  const payload: ThreadModelSelection = {
    kind: 'team',
    providerId: null,
    model: null,
    effort: null,
    members: team.members,
    label: team.name,
  }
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
  emit('select', payload)
  close()
}

function pickAgent(item: ThreadAgentOption): void {
  clearEffortFocus()
  const payload: ThreadModelSelection = {
    kind: 'agent',
    providerId: null,
    model: null,
    effort: null,
    members: [item.member],
    label: item.agent.name,
  }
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
  emit('select', payload)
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
  emit('select', {
    kind: 'model',
    providerId,
    model: modelId,
    effort: finalEffort,
    members: [],
    label: displayName,
  })
  scheduleEffortFocus('provider', providerId, modelId, levels)
}

function pickEffort(providerId: string, modelId: string, displayName: string, effort: ReasoningEffort): void {
  selectedEffort.value = effort
  const nextRecents = updateRecentModelEffort(recentTargets.value, providerId, modelId, effort)
  recentTargets.value = nextRecents
  saveRecentTargets(nextRecents)
  emit('select', {
    kind: 'model',
    providerId,
    model: modelId,
    effort,
    members: [],
    label: displayName,
  })
}

function pickRecentEffort(entry: RecentTargetEntry, effort: ReasoningEffort): void {
  if (!entry.providerId || !entry.model) return
  pickEffort(entry.providerId, entry.model, entry.label, effort)
}

function switchRail(id: string): void {
  activeRail.value = id
  showAllModels.value = false
  clearEffortFocus()
  void nextTick(() => searchEl.value?.focus())
}

useDismiss({
  active: () => open.value,
  roots: () => [rootEl.value, popoverEl.value],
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
    if (!open.value || !target) return
    if (!isModelActive(target.providerId, target.model)) return

    await nextTick()
    if (pendingEffortFocus.value?.nonce !== target.nonce) return
    const container = popoverEl.value
    if (!container) return

    const effortRoot = Array.from(container.querySelectorAll<HTMLElement>('[data-effort-target]')).find(
      (el) => el.dataset.effortTarget === target.key,
    )
    if (!effortRoot) return

    highlightedEffortKey.value = target.key
    pendingEffortFocus.value = null
    effortRoot.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' })
    const slider = effortRoot.querySelector<HTMLElement>('[role="slider"]')
    slider?.focus({ preventScroll: true })
  },
  { flush: 'post' },
)

watch(query, () => {
  clearEffortFocus()
})

watch(open, async (isOpen) => {
  if (isOpen) {
    query.value = ''
    showAllModels.value = false
    clearEffortFocus()
    await catalog.ensureLoaded(true)
    await nextTick()
    searchEl.value?.focus()
  }
})
</script>

<template>
  <div ref="rootEl" class="relative inline-flex">
    <!-- Trigger button -->
    <button
      ref="triggerEl"
      type="button"
      data-testid="thread-target-trigger"
      class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-transparent px-2.5 py-1 text-tiny font-medium text-ink transition-colors hover:border-line hover:bg-hover"
      :title="triggerTitle"
      :aria-label="triggerTitle"
      :aria-expanded="open"
      @click="toggle"
    >
      <!-- Stacked team avatars -->
      <span v-if="members.length > 1" class="flex items-center -space-x-1">
        <span
          v-for="m in members.slice(0, 3)"
          :key="`${m.projectId}-${m.agentId}`"
          class="inline-flex shrink-0 overflow-hidden rounded-full border border-surface bg-surface-2"
        >
          <AgentPortrait :who="m.agentId" :size="15" />
        </span>
      </span>
      <!-- Single agent avatar -->
      <AgentPortrait
        v-else-if="members.length === 1"
        :who="members[0].agentId"
        :size="16"
        class="shrink-0"
      />
      <!-- Provider original icon -->
      <ProviderIcon v-else :provider-id="providerId ?? 'claude'" :size="14" />

      <span ref="labelEl" :class="['max-w-44 truncate', COMPOSER_LABEL_CLASSES]">{{ triggerLabel }}</span>
      <span v-if="showsEffort" :class="['text-faint', COMPOSER_LABEL_CLASSES]">{{ activeEffortLabel }}</span>
    </button>

    <Teleport to="body">
      <div
        v-if="open"
        ref="popoverEl"
        data-testid="thread-target-popover"
        role="dialog"
        :aria-label="t('workHub.target.select')"
        :style="popoverStyle"
        :class="[
          'fixed z-50 flex max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper',
          compact ? POPOVER_COMPACT_CLASSES : POPOVER_WIDE_CLASSES,
        ]"
      >
        <div :class="['flex min-h-0 flex-1 overflow-hidden', compact ? 'flex-col' : '']">
          <ThreadTargetRail
            :active="activeRail"
            :providers="providerGroups"
            :compact="compact"
            @switch="switchRail"
            @add-provider="() => { close(); providersStore.openAddProvider() }"
          />

          <!-- Middle search & list column -->
          <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
            <div class="px-3 pt-2 pb-1">
              <div class="flex items-center gap-2 border-b border-line pb-2 transition-colors focus-within:border-feature-blue">
                <Search class="size-3.5 shrink-0 text-muted" />
                <input
                  ref="searchEl"
                  v-model="query"
                  type="search"
                  :placeholder="t('workHub.target.search')"
                  class="w-full border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
                />
              </div>
            </div>

            <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-2 py-1.5">
              <!-- 0. RECENTES -->
              <ThreadRecentSection
                v-if="activeRail === 'all' && !normalizedQuery && recentTargets.length > 0"
                :items="recentTargets"
                :compact="compact"
                :highlighted-effort-key="highlightedEffortKey"
                :is-active="isRecentActive"
                :levels-for="levelsForRecent"
                :effort-for="effectiveEffortFor"
                :effort-target-key="recentEffortKey"
                @pick="pickRecent"
                @effort="pickRecentEffort"
                @confirm-effort="close"
              />

              <!-- 1. TIMES -->
              <template v-if="(activeRail === 'all' || activeRail === 'teams') && filteredTeams.length > 0">
                <p class="px-2 pt-0.5 text-micro font-semibold tracking-wider text-faint uppercase">{{ t('workHub.target.flows') }}</p>
                <button
                  v-for="team in filteredTeams"
                  :key="team.key"
                  type="button"
                  class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
                  :class="isTeamActive(team) ? SELECTED_ROW_CLASSES : 'text-ink'"
                  @click="pickTeam(team)"
                >
                  <div class="flex min-w-0 items-center gap-2.5">
                    <!-- Grouped overlapping agent icons -->
                    <span class="flex shrink-0 items-center -space-x-1.5">
                      <span
                        v-for="m in team.members.slice(0, 3)"
                        :key="`${m.projectId}-${m.agentId}`"
                        class="inline-flex shrink-0 overflow-hidden rounded-full border border-surface bg-surface-2"
                      >
                        <AgentPortrait :who="m.agentId" :size="20" />
                      </span>
                      <span
                        v-if="team.members.length > 3"
                        class="inline-flex size-5 items-center justify-center rounded-full border border-surface bg-surface-2 text-micro font-semibold text-muted"
                      >
                        +{{ team.members.length - 3 }}
                      </span>
                    </span>
                    <div class="flex min-w-0 flex-col">
                      <span class="truncate text-caption font-medium">{{ team.name }}</span>
                      <span class="truncate text-micro text-faint">{{ team.projectName }} · {{ agentCountLabel(team.agentCount) }}</span>
                    </div>
                  </div>
                  <UiSelectionMark v-if="isTeamActive(team)" />
                </button>
              </template>

              <!-- 2. AGENTES ÚNICOS -->
              <template v-if="(activeRail === 'all' || activeRail === 'agents') && filteredAgents.length > 0">
                <p class="px-2 pt-1.5 text-micro font-semibold tracking-wider text-faint uppercase">{{ t('workHub.target.agents') }}</p>
                <button
                  v-for="item in filteredAgents"
                  :key="item.key"
                  type="button"
                  class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
                  :class="isAgentActive(item) ? SELECTED_ROW_CLASSES : 'text-ink'"
                  @click="pickAgent(item)"
                >
                  <div class="flex min-w-0 items-center gap-2.5">
                    <AgentPortrait :who="item.member.agentId" :size="20" class="shrink-0" />
                    <div class="flex min-w-0 flex-col">
                      <span class="truncate text-caption font-medium">{{ item.agent.name }}</span>
                      <span class="truncate text-micro text-faint">{{ item.agent.role || item.projectName }}</span>
                    </div>
                  </div>
                  <UiSelectionMark v-if="isAgentActive(item)" />
                </button>
              </template>

              <!-- 3. MODELOS POR PROVEDOR -->
              <template v-if="activeRail === 'all'">
                <template v-for="group in visibleProviderGroups" :key="group.id">
                  <p class="px-2 pt-1.5 text-micro font-semibold tracking-wider text-faint uppercase">
                    {{ group.label }}
                  </p>
                  <ThreadModelRow
                    v-for="m in group.models.slice(0, normalizedQuery ? 30 : 4)"
                    :key="`${group.id}:${m.baseModelId}`"
                    :provider-id="group.id"
                    :provider-label="group.label"
                    :name="m.displayName"
                    :active="isModelActive(group.id, m.baseModelId)"
                    :effort="effectiveEffortFor(m.supportedEfforts)"
                    :levels="m.supportedEfforts"
                    :compact="compact"
                    :effort-highlighted="highlightedEffortKey === effortTargetKey('provider', group.id, m.baseModelId)"
                    :effort-target-key="effortTargetKey('provider', group.id, m.baseModelId)"
                    @pick="pickModel(group.id, m.baseModelId, m.displayName, m.tierEffort)"
                    @effort="pickEffort(group.id, m.baseModelId, m.displayName, $event)"
                    @confirm-effort="close"
                  />
                </template>
              </template>

              <!-- Single provider tab -->
              <template v-else-if="activeRail !== 'teams' && activeRail !== 'agents'">
                <ThreadModelRow
                  v-for="m in activeProviderModels"
                  :key="`${activeRail}:${m.baseModelId}`"
                  :provider-id="activeRail"
                  :name="m.displayName"
                  :active="isModelActive(activeRail, m.baseModelId)"
                  :effort="effectiveEffortFor(m.supportedEfforts)"
                  :levels="m.supportedEfforts"
                  :compact="compact"
                  :effort-highlighted="highlightedEffortKey === effortTargetKey('provider', activeRail, m.baseModelId)"
                  :effort-target-key="effortTargetKey('provider', activeRail, m.baseModelId)"
                  @pick="pickModel(activeRail, m.baseModelId, m.displayName, m.tierEffort)"
                  @effort="pickEffort(activeRail, m.baseModelId, m.displayName, $event)"
                  @confirm-effort="close"
                />
                <button
                  v-if="hasMoreModels"
                  type="button"
                  class="cursor-pointer px-2 py-1.5 text-left text-caption text-muted hover:text-ink"
                  @click="showAllModels = true"
                >
                  {{ t('workHub.target.showMore') }}
                </button>
              </template>

              <p
                v-if="
                  (activeRail === 'teams' && filteredTeams.length === 0) ||
                  (activeRail === 'agents' && filteredAgents.length === 0)
                "
                class="py-8 text-center text-tiny text-muted"
              >
                {{ t('workHub.target.empty') }}
              </p>
            </div>
          </div>
        </div>

        <!-- Compact bottom footer -->
        <footer class="flex items-center justify-end gap-2 border-t border-line bg-surface-2/30 px-3 py-1.5 text-tiny">
          <button
            type="button"
            class="cursor-pointer rounded-sm px-2 py-0.5 text-muted transition-colors hover:bg-hover hover:text-ink"
            @click="() => { close(); providersStore.openSetup() }"
          >
            {{ t('workHub.target.manageProviders') }}
          </button>
        </footer>
      </div>
    </Teleport>
  </div>
</template>
