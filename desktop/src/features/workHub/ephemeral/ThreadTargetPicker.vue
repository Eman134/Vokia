<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { useAnchoredPopover } from '../../../ui/useAnchoredPopover'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search } from 'lucide-vue-next'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import { EFFORT_LABELS } from '../../providers/providerModelCatalog'
import { useProviders } from '../../providers/useProviders'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import type { ReasoningEffort } from '../../team/teamApi'
import type { EphemeralMember } from './ephemeralApi'
import ThreadModelRow from './ThreadModelRow.vue'
import ThreadTargetRail from './ThreadTargetRail.vue'
import {
  useThreadTargetCatalog,
  type ThreadAgentOption,
  type ThreadModelSelection,
  type ThreadTeamOption,
} from './useThreadTargetCatalog'

const MAX_DEFAULT_MODELS = 6
const MAX_RECENT_TARGETS = 8
const RECENT_STORAGE_KEY = 'vokia.recentTargets.v1'
const POPOVER_WIDE_CLASSES = 'h-[380px] w-[460px]'
const POPOVER_COMPACT_CLASSES = 'h-[340px] w-72'
const EFFORT_ORDER: readonly ReasoningEffort[] = ['low', 'medium', 'high', 'xhigh', 'max']

interface RecentTargetEntry {
  key: string
  kind: 'team' | 'agent' | 'model'
  label: string
  subtitle?: string
  providerId: string | null
  model: string | null
  effort: ReasoningEffort | null
  members: EphemeralMember[]
}

function loadRecentTargets(): RecentTargetEntry[] {
  if (typeof localStorage === 'undefined') return []
  try {
    const raw = localStorage.getItem(RECENT_STORAGE_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw)
    return Array.isArray(parsed) ? parsed.slice(0, MAX_RECENT_TARGETS) : []
  } catch {
    return []
  }
}

function saveRecentTargets(entries: RecentTargetEntry[]): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(entries))
  } catch {
    // Ignora falha de quota/storage privado.
  }
}

const { t } = useI18n()
const props = withDefaults(
  defineProps<{
    projectId?: number | null
    providerId?: string | null
    model?: string | null
    members?: EphemeralMember[]
  }>(),
  {
    projectId: undefined,
    providerId: 'claude',
    model: null,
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
const selectedEffort = ref<ReasoningEffort>('medium')
const recentTargets = ref<RecentTargetEntry[]>(loadRecentTargets())

function recordRecent(entry: RecentTargetEntry): void {
  const next = [entry, ...recentTargets.value.filter((item) => item.key !== entry.key)].slice(0, MAX_RECENT_TARGETS)
  recentTargets.value = next
  saveRecentTargets(next)
}

function pickRecent(entry: RecentTargetEntry): void {
  if (entry.effort) selectedEffort.value = entry.effort
  emit('select', {
    kind: entry.kind,
    providerId: entry.providerId,
    model: entry.model,
    effort: entry.effort,
    members: entry.members,
    label: entry.label,
  })
  recordRecent(entry)
  if (entry.kind !== 'model') close()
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
const showsEffort = computed(() => props.members.length === 0 && Boolean(props.model))
const triggerTitle = computed(() =>
  showsEffort.value ? `${triggerLabel.value} ${EFFORT_LABELS[selectedEffort.value]}` : triggerLabel.value,
)

function isTeamActive(team: ThreadTeamOption): boolean {
  if (props.members.length < 2) return false
  if (props.members.length !== team.members.length) return false
  const currentIds = new Set(props.members.map((m) => `${m.projectId}:${m.agentId}`))
  return team.members.every((m) => currentIds.has(`${m.projectId}:${m.agentId}`))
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

function toggle(): void {
  // O rótulo some quando o compositor está estreito (container query): o mesmo sinal decide o modo da janela.
  compact.value = labelEl.value?.offsetParent === null
  open.value = !open.value
}

function close(): void {
  if (!open.value) return
  open.value = false
  triggerEl.value?.focus()
}

function pickTeam(team: ThreadTeamOption): void {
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

function pickModel(providerId: string, modelId: string, displayName: string, effort?: ReasoningEffort): void {
  const finalEffort = effort ?? selectedEffort.value
  selectedEffort.value = finalEffort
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
}

function pickEffort(providerId: string, modelId: string, displayName: string, effort: ReasoningEffort): void {
  selectedEffort.value = effort
  emit('select', {
    kind: 'model',
    providerId,
    model: modelId,
    effort,
    members: [],
    label: displayName,
  })
}

function effortsFor(supported: readonly ReasoningEffort[] | undefined): ReasoningEffort[] {
  return supported && supported.length > 0 ? [...supported] : [...EFFORT_ORDER]
}

function switchRail(id: string): void {
  activeRail.value = id
  showAllModels.value = false
  void nextTick(() => searchEl.value?.focus())
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (!open.value) return
  const target = event.target as Node | null
  if (target && !rootEl.value?.contains(target) && !popoverEl.value?.contains(target)) {
    open.value = false
  }
}

function onDocumentKeydown(event: KeyboardEvent): void {
  if (open.value && event.key === 'Escape') {
    event.preventDefault()
    close()
  }
}

watch(open, async (isOpen) => {
  if (isOpen) {
    query.value = ''
    showAllModels.value = false
    await catalog.ensureLoaded(true)
    await nextTick()
    searchEl.value?.focus()
    document.addEventListener('pointerdown', onDocumentPointerDown)
    document.addEventListener('keydown', onDocumentKeydown)
  } else {
    document.removeEventListener('pointerdown', onDocumentPointerDown)
    document.removeEventListener('keydown', onDocumentKeydown)
  }
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocumentPointerDown)
  document.removeEventListener('keydown', onDocumentKeydown)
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
      <span v-if="showsEffort" :class="['text-faint', COMPOSER_LABEL_CLASSES]">{{ EFFORT_LABELS[selectedEffort] }}</span>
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
              <template v-if="activeRail === 'all' && !normalizedQuery && recentTargets.length > 0">
                <p class="px-2 pt-0.5 text-micro font-semibold tracking-wider text-faint uppercase">{{ t('workHub.target.recent') }}</p>
                <button
                  v-for="item in recentTargets"
                  :key="item.key"
                  type="button"
                  class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover text-ink"
                  @click="pickRecent(item)"
                >
                  <div class="flex min-w-0 items-center gap-2.5">
                    <span v-if="item.kind === 'team' && item.members.length > 1" class="flex shrink-0 items-center -space-x-1.5">
                      <span
                        v-for="m in item.members.slice(0, 3)"
                        :key="`${m.projectId}-${m.agentId}`"
                        class="inline-flex shrink-0 overflow-hidden rounded-full border border-surface bg-surface-2"
                      >
                        <AgentPortrait :who="m.agentId" :size="18" />
                      </span>
                    </span>
                    <AgentPortrait v-else-if="item.kind === 'agent' && item.members[0]" :who="item.members[0].agentId" :size="18" class="shrink-0" />
                    <ProviderIcon v-else-if="item.providerId" :provider-id="item.providerId" :size="15" />
                    <div class="flex min-w-0 flex-col">
                      <span class="truncate text-caption font-medium text-ink">{{ item.label }}</span>
                      <span v-if="item.subtitle" class="truncate text-micro text-faint">{{ item.subtitle }}</span>
                    </div>
                  </div>
                </button>
              </template>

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
                    :effort="selectedEffort"
                    :levels="effortsFor(m.supportedEfforts)"
                    :compact="compact"
                    @pick="pickModel(group.id, m.baseModelId, m.displayName)"
                    @effort="pickEffort(group.id, m.baseModelId, m.displayName, $event)"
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
                  :effort="selectedEffort"
                  :levels="effortsFor(m.supportedEfforts)"
                  :compact="compact"
                  @pick="pickModel(activeRail, m.baseModelId, m.displayName)"
                  @effort="pickEffort(activeRail, m.baseModelId, m.displayName, $event)"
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
