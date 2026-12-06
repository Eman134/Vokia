<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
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
import type { AgentDraft, AgentProfile, ModelTier } from '../team/teamApi'
import { normalizeName, useRoster } from '../team/useRoster'
import { PROVIDERS_SECTION_TITLE } from '../settings/configuracoesSample'
import { useUsageAnalytics } from '../usage/useUsageAnalytics'
import AgentSettingsRow from './AgentSettingsRow.vue'
import AgentSettingsSubpanel, { type AgentSubpanelId } from './AgentSettingsSubpanel.vue'
import NewAgentDialog from './NewAgentDialog.vue'
import TemporaryOverrideBadge from './TemporaryOverrideBadge.vue'
import { findChatColor } from './agentChatColors'
import { resolveAgentLlm } from './agentPicker'
import {
  BUILTIN_TEXT,
  DESCRIPTION_PLACEHOLDER,
  NEW_AGENT_LABEL,
  NO_AGENTS_TEXT,
  NOTIFICATION_NOTE,
  SEARCH_LABEL,
  SECTION_BRAIN,
  SECTION_DOES,
  SECTION_KNOWS,
  SECTION_NOTIFY,
  SECTION_RULES,
  TITLE_PLACEHOLDER,
} from './agentesCopy'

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
const PORTRAIT_SIZE = 28
const FICHA_PORTRAIT_SIZE = 44

const { t } = useI18n()

const TIER_KEYS: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const TIER_LABELS = computed<Record<ModelTier, string>>(() => ({
  basic: t('providers.tierBasic'),
  intermediate: t('providers.tierIntermediate'),
  advanced: t('providers.tierAdvanced'),
}))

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

const query = ref('')
const selectedId = ref<string | null>(null)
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

const visible = computed(() => {
  const key = normalizeName(query.value.trim())
  return roster.agents.filter(
    (agent) =>
      key === '' ||
      normalizeName(agent.name).includes(key) ||
      normalizeName(agent.role).includes(key) ||
      normalizeName(agent.title ?? '').includes(key),
  )
})

const selected = computed(
  () => roster.agents.find((agent) => agent.id === selectedId.value) ?? roster.agents[0] ?? null,
)

watch(
  selected,
  (agent, prev) => {
    if (agent?.id !== prev?.id) {
      activeSubpanel.value = null
      showAdvanced.value = false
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
  const baseModel = agent.modelTier
    ? `${TIER_LABELS.value[agent.modelTier]} (${resolved.model})`
    : resolved.model
  const effort = normalizeReasoningEffort(agent.reasoningEffort)
  const effortText = effort ? ` · ${EFFORT_LABELS[effort]}` : ''
  const prefix = agent.followDefaultLlm ? t('agents.panel.globalDefaultPrefix') : ''
  return `${prefix}${resolved.providerLabel} · ${baseModel}${effortText}`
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

async function setAgentTier(agent: AgentProfile, tier: ModelTier): Promise<void> {
  saving.value = true
  failure.value = null
  try {
    if (agent.builtin) {
      await roster.updateBuiltin(agent.id, {
        cli: agent.cli,
        modelTier: tier,
        model: null,
        reasoningEffort: agent.reasoningEffort ?? null,
        fallback: agent.fallback,
        followDefaultLlm: agent.followDefaultLlm,
      })
    } else {
      await roster.update(
        agent.id,
        buildDraft(agent, {
          model: '',
          modelTier: tier,
        }),
      )
    }
  } catch (error) {
    failure.value = String(error)
  } finally {
    saving.value = false
  }
}

async function handleModelSelect(payload: ModelSelectionPayload): Promise<void> {
  const agent = selected.value
  modelPickerOpen.value = false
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
        <UiField v-model="query" class="min-w-[200px] flex-1" :label="SEARCH_LABEL" />
        <div class="flex flex-wrap items-center gap-2">
          <UiCreateButton @press="dialog = {}">{{ NEW_AGENT_LABEL }}</UiCreateButton>
        </div>
      </div>
      <div
        class="flex flex-wrap items-center gap-x-2 gap-y-1 rounded-md bg-surface-2/60 px-3 py-2 text-caption text-muted"
        data-testid="agents-primary-provider"
      >
        <span>{{ t('agents.panel.primaryProvider') }}</span>
        <b class="font-semibold text-ink">{{ primaryProviderLabel }}</b>
        <span v-if="backupLabels.length > 0">· {{ t('agents.panel.backupRoute', { route: backupLabels.join(' → ') }) }}</span>
        <UiButton class="ml-auto" variant="quiet" size="sm" @press="navigation.openSettingsSection(PROVIDERS_SECTION_TITLE)">
          {{ t('agents.panel.changeProviders') }}
        </UiButton>
      </div>
      <p v-if="visible.length === 0" class="text-caption text-muted">{{ NO_AGENTS_TEXT }}</p>
      <div v-else class="grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3" data-testid="agents-mini-cards">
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
            </span>
            <span class="truncate text-small text-muted">{{ agent.title || agent.role }}</span>
          </span>
        </button>
      </div>
    </div>

    <aside v-if="selected" :class="FICHA_CLASSES">
        <!-- Cabeçalho de Identidade compacto -->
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
              <p v-if="selected.builtin" class="text-small text-muted">{{ BUILTIN_TEXT }}</p>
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
                :placeholder="TITLE_PLACEHOLDER"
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
              :placeholder="DESCRIPTION_PLACEHOLDER"
              :class="IDENTITY_INPUT_CLASSES"
              :disabled="selected.builtin"
              @input="scheduleIdentitySave()"
            />
          </label>
        </div>

        <UiNotice v-if="failure !== null" :text="failure" @close="failure = null" />

        <!-- Configurações essenciais -->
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
          <div class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-surface-2/60 px-3 py-2">
            <span class="text-tiny font-medium text-muted">{{ t('agents.panel.quickTierLabel') }}</span>
            <div class="flex items-center gap-1">
              <button
                v-for="tier in TIER_KEYS"
                :key="tier"
                type="button"
                :disabled="saving"
                :class="[
                  'cursor-pointer rounded-sm border px-2 py-0.5 text-tiny font-medium transition-colors',
                  selected.modelTier === tier
                    ? 'border-accent bg-accent-soft text-accent'
                    : 'border-line bg-surface text-muted hover:bg-hover hover:text-ink',
                ]"
                @click="setAgentTier(selected, tier)"
              >
                {{ TIER_LABELS[tier] }}
              </button>
            </div>
          </div>
          <div :class="SECTION_CARD_CLASSES">
            <AgentSettingsRow
              :label="t('agents.panel.modelLabel')"
              :summary="modelSummary"
              chevron="down"
              @press="modelPickerOpen = true"
            />
            <AgentSettingsRow
              :label="t('agents.panel.backupModelsLabel')"
              :summary="backupSummary"
              @press="openSubpanel('backup', $event)"
            />
            <AgentSettingsRow
              :label="t('agents.panel.instructionsLabel')"
              :summary="instructionsSummary"
              @press="openSubpanel('instructions', $event)"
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
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[1px]"
            data-testid="agent-advanced-modal"
            @mousedown.self="showAdvanced = false"
            @keydown.esc.window="showAdvanced = false"
          >
            <div
              role="dialog"
              aria-modal="true"
              :aria-label="t('agents.panel.advancedModalAria', { name: selected.name })"
              class="flex max-h-[85vh] w-[92vw] max-w-lg flex-col gap-4 overflow-y-auto rounded-[20px] border border-line bg-surface p-5 shadow-paper"
            >
              <header class="flex items-center justify-between gap-2">
                <h2 class="text-control font-semibold text-ink">{{ t('agents.panel.advancedTitle', { name: selected.name }) }}</h2>
                <UiCloseButton @press="showAdvanced = false" />
              </header>
          <!-- Cérebro -->
          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ SECTION_BRAIN }}</h3>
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

          <!-- Sabe -->
          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ SECTION_KNOWS }}</h3>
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

          <!-- Faz -->
          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ SECTION_DOES }}</h3>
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

          <!-- Regras & Notificações -->
          <section class="flex flex-col gap-1.5">
            <h3 :class="SECTION_TITLE_CLASSES">{{ SECTION_RULES }} & {{ SECTION_NOTIFY }}</h3>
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
            <p class="px-1 text-small text-muted">{{ NOTIFICATION_NOTE }}</p>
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
  </div>
</template>
