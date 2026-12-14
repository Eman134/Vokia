<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiSketchBox from '../../ui/UiSketchBox.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useLearningSuggestions } from '../memory/useLearningSuggestions'
import { hashSeed } from '../orchestration/flowGraph'
import { EXECUTION_MODE_INFO } from '../permissions/executionModes'
import { useExecutionMode } from '../permissions/useExecutionMode'
import { useProjects } from '../projects/useProjects'
import ProviderModelPickerModal, {
  type ModelSelectionPayload,
} from '../providers/ProviderModelPickerModal.vue'
import { EFFORT_LABELS, normalizeReasoningEffort } from '../providers/providerModelCatalog'
import { useActiveLlm } from '../providers/useActiveLlm'
import { useTemporaryOverrides } from '../providers/useTemporaryOverrides'
import AgentPortrait from '../team/AgentPortrait.vue'
import type { AgentDraft, AgentProfile } from '../team/teamApi'
import { normalizeName, useRoster } from '../team/useRoster'
import { PROVIDERS_SECTION_TITLE } from '../settings/configuracoesSample'
import { useUsageAnalytics } from '../usage/useUsageAnalytics'
import AgentSettingsRow from './AgentSettingsRow.vue'
import AgentSettingsSubpanel, { type AgentSubpanelId } from './AgentSettingsSubpanel.vue'
import NewAgentDialog from './NewAgentDialog.vue'
import TemporaryOverrideBadge from './TemporaryOverrideBadge.vue'
import { findChatColor } from './agentChatColors'
import { resolveAgentLlm } from './agentPicker'
import { DEFAULT_SECTION_ID, groupAgentsBySection, SECTION_NAME_MAX_CHARS } from './agentSections'
import { useAgentSections } from './useAgentSections'

const COLUMNS_CLASSES =
  'grid min-h-0 min-w-0 flex-1 grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,380px)] xl:grid-cols-[minmax(0,1fr)_minmax(0,440px)]'
const LIST_CLASSES = 'flex w-full min-w-0 flex-col gap-3 rounded-md bg-surface p-4'
const FICHA_CLASSES = 'flex w-full min-w-0 flex-col gap-3 rounded-md border border-line bg-surface p-4'
const SECTION_CARD_CLASSES =
  'flex flex-col divide-y divide-line overflow-hidden rounded-md border border-line bg-surface'
const SECTION_TITLE_CLASSES = 'px-1 text-small font-semibold uppercase tracking-wider text-muted'
const IDENTITY_INPUT_CLASSES =
  `w-full min-w-0 rounded-md border border-line bg-surface px-3 py-1.5 text-control text-ink placeholder:text-faint disabled:bg-surface-2 disabled:text-muted ${INK_FOCUS_CLASSES}`
const ROW_BASE_CLASSES =
  'flex min-w-0 cursor-pointer items-center gap-2.5 rounded-md border-[1.5px] px-2.5 py-2 text-left'
const ROW_ACTIVE_CLASSES = HAND_SELECTED_CLASSES
const ROW_INACTIVE_CLASSES = 'border-transparent hover:bg-surface-2'
const NAME_CLASSES = 'truncate text-control font-semibold text-ink'
const FRAME_CLASSES = 'shrink-0 p-0.5'
const SECTION_HEADER_BUTTON_CLASSES = `inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-1 py-0.5 text-small font-semibold uppercase tracking-wider text-muted transition-colors hover:text-ink ${INK_FOCUS_CLASSES}`
const SECTION_ACTION_BUTTON_CLASSES = `grid size-6 cursor-pointer place-items-center rounded-sm text-tiny text-muted transition-colors hover:bg-surface-2 hover:text-ink disabled:cursor-not-allowed disabled:opacity-35 ${INK_FOCUS_CLASSES}`
const SECTION_DROP_ACTIVE_CLASSES = 'rounded-md bg-accent-soft/20 ring-1 ring-accent'
const UNCATEGORIZED_DROP_KEY = '__uncategorized__'
const SECTION_DROP_SELECTOR = '[data-section-key]'
const DRAG_START_DISTANCE_PX = 6
const DRAG_GHOST_CLASSES = 'pointer-events-none fixed z-50 rotate-1 bg-surface opacity-90 shadow-lg'
const DROP_PREVIEW_CLASSES = 'pointer-events-none flex min-w-0 items-center gap-2.5 rounded-md border-[1.5px] border-dashed border-accent bg-accent-soft/20 px-2.5 py-2 opacity-70'
const DRAGGED_ORIGIN_CLASSES = 'opacity-40'
const UNASSIGNED_SECTION_VALUE = ''
const PORTRAIT_SIZE = 28
const FICHA_PORTRAIT_SIZE = 44

const { t } = useI18n()

const roster = useRoster()
const activeLlm = useActiveLlm()
if (!activeLlm.loaded) void activeLlm.load()
const overrides = useTemporaryOverrides()
const navigation = useNavigation()
const projects = useProjects()
const learning = useLearningSuggestions()
const artifacts = useArtifacts()
const executionMode = useExecutionMode()
const usageAnalytics = useUsageAnalytics()
const agentSections = useAgentSections()

const query = ref('')
const selectedId = ref<string | null>(null)
const creatingSection = ref(false)
const newSectionName = ref('')
const newSectionInput = ref<HTMLInputElement | null>(null)
const newSectionButtonWrap = ref<HTMLElement | null>(null)
const editingSectionId = ref<string | null>(null)
const editingSectionName = ref('')
const draggingAgentId = ref<string | null>(null)
const dragGhost = ref<{ x: number; y: number; width: number; height: number }>({ x: 0, y: 0, width: 0, height: 0 })
let pendingDrag: { agentId: string; x: number; y: number; offsetX: number; offsetY: number; width: number; height: number } | null = null
let suppressNextClick = false
const dragOverSectionKey = ref<string | null>(null)
const dialog = ref<{ agent?: AgentProfile } | null>(null)
const modelPickerOpen = ref(false)
const activeSubpanel = ref<AgentSubpanelId | null>(null)
const showAdvanced = ref(false)
const subpanelTrigger = ref<HTMLElement | null>(null)
const failure = ref<string | null>(null)
const saving = ref(false)
const removing = ref(false)
const identitySaved = ref(false)

const draftName = ref('')
const draftTitle = ref('')
const draftDescription = ref('')
let identityTimer: ReturnType<typeof setTimeout> | null = null

type DomainFilter = 'all' | 'core' | 'eng' | 'content' | 'custom'
const CORE_AGENT_IDS = new Set(['ember', 'advisor', 'axiom', 'triage'])
const ENG_AGENT_IDS = new Set(['kairo', 'sentry', 'oracle', 'vexa', 'gitta', 'vigil'])
const CONTENT_AGENT_IDS = new Set([
  'marco', 'lira', 'kael', 'sonar', 'pauta', 'fato', 'frame', 'motion', 'ritmo', 'legenda', 'copy', 'qa', 'vertex',
])

function agentDomainOf(agent: AgentProfile): Exclude<DomainFilter, 'all'> {
  if (!agent.builtin) return 'custom'
  if (CORE_AGENT_IDS.has(agent.id)) return 'core'
  if (ENG_AGENT_IDS.has(agent.id)) return 'eng'
  if (CONTENT_AGENT_IDS.has(agent.id)) return 'content'
  return 'core'
}

const domainFilter = ref<DomainFilter>('all')
const showMoreDetails = ref(false)

const domainCounts = computed(() => {
  const counts: Record<DomainFilter, number> = {
    all: roster.agents.length,
    core: 0,
    eng: 0,
    content: 0,
    custom: 0,
  }
  for (const agent of roster.agents) {
    counts[agentDomainOf(agent)] += 1
  }
  return counts
})

const domainChips = computed(() =>
  (
    [
      { id: 'all', label: t('agents.panel.filterAll') },
      { id: 'core', label: t('agents.panel.filterCore') },
      { id: 'eng', label: t('agents.panel.filterEng') },
      { id: 'content', label: t('agents.panel.filterContent') },
      { id: 'custom', label: t('agents.panel.filterCustom') },
    ] as const
  )
    .map((chip) => ({ ...chip, count: domainCounts.value[chip.id] }))
    .filter((chip) => chip.id === 'all' || chip.count > 0),
)

const moreOptionsCount = computed(() => (agentSections.hasSections ? 5 : 4))

const visible = computed(() => {
  const key = normalizeName(query.value.trim())
  return roster.agents.filter((agent) => {
    if (domainFilter.value !== 'all' && agentDomainOf(agent) !== domainFilter.value) {
      return false
    }
    return (
      key === '' ||
      normalizeName(agent.name).includes(key) ||
      normalizeName(agent.role).includes(key) ||
      normalizeName(agent.title ?? '').includes(key)
    )
  })
})

const draggingAgent = computed(() => roster.agents.find((agent) => agent.id === draggingAgentId.value) ?? null)

function showDropPreview(group: { id: string | null; agents: readonly { id: string }[] }): boolean {
  const dragged = draggingAgent.value
  if (!dragged || dragOverSectionKey.value !== sectionDropKey(group.id)) return false
  return !group.agents.some((agent) => agent.id === dragged.id)
}

const groupedSections = computed(() =>
  groupAgentsBySection(visible.value, agentSections.state, {
    searching: query.value.trim() !== '' || domainFilter.value !== 'all',
    keepEmptyUncategorized: draggingAgentId.value !== null,
  }),
)

const sectionSelectOptions = computed(() => [
  { label: t('agents.sections.uncategorized'), value: UNASSIGNED_SECTION_VALUE },
  ...agentSections.sections.map((section) => ({ label: section.name, value: section.id })),
])

const selectedAgentSection = computed<string>({
  get: () => (selected.value ? (agentSections.sectionOf(selected.value.id) ?? UNASSIGNED_SECTION_VALUE) : UNASSIGNED_SECTION_VALUE),
  set: (value: string) => {
    if (!selected.value) return
    agentSections.assignAgent(selected.value.id, value === UNASSIGNED_SECTION_VALUE ? null : value)
  },
})

function openCreateSection(): void {
  creatingSection.value = true
  newSectionName.value = ''
  void nextTick(() => newSectionInput.value?.focus())
}

function cancelCreateSection(): void {
  creatingSection.value = false
  newSectionName.value = ''
  void nextTick(() => newSectionButtonWrap.value?.querySelector('button')?.focus())
}

function submitCreateSection(): void {
  const created = agentSections.createSection(newSectionName.value)
  if (!created) return
  creatingSection.value = false
  newSectionName.value = ''
}

function focusRenameInput(element: unknown): void {
  if (element instanceof HTMLInputElement) {
    element.focus()
    element.select()
  }
}

function startRenameSection(id: string, currentName: string): void {
  editingSectionId.value = id
  editingSectionName.value = currentName
}

function commitRenameSection(id: string): void {
  if (editingSectionId.value !== id) return
  agentSections.renameSection(id, editingSectionName.value)
  editingSectionId.value = null
  editingSectionName.value = ''
}

function cancelRenameSection(): void {
  editingSectionId.value = null
  editingSectionName.value = ''
}

function sectionDropKey(id: string | null): string {
  return id ?? UNCATEGORIZED_DROP_KEY
}

// Não usa DnD HTML5: com dragDropEnabled ativo no Tauri/Windows o webview o intercepta (necessário para soltar arquivos no composer).
function sectionKeyAt(x: number, y: number): string | null {
  const target = document.elementFromPoint(x, y)
  return target?.closest<HTMLElement>(SECTION_DROP_SELECTOR)?.dataset.sectionKey ?? null
}

function stopTrackingDrag(): void {
  window.removeEventListener('pointermove', onDragPointerMove)
  window.removeEventListener('pointerup', onDragPointerUp)
  window.removeEventListener('pointercancel', onDragPointerCancel)
  pendingDrag = null
  draggingAgentId.value = null
  dragOverSectionKey.value = null
}

function onAgentPointerDown(agentId: string, event: PointerEvent): void {
  if (event.button !== 0) return
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  pendingDrag = {
    agentId,
    x: event.clientX,
    y: event.clientY,
    offsetX: event.clientX - rect.left,
    offsetY: event.clientY - rect.top,
    width: rect.width,
    height: rect.height,
  }
  window.addEventListener('pointermove', onDragPointerMove)
  window.addEventListener('pointerup', onDragPointerUp)
  window.addEventListener('pointercancel', onDragPointerCancel)
}

function onDragPointerMove(event: PointerEvent): void {
  if (!pendingDrag) return
  if (draggingAgentId.value === null) {
    const distance = Math.hypot(event.clientX - pendingDrag.x, event.clientY - pendingDrag.y)
    if (distance < DRAG_START_DISTANCE_PX) return
    draggingAgentId.value = pendingDrag.agentId
  }
  dragGhost.value = {
    x: event.clientX - pendingDrag.offsetX,
    y: event.clientY - pendingDrag.offsetY,
    width: pendingDrag.width,
    height: pendingDrag.height,
  }
  dragOverSectionKey.value = sectionKeyAt(event.clientX, event.clientY)
}

function onDragPointerUp(event: PointerEvent): void {
  const agentId = draggingAgentId.value
  if (agentId !== null) {
    suppressNextClick = true
    setTimeout(() => { suppressNextClick = false }, 0)
    const key = sectionKeyAt(event.clientX, event.clientY)
    if (key !== null) agentSections.assignAgent(agentId, key === UNCATEGORIZED_DROP_KEY ? null : key)
  }
  stopTrackingDrag()
}

function onDragPointerCancel(): void {
  stopTrackingDrag()
}

function onAgentClick(agentId: string): void {
  if (suppressNextClick) return
  selectedId.value = agentId
}

onBeforeUnmount(stopTrackingDrag)

const selected = computed(
  () => roster.agents.find((agent) => agent.id === selectedId.value) ?? roster.agents[0] ?? null,
)

watch(
  () => roster.agents,
  (agents) => {
    if (agents.length === 0) return
    const builtinIds = agents.filter((agent) => agent.builtin).map((agent) => agent.id)
    agentSections.seedDefaultSection(t('agents.sections.defaultName'), builtinIds)
  },
  { immediate: true },
)

watch(
  selected,
  (agent, prev) => {
    if (agent?.id !== prev?.id) {
      activeSubpanel.value = null
      showAdvanced.value = false
      showMoreDetails.value = false
      failure.value = null
      if (identityTimer) {
        clearTimeout(identityTimer)
        identityTimer = null
      }
    }
    draftName.value = agent?.name ?? ''
    draftTitle.value = agent?.title ?? ''
    draftDescription.value = agent?.description ?? ''
  },
  { immediate: true },
)

const providerLabelOf = (cli: string): string => roster.presets.find((p) => p.id === cli)?.label ?? cli
const primaryProviderLabel = computed(() => providerLabelOf(activeLlm.active.cli) || '—')
const backupLabels = computed(() =>
  activeLlm.fallback.enabled ? activeLlm.fallback.chain.map((item) => providerLabelOf(item.cli)) : [],
)

const modelSummary = computed(() => {
  const agent = selected.value
  if (!agent) return ''
  const resolved = resolveAgentLlm(agent, { presets: roster.presets, activeLlm: activeLlm.active })
  const effort = normalizeReasoningEffort(agent.reasoningEffort)
  const effortText = effort ? ` · ${EFFORT_LABELS[effort]}` : ''
  const prefix = agent.followDefaultLlm ? t('agents.panel.globalDefaultPrefix') : ''
  return `${prefix}${resolved.providerLabel} · ${resolved.model}${effortText}`
})

const backupSummary = computed(() => {
  const agent = selected.value
  if (!agent) return t('agents.panel.backupGlobal')
  if (agent.backupMode === 'ask') return t('agents.panel.backupAsk')
  if (agent.backupMode === 'auto') {
    const count = agent.fallback.length
    return t('agents.panel.backupAuto', { models: t('agents.panel.modelsCount', { count }, count) })
  }
  if (agent.fallback.length > 0) {
    return t('agents.panel.modelsCount', { count: agent.fallback.length }, agent.fallback.length)
  }
  return t('agents.panel.backupGlobal')
})

const chatColorInfo = computed(() => findChatColor(selected.value?.chatColor))

const notificationSummary = computed(() => {
  const mode = selected.value?.notificationMode
  if (mode === 'needs_me') return t('agents.panel.notifyNeedsMe')
  if (mode === 'mute') return t('agents.panel.notifyMute')
  return t('agents.panel.notifyDefault')
})

const transportSummary = computed(() => {
  const agent = selected.value
  if (!agent) return ''
  const preset = roster.presets.find((p) => p.id === agent.cli)
  const transport = preset?.toolTransport ?? (preset?.supportsMcp ? 'mcp-native' : 'none')
  if (transport === 'mcp-native') return t('agents.panel.transportMcp')
  if (transport === 'vokia-cli') return t('agents.panel.transportCli')
  return t('agents.panel.transportTextOnly')
})

const permissionsSummary = computed(() => {
  const mode = executionMode.modeOf(projects.selected?.id)
  return EXECUTION_MODE_INFO[mode]?.label ?? t('agents.panel.permReadFallback')
})

const foldersSummary = computed(() => {
  const count = selected.value?.extraDirs?.length ?? 0
  if (count === 0) return t('agents.panel.foldersNone')
  return t('agents.panel.foldersCount', { count }, count)
})

const instructionsSummary = computed(() => {
  const len = selected.value?.extraInstructions.trim().length ?? 0
  return len > 0 ? t('agents.panel.charsCount', { count: len }) : t('agents.panel.defaultWord')
})

function buildDraft(agent: AgentProfile, overridesDraft: Partial<AgentDraft> = {}): AgentDraft {
  return {
    name: agent.name,
    role: agent.role,
    avatar: agent.avatar,
    cli: agent.cli,
    model: agent.model,
    modelTier: agent.modelTier ?? null,
    reasoningEffort: agent.reasoningEffort ?? null,
    command: agent.command,
    followDefaultLlm: agent.followDefaultLlm,
    fallback: agent.fallback,
    title: agent.title ?? null,
    description: agent.description ?? null,
    chatColor: agent.chatColor ?? null,
    extraDirs: agent.extraDirs ?? [],
    notificationMode: agent.notificationMode ?? null,
    backupMode: agent.backupMode ?? null,
    ...overridesDraft,
  }
}

async function patchSelected(changes: Partial<AgentDraft>): Promise<void> {
  const agent = selected.value
  if (!agent) return
  saving.value = true
  failure.value = null
  try {
    await roster.update(agent.id, buildDraft(agent, changes))
    identitySaved.value = true
    setTimeout(() => {
      identitySaved.value = false
    }, 1500)
  } catch (error) {
    failure.value = String(error)
  } finally {
    saving.value = false
  }
}

function scheduleIdentitySave(): void {
  const agent = selected.value
  if (!agent || agent.builtin) return
  if (identityTimer) clearTimeout(identityTimer)
  identityTimer = setTimeout(() => {
    const nextName = draftName.value.trim()
    const nextTitle = draftTitle.value.trim() || null
    const nextDesc = draftDescription.value.trim() || null
    if (
      nextName === agent.name &&
      nextTitle === (agent.title ?? null) &&
      nextDesc === (agent.description ?? null)
    ) {
      return
    }
    if (!nextName) return
    void patchSelected({
      name: nextName,
      title: nextTitle,
      description: nextDesc,
    })
  }, 450)
}

async function setFollowPrimary(follow: boolean): Promise<void> {
  const agent = selected.value
  if (!agent) return
  if (!agent.builtin) {
    await patchSelected({ followDefaultLlm: follow })
    return
  }
  saving.value = true
  failure.value = null
  try {
    await roster.updateBuiltin(agent.id, {
      cli: agent.cli,
      modelTier: agent.modelTier ?? null,
      model: agent.modelTier ? null : agent.model,
      reasoningEffort: agent.reasoningEffort ?? null,
      fallback: agent.fallback,
      followDefaultLlm: follow,
    })
  } catch (error) {
    failure.value = String(error)
  } finally {
    saving.value = false
  }
}

async function handleModelSelect(payload: ModelSelectionPayload): Promise<void> {
  const agent = selected.value
  if (!agent) return
  saving.value = true
  failure.value = null
  try {
    if (agent.builtin) {
      await roster.updateBuiltin(agent.id, {
        cli: payload.cli,
        modelTier: null,
        model: payload.model,
        reasoningEffort: payload.reasoningEffort,
        fallback: agent.fallback,
        followDefaultLlm: false,
      })
    } else {
      // Comando próprio vale só para a CLI em que foi escrito; ao trocar, volta ao padrão do provedor.
      const nextCommand = payload.cli !== agent.cli ? '' : agent.command
      await roster.update(
        agent.id,
        buildDraft(agent, {
          cli: payload.cli,
          model: payload.model,
          modelTier: null,
          reasoningEffort: payload.reasoningEffort,
          followDefaultLlm: false,
          command: nextCommand,
        }),
      )
    }
  } catch (error) {
    failure.value = String(error)
  } finally {
    saving.value = false
  }
}

function openSubpanel(id: AgentSubpanelId, event: MouseEvent): void {
  subpanelTrigger.value = event.currentTarget instanceof HTMLElement ? event.currentTarget : null
  activeSubpanel.value = id
}

function closeSubpanel(): void {
  activeSubpanel.value = null
  void nextTick(() => {
    subpanelTrigger.value?.focus()
    subpanelTrigger.value = null
  })
}

function openUsageForAgent(): void {
  const agent = selected.value
  if (!agent) return
  void usageAnalytics.setAgentFilter(agent.id)
  navigation.goTo('estatisticas')
}

function openAgentMemories(): void {
  const agent = selected.value
  learning.setAgentFilter(agent ? agent.id : null)
  navigation.goTo('memoria')
}

function onSaved(profile: AgentProfile): void {
  if (!dialog.value?.agent) agentSections.assignAgent(profile.id, DEFAULT_SECTION_ID)
  selectedId.value = profile.id
}

async function removeSelected(): Promise<void> {
  const agent = selected.value
  if (!agent || removing.value) return
  removing.value = true
  failure.value = null
  try {
    await roster.remove(agent.id)
    activeSubpanel.value = null
    selectedId.value = null
  } catch (error) {
    failure.value = String(error)
  } finally {
    removing.value = false
  }
}
</script>

<template>
  <div :class="COLUMNS_CLASSES">
    <div :class="LIST_CLASSES">
      <div class="flex flex-wrap items-end gap-2">
        <UiField v-model="query" class="min-w-[200px] flex-1" :label="t('agents.searchLabel')" />
        <div class="flex flex-wrap items-center gap-2">
          <span ref="newSectionButtonWrap">
            <UiButton variant="quiet" size="sm" data-testid="new-agent-section-btn" @press="openCreateSection">
              + {{ t('agents.sections.newButton') }}
            </UiButton>
          </span>
          <UiCreateButton @press="dialog = {}">{{ t('agents.newAgent') }}</UiCreateButton>
        </div>
      </div>
      <form
        v-if="creatingSection"
        class="flex items-center gap-2 rounded-md border border-line bg-surface-2/60 p-2"
        data-testid="new-agent-section-form"
        @submit.prevent="submitCreateSection"
      >
        <input
          ref="newSectionInput"
          v-model="newSectionName"
          type="text"
          :maxlength="SECTION_NAME_MAX_CHARS"
          :placeholder="t('agents.sections.placeholder')"
          :aria-label="t('agents.sections.newButton')"
          :class="IDENTITY_INPUT_CLASSES"
          @keydown.esc.prevent="cancelCreateSection"
        />
        <UiButton variant="primary" size="sm" :disabled="!newSectionName.trim()" @press="submitCreateSection">
          {{ t('agents.sections.createAction') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" @press="cancelCreateSection">
          {{ t('common.cancel') }}
        </UiButton>
      </form>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-1.5" role="group" :aria-label="t('agents.panel.filterAll')">
          <button
            v-for="chip in domainChips"
            :key="chip.id"
            type="button"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors"
            :class="
              domainFilter === chip.id
                ? 'border-ink bg-ink text-paper'
                : 'border-line bg-surface-2/60 text-muted hover:bg-surface-2 hover:text-ink'
            "
            :aria-pressed="domainFilter === chip.id"
            :data-testid="`agents-domain-chip-${chip.id}`"
            @click="domainFilter = chip.id"
          >
            <span>{{ chip.label }}</span>
            <span class="opacity-70">{{ chip.count }}</span>
          </button>
        </div>

        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-line bg-surface-2/60 px-2.5 py-1 text-tiny text-muted transition-colors hover:bg-surface-2 hover:text-ink"
          :title="backupLabels.length > 0 ? t('agents.panel.backupRoute', { route: backupLabels.join(' → ') }) : undefined"
          data-testid="agents-primary-provider"
          @click="navigation.openSettingsSection(PROVIDERS_SECTION_TITLE)"
        >
          <span>{{ t('agents.panel.primaryCompact') }}</span>
          <b class="font-semibold text-ink">{{ primaryProviderLabel }}</b>
        </button>
      </div>
      <p v-if="visible.length === 0 && !agentSections.hasSections" class="text-caption text-muted">{{ t('agents.noAgents') }}</p>
      <div
        v-else-if="agentSections.hasSections"
        class="flex flex-col gap-3.5"
        data-testid="agents-sectioned-list"
      >
        <p v-if="groupedSections.length === 0" class="text-caption text-muted">{{ t('agents.noAgents') }}</p>
        <section
          v-for="(group, groupIndex) in groupedSections"
          :key="sectionDropKey(group.id)"
          class="flex flex-col gap-2 p-1 transition-colors"
          :class="dragOverSectionKey === sectionDropKey(group.id) ? SECTION_DROP_ACTIVE_CLASSES : undefined"
          :data-testid="group.id ? `agent-section-${group.id}` : 'agent-section-uncategorized'"
          :data-section-key="sectionDropKey(group.id)"
        >
          <header class="group/sec flex items-center gap-2">
            <template v-if="group.id !== null && editingSectionId === group.id">
              <input
                :ref="focusRenameInput"
                v-model="editingSectionName"
                type="text"
                :maxlength="SECTION_NAME_MAX_CHARS"
                :aria-label="t('agents.sections.rename')"
                class="h-7 w-52 max-w-full rounded-sm border border-line bg-surface px-2 text-caption font-medium text-ink"
                :class="INK_FOCUS_CLASSES"
                @keydown.enter.prevent="commitRenameSection(group.id)"
                @keydown.esc.prevent="cancelRenameSection()"
                @blur="commitRenameSection(group.id)"
              />
            </template>
            <button
              v-else
              type="button"
              :class="SECTION_HEADER_BUTTON_CLASSES"
              :aria-expanded="!group.collapsed"
              :title="group.collapsed ? t('agents.sections.expand') : t('agents.sections.collapse')"
              @click="agentSections.toggleCollapsed(group.id)"
            >
              <span class="text-tiny leading-none" aria-hidden="true">{{ group.collapsed ? '▸' : '▾' }}</span>
              <span>{{ group.name ?? t('agents.sections.uncategorized') }}</span>
              <span class="text-tiny font-normal text-faint">{{ group.agents.length }}</span>
            </button>
            <span class="h-px flex-1 bg-line/70" aria-hidden="true" />
            <div
              v-if="group.id !== null && editingSectionId !== group.id"
              class="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover/sec:opacity-100 focus-within:opacity-100"
            >
              <button
                v-if="agentSections.sections.length > 1"
                type="button"
                :class="SECTION_ACTION_BUTTON_CLASSES"
                :disabled="groupIndex === 0"
                :title="t('agents.sections.moveUp')"
                :aria-label="t('agents.sections.moveUp')"
                @click="agentSections.moveSection(group.id, -1)"
              >
                ↑
              </button>
              <button
                v-if="agentSections.sections.length > 1"
                type="button"
                :class="SECTION_ACTION_BUTTON_CLASSES"
                :disabled="groupIndex >= agentSections.sections.length - 1"
                :title="t('agents.sections.moveDown')"
                :aria-label="t('agents.sections.moveDown')"
                @click="agentSections.moveSection(group.id, 1)"
              >
                ↓
              </button>
              <button
                type="button"
                :class="SECTION_ACTION_BUTTON_CLASSES"
                :title="t('agents.sections.rename')"
                :aria-label="t('agents.sections.rename')"
                @click="startRenameSection(group.id, group.name ?? '')"
              >
                &#9998;
              </button>
              <button
                type="button"
                :class="SECTION_ACTION_BUTTON_CLASSES"
                :title="t('agents.sections.delete')"
                :aria-label="t('agents.sections.delete')"
                @click="agentSections.deleteSection(group.id)"
              >
                &times;
              </button>
            </div>
          </header>
          <template v-if="!group.collapsed">
            <div
              v-if="group.agents.length > 0 || showDropPreview(group)"
              class="grid grid-cols-1 gap-2 sm:grid-cols-2"
              data-testid="agents-mini-cards"
            >
              <button
                v-for="agent in group.agents"
                :key="agent.id"
                type="button"
                :class="[ROW_BASE_CLASSES, draggingAgentId !== null ? 'select-none' : undefined, draggingAgentId === agent.id ? DRAGGED_ORIGIN_CLASSES : undefined, selected?.id === agent.id ? ROW_ACTIVE_CLASSES : ROW_INACTIVE_CLASSES]"
                :aria-pressed="selected?.id === agent.id"
                @click="onAgentClick(agent.id)"
                @pointerdown="onAgentPointerDown(agent.id, $event)"
              >
                <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(agent.id)">
                  <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" />
                </UiSketchBox>
                <span class="flex min-w-0 flex-1 flex-col">
                  <span class="flex items-center gap-1">
                    <b :class="NAME_CLASSES">{{ agent.name }}</b>
                    <span
                      v-if="findChatColor(agent.chatColor)"
                      class="size-2 shrink-0 rounded-full border border-project-line"
                      :class="findChatColor(agent.chatColor)?.swatchClass"
                      aria-hidden="true"
                    />
                    <TemporaryOverrideBadge
                      v-if="overrides.byAgent(agent.id)"
                      :override="overrides.byAgent(agent.id)!"
                      :restoring="Boolean(overrides.restoring[agent.id])"
                      @restore="overrides.restore(agent.id)"
                    />
                    <span
                      v-if="!agent.followDefaultLlm"
                      class="ml-auto shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted"
                    >
                      {{ t('agents.panel.customModelBadge') }}
                    </span>
                  </span>
                  <span class="truncate text-small text-muted">{{ agent.title || agent.role }}</span>
                </span>
              </button>
              <div v-if="showDropPreview(group) && draggingAgent" :class="DROP_PREVIEW_CLASSES" data-testid="agent-drop-preview">
                <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(draggingAgent.id)">
                  <AgentPortrait :who="draggingAgent.id" :size="PORTRAIT_SIZE" />
                </UiSketchBox>
                <span class="flex min-w-0 flex-1 flex-col">
                  <b :class="NAME_CLASSES">{{ draggingAgent.name }}</b>
                  <span class="truncate text-small text-muted">{{ draggingAgent.title || draggingAgent.role }}</span>
                </span>
              </div>
            </div>
            <p
              v-else
              class="rounded-md border border-dashed border-line px-3 py-2.5 text-caption text-faint"
            >
              {{ t('agents.sections.emptyDropHint') }}
            </p>
          </template>
        </section>
      </div>
      <div v-else class="grid grid-cols-1 gap-2 sm:grid-cols-2" data-testid="agents-mini-cards">
        <button
          v-for="agent in visible"
          :key="agent.id"
          type="button"
          :class="[ROW_BASE_CLASSES, selected?.id === agent.id ? ROW_ACTIVE_CLASSES : ROW_INACTIVE_CLASSES]"
          :aria-pressed="selected?.id === agent.id"
          @click="selectedId = agent.id"
        >
          <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(agent.id)">
            <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" />
          </UiSketchBox>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="flex items-center gap-1">
              <b :class="NAME_CLASSES">{{ agent.name }}</b>
              <span
                v-if="findChatColor(agent.chatColor)"
                class="size-2 shrink-0 rounded-full border border-project-line"
                :class="findChatColor(agent.chatColor)?.swatchClass"
                aria-hidden="true"
              />
              <TemporaryOverrideBadge
                v-if="overrides.byAgent(agent.id)"
                :override="overrides.byAgent(agent.id)!"
                :restoring="Boolean(overrides.restoring[agent.id])"
                @restore="overrides.restore(agent.id)"
              />
              <span
                v-if="!agent.followDefaultLlm"
                class="ml-auto shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted"
              >
                {{ t('agents.panel.customModelBadge') }}
              </span>
            </span>
            <span class="truncate text-small text-muted">{{ agent.title || agent.role }}</span>
          </span>
        </button>
      </div>
    </div>

    <aside v-if="selected" :class="FICHA_CLASSES">
        <div class="flex flex-col gap-2">
          <div class="flex items-center gap-3">
            <div class="relative shrink-0">
              <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(selected.id)" bold>
                <AgentPortrait :who="selected.id" :size="FICHA_PORTRAIT_SIZE" live animated />
              </UiSketchBox>
              <button
                v-if="!selected.builtin"
                type="button"
                class="absolute -right-1 -bottom-1 grid size-5 cursor-pointer place-items-center rounded-full border border-line bg-surface text-tiny text-ink shadow-seg hover:bg-surface-2"
                :class="INK_FOCUS_CLASSES"
                :aria-label="t('agents.panel.editAvatar')"
                :title="t('agents.panel.editAvatar')"
                @click="openSubpanel('avatar', $event)"
              >
                &#9998;
              </button>
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="text-caption font-medium text-muted">{{ selected.role }}</span>
                <TemporaryOverrideBadge
                  v-if="overrides.byAgent(selected.id)"
                  :override="overrides.byAgent(selected.id)!"
                  :restoring="Boolean(overrides.restoring[selected.id])"
                  @restore="overrides.restore(selected.id)"
                />
                <span v-if="identitySaved" class="text-tiny text-ok">{{ t('agents.panel.saved') }}</span>
              </div>
              <p v-if="selected.builtin" class="text-small text-muted">{{ t('agents.builtinText') }}</p>
            </div>
          </div>

          <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <label class="flex flex-col gap-0.5">
              <span class="text-small font-medium text-muted">{{ t('agents.panel.nameLabel') }}</span>
              <input
                v-model="draftName"
                type="text"
                :class="IDENTITY_INPUT_CLASSES"
                :disabled="selected.builtin"
                @input="scheduleIdentitySave()"
              />
            </label>
            <label class="flex flex-col gap-0.5">
              <span class="text-small font-medium text-muted">{{ t('agents.panel.titleLabel') }}</span>
              <input
                v-model="draftTitle"
                type="text"
                maxlength="80"
                :placeholder="t('agents.titlePlaceholder')"
                :class="IDENTITY_INPUT_CLASSES"
                :disabled="selected.builtin"
                @input="scheduleIdentitySave()"
              />
            </label>
          </div>
          <label class="flex flex-col gap-0.5">
            <span class="text-small font-medium text-muted">{{ t('agents.panel.descriptionLabel') }}</span>
            <input
              v-model="draftDescription"
              type="text"
              maxlength="500"
              :placeholder="t('agents.descriptionPlaceholder')"
              :class="IDENTITY_INPUT_CLASSES"
              :disabled="selected.builtin"
              @input="scheduleIdentitySave()"
            />
          </label>
        </div>

        <UiNotice v-if="failure !== null" :text="failure" @close="failure = null" />

        <section class="flex flex-col gap-2">
          <div class="flex items-center justify-between gap-3 rounded-md border border-line bg-surface-2/60 px-3 py-2">
            <div class="min-w-0">
              <p class="text-caption font-medium text-ink">{{ t('agents.subpanel.followGlobalLlm') }}</p>
              <p class="text-tiny text-muted">{{ t('agents.subpanel.followGlobalLlmHint') }}</p>
            </div>
            <UiSwitch
              :label="t('agents.subpanel.followGlobalLlm')"
              :model-value="selected.followDefaultLlm"
              :disabled="saving"
              data-testid="agent-follow-global"
              @update:model-value="setFollowPrimary"
            />
          </div>
          <div :class="SECTION_CARD_CLASSES">
            <AgentSettingsRow
              :label="t('agents.panel.modelLabel')"
              :summary="modelSummary"
              chevron="down"
              @press="modelPickerOpen = true"
            />
            <AgentSettingsRow
              :label="t('agents.panel.instructionsLabel')"
              :summary="instructionsSummary"
              @press="openSubpanel('instructions', $event)"
            />
          </div>

          <button
            type="button"
            class="flex w-full cursor-pointer items-center justify-between rounded-md border border-line bg-surface px-3 py-2 text-caption font-medium text-muted transition-colors hover:bg-surface-2 hover:text-ink"
            :aria-expanded="showMoreDetails"
            data-testid="agent-more-options-toggle"
            @click="showMoreDetails = !showMoreDetails"
          >
            <span>{{ t('agents.panel.moreOptions', { count: moreOptionsCount }) }}</span>
            <span aria-hidden="true">{{ showMoreDetails ? '▾' : '▸' }}</span>
          </button>

          <template v-if="showMoreDetails">
            <div v-if="agentSections.hasSections" class="flex flex-col gap-0.5 rounded-md border border-line bg-surface px-3 py-2">
              <span class="text-small font-medium text-muted">{{ t('agents.sections.fieldLabel') }}</span>
              <UiSelect
                v-model="selectedAgentSection"
                :options="sectionSelectOptions"
                :label="t('agents.sections.fieldLabel')"
                data-testid="agent-section-select"
              />
            </div>
            <div :class="SECTION_CARD_CLASSES">
              <AgentSettingsRow
                :label="t('agents.panel.backupModelsLabel')"
                :summary="backupSummary"
                @press="openSubpanel('backup', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.usageLabel')"
                :summary="t('agents.panel.viewStats')"
                @press="openUsageForAgent()"
              />
              <AgentSettingsRow
                :label="t('agents.panel.permissionsLabel')"
                :summary="permissionsSummary"
                @press="openSubpanel('permissions', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.skillsLabel')"
                :summary="t('agents.panel.skillsSummary')"
                @press="openSubpanel('skills', $event)"
              />
            </div>
          </template>
        </section>

        <button
          type="button"
          class="flex cursor-pointer items-center justify-between rounded-md border border-line bg-surface px-3.5 py-2.5 text-caption font-medium text-ink transition-colors hover:bg-surface-2"
          :class="INK_FOCUS_CLASSES"
          aria-haspopup="dialog"
          :aria-expanded="showAdvanced"
          data-testid="agent-advanced-toggle"
          @click="showAdvanced = true"
        >
          <span>{{ t('agents.panel.advancedLabel') }}</span>
          <span aria-hidden="true">›</span>
        </button>
        <Teleport to="body">
          <div
            v-if="showAdvanced"
            class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
            data-testid="agent-advanced-modal"
            @mousedown.self="showAdvanced = false"
            @keydown.esc.window="showAdvanced = false"
          >
            <div
              role="dialog"
              aria-modal="true"
              :aria-label="t('agents.panel.advancedModalAria', { name: selected.name })"
              class="flex max-h-[85vh] w-[92vw] max-w-lg flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper"
            >
              <header class="flex items-center justify-between gap-2">
                <h2 class="text-control font-semibold text-ink">{{ t('agents.panel.advancedTitle', { name: selected.name }) }}</h2>
                <UiCloseButton @press="showAdvanced = false" />
              </header>
          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionBrain') }}</h3>
            <div :class="SECTION_CARD_CLASSES">
              <AgentSettingsRow
                :label="t('agents.panel.backupModelsLabel')"
                :summary="backupSummary"
                @press="showAdvanced = false; openSubpanel('backup', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.chatColorLabel')"
                :summary="chatColorInfo?.label ?? t('common.none')"
                :swatch-class="chatColorInfo?.swatchClass ?? null"
                @press="showAdvanced = false; openSubpanel('chatColor', $event)"
              />
            </div>
          </section>

          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionKnows') }}</h3>
            <div :class="SECTION_CARD_CLASSES">
              <AgentSettingsRow
                :label="t('agents.panel.memoriesLabel')"
                :summary="t('agents.panel.memoriesSaved', { count: learning.memories.length })"
                @press="showAdvanced = false; openAgentMemories()"
              />
              <AgentSettingsRow
                :label="t('agents.panel.filesLabel')"
                summary="0 B"
                @press="showAdvanced = false; openSubpanel('files', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.artifactsLabel')"
                :summary="t('agents.panel.artifactsLinked', { count: artifacts.documents.length })"
                @press="showAdvanced = false; openSubpanel('artifacts', $event)"
              />
            </div>
          </section>

          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionDoes') }}</h3>
            <div :class="SECTION_CARD_CLASSES">
              <AgentSettingsRow
                :label="t('agents.panel.routinesLabel')"
                :summary="t('agents.panel.routinesZero')"
                @press="showAdvanced = false; openSubpanel('routines', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.appsMcpLabel')"
                :summary="transportSummary"
                @press="showAdvanced = false; openSubpanel('mcp', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.exportShareLabel')"
                summary="JSON"
                @press="showAdvanced = false; openSubpanel('export', $event)"
              />
            </div>
          </section>

          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionRules') }} & {{ t('agents.sectionNotify') }}</h3>
            <div :class="SECTION_CARD_CLASSES">
              <AgentSettingsRow
                :label="t('agents.panel.foldersLabel')"
                :summary="foldersSummary"
                :chevron="(selected.extraDirs?.length ?? 0) === 0 ? 'plus' : 'right'"
                @press="showAdvanced = false; openSubpanel('folders', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.notificationModeLabel')"
                :summary="notificationSummary"
                @press="showAdvanced = false; openSubpanel('notifications', $event)"
              />
              <AgentSettingsRow
                :label="t('agents.panel.advancedSettingsLabel')"
                @press="showAdvanced = false; openSubpanel('advanced', $event)"
              />
            </div>
            <p class="px-1 text-small text-muted">{{ t('agents.notificationNote') }}</p>
          </section>
            </div>
          </div>
        </Teleport>
    </aside>

    <AgentSettingsSubpanel
      v-if="selected && activeSubpanel !== null"
      :agent="selected"
      :subpanel="activeSubpanel"
      :saving="saving"
      :removing="removing"
      :failure="failure"
      @back="closeSubpanel()"
      @patch="patchSelected($event)"
      @remove="removeSelected()"
      @clear-failure="failure = null"
    />

    <ProviderModelPickerModal
      v-if="selected"
      :open="modelPickerOpen"
      :title="t('agents.form.selectModelTitle')"
      :selected-provider-id="selected.cli"
      :selected-model="selected.model"
      :selected-model-tier="selected.modelTier ?? null"
      :selected-effort="normalizeReasoningEffort(selected.reasoningEffort)"
      :allowed-provider-ids="
        selected.builtin
          ? roster.presets
              .filter((p) => (p.toolTransport ?? (p.supportsMcp ? 'mcp-native' : 'none')) !== 'none')
              .map((p) => p.id)
          : null
      "
      :show-backup-shortcut="true"
      @close="modelPickerOpen = false"
      @select="handleModelSelect"
      @open-backup="modelPickerOpen = false; activeSubpanel = 'backup'"
    />

    <NewAgentDialog
      v-if="dialog"
      :agent="dialog.agent"
      @saved="onSaved"
      @close="dialog = null"
    />
  <Teleport to="body">
    <div
      v-if="draggingAgent"
      :class="[ROW_BASE_CLASSES, DRAG_GHOST_CLASSES]"
      :style="{ left: `${dragGhost.x}px`, top: `${dragGhost.y}px`, width: `${dragGhost.width}px`, height: `${dragGhost.height}px` }"
      aria-hidden="true"
    >
      <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(draggingAgent.id)">
        <AgentPortrait :who="draggingAgent.id" :size="PORTRAIT_SIZE" />
      </UiSketchBox>
      <span class="flex min-w-0 flex-1 flex-col">
        <b :class="NAME_CLASSES">{{ draggingAgent.name }}</b>
        <span class="truncate text-small text-muted">{{ draggingAgent.title || draggingAgent.role }}</span>
      </span>
    </div>
  </Teleport>
  </div>
</template>
