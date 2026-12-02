<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { trapFocus } from '../backlog/dialogFocus'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useArtifacts } from '../artifacts/useArtifacts'
import AvatarPicker from '../identities/AvatarPicker.vue'
import { useLearningSuggestions } from '../memory/useLearningSuggestions'
import { EXECUTION_MODE_INFO } from '../permissions/executionModes'
import { useExecutionMode } from '../permissions/useExecutionMode'
import { useProjects } from '../projects/useProjects'
import type {
  AgentBackupMode,
  AgentNotificationMode,
  AgentProfile,
  LlmTarget,
  ModelTier,
} from '../team/teamApi'
import { useRoster } from '../team/useRoster'
import AgentInstructions from './AgentInstructions.vue'
import { AGENT_CHAT_COLORS, findChatColor } from './agentChatColors'
import {
  BUILTIN_TEXT,
  COMMAND_LABEL,
  DELETE_AGENT_CONFIRM_LABEL,
  DELETE_AGENT_MESSAGE,
  DELETE_LABEL,
  NOTIFICATION_NOTE,
  RESTORE_DEFAULT_LABEL,
} from './agentesCopy'

export type AgentSubpanelId =
  | 'avatar'
  | 'backup'
  | 'chatColor'
  | 'instructions'
  | 'memories'
  | 'skills'
  | 'files'
  | 'artifacts'
  | 'routines'
  | 'mcp'
  | 'export'
  | 'permissions'
  | 'folders'
  | 'advanced'
  | 'notifications'

const { t } = useI18n()

const SUBPANEL_TITLES = computed<Record<AgentSubpanelId, string>>(() => ({
  avatar: t('agents.subpanel.titles.avatar'),
  backup: t('agents.subpanel.titles.backup'),
  chatColor: t('agents.subpanel.titles.chatColor'),
  instructions: t('agents.subpanel.titles.instructions'),
  memories: t('agents.subpanel.titles.memories'),
  skills: t('agents.subpanel.titles.skills'),
  files: t('agents.subpanel.titles.files'),
  artifacts: t('agents.subpanel.titles.artifacts'),
  routines: t('agents.subpanel.titles.routines'),
  mcp: t('agents.subpanel.titles.mcp'),
  export: t('agents.subpanel.titles.export'),
  permissions: t('agents.subpanel.titles.permissions'),
  folders: t('agents.subpanel.titles.folders'),
  advanced: t('agents.subpanel.titles.advanced'),
  notifications: t('agents.subpanel.titles.notifications'),
}))

const BACKUP_MODE_OPTIONS = computed<{ label: string; value: AgentBackupMode }[]>(() => [
  { label: t('agents.panel.backupGlobal'), value: 'global' },
  { label: t('agents.panel.backupAsk'), value: 'ask' },
  { label: t('agents.panel.backupAuto').replace(' ({models})', ''), value: 'auto' },
])

const NOTIFICATION_MODE_OPTIONS = computed<{ label: string; value: AgentNotificationMode; hint: string }[]>(() => [
  {
    label: t('agents.panel.notifyDefault'),
    value: 'default',
    hint: t('agents.subpanel.notifyDefaultHint'),
  },
  {
    label: t('agents.panel.notifyNeedsMe'),
    value: 'needs_me',
    hint: t('agents.subpanel.notifyNeedsMeHint'),
  },
  {
    label: t('agents.panel.notifyMute'),
    value: 'mute',
    hint: t('agents.subpanel.notifyMuteHint'),
  },
])

const TIER_OPTIONS = computed<{ label: string; value: ModelTier }[]>(() => [
  { label: t('providers.tierBasic'), value: 'basic' },
  { label: t('providers.tierIntermediate'), value: 'intermediate' },
  { label: t('providers.tierAdvanced'), value: 'advanced' },
])

const props = defineProps<{
  agent: AgentProfile
  subpanel: AgentSubpanelId
  saving: boolean
  removing: boolean
  failure: string | null
}>()

const emit = defineEmits<{
  back: []
  patch: [
    changes: Partial<{
      avatar: string
      backupMode: AgentBackupMode | null
      fallback: LlmTarget[]
      chatColor: string | null
      extraDirs: string[]
      command: string
      followDefaultLlm: boolean
      notificationMode: AgentNotificationMode | null
    }>,
  ]
  remove: []
  clearFailure: []
}>()

const roster = useRoster()
const navigation = useNavigation()
const projects = useProjects()
const learning = useLearningSuggestions()
const artifacts = useArtifacts()
const executionMode = useExecutionMode()

const dialogRef = ref<HTMLElement>()
const closeButtonRef = ref<{ $el: HTMLElement } | null>(null)
const titleId = useId()
const avatarLabelId = useId()

const newDir = ref('')
const newBackupCli = ref(roster.presets[0]?.id ?? '')
const newBackupTier = ref<ModelTier>('intermediate')
const commandDraft = ref(props.agent.command)
const copiedExport = ref(false)

watch(
  () => props.agent.command,
  (val) => {
    commandDraft.value = val
  },
)

onMounted(() => {
  void nextTick(() => {
    closeButtonRef.value?.$el.focus()
  })
})

const avatarOwners = computed<Record<string, string>>(() =>
  Object.fromEntries(
    roster.agents.filter((a) => a.id !== props.agent.id).map((a) => [a.avatar, a.name]),
  ),
)

const avatarModel = computed<string>({
  get: () => props.agent.avatar,
  set: (next) => {
    if (!props.agent.builtin && next !== props.agent.avatar) {
      emit('patch', { avatar: next })
    }
  },
})

const currentPreset = computed(() => roster.presets.find((p) => p.id === props.agent.cli))
const providerOptions = computed(() =>
  roster.presets.map((p) => ({ label: p.label, value: p.id })),
)

const currentTransportLabel = computed(() => {
  const preset = currentPreset.value
  const transport = preset?.toolTransport ?? (preset?.supportsMcp ? 'mcp-native' : 'none')
  if (transport === 'mcp-native') return t('agents.panel.transportMcp')
  if (transport === 'vokia-cli') return t('agents.panel.transportCli')
  return t('agents.panel.transportTextOnly')
})

const currentPermissionLabel = computed(() => {
  const mode = executionMode.modeOf(projects.selected?.id)
  return EXECUTION_MODE_INFO[mode]?.label ?? t('agents.panel.permReadFallback')
})

const exportedProfileJson = computed(() => {
  const payload = {
    name: props.agent.name,
    role: props.agent.role,
    title: props.agent.title ?? null,
    description: props.agent.description ?? null,
    avatar: props.agent.avatar,
    chatColor: props.agent.chatColor ?? null,
    cli: props.agent.cli,
    model: props.agent.model,
    modelTier: props.agent.modelTier ?? null,
    reasoningEffort: props.agent.reasoningEffort ?? null,
    followDefaultLlm: props.agent.followDefaultLlm,
    fallback: props.agent.fallback,
    extraInstructions: props.agent.extraInstructions,
    extraDirs: props.agent.extraDirs ?? [],
    notificationMode: props.agent.notificationMode ?? 'default',
    backupMode: props.agent.backupMode ?? 'global',
  }
  return JSON.stringify(payload, null, 2)
})

function addExtraDir(): void {
  const trimmed = newDir.value.trim()
  if (!trimmed) return
  const current = props.agent.extraDirs ?? []
  if (current.includes(trimmed)) {
    newDir.value = ''
    return
  }
  emit('patch', { extraDirs: [...current, trimmed] })
  newDir.value = ''
}

function removeExtraDir(index: number): void {
  const next = [...(props.agent.extraDirs ?? [])]
  next.splice(index, 1)
  emit('patch', { extraDirs: next })
}

function addBackupTarget(): void {
  if (!newBackupCli.value) return
  const targetPreset = roster.presets.find((p) => p.id === newBackupCli.value)
  const targetModel =
    targetPreset?.tiers?.[newBackupTier.value]?.trim() || targetPreset?.defaultModel || ''
  const next: LlmTarget[] = [
    ...props.agent.fallback,
    { cli: newBackupCli.value, modelTier: newBackupTier.value, model: targetModel },
  ]
  emit('patch', { fallback: next })
}

function removeBackupTarget(index: number): void {
  const next = [...props.agent.fallback]
  next.splice(index, 1)
  emit('patch', { fallback: next })
}

function moveBackupTarget(index: number, delta: -1 | 1): void {
  const target = index + delta
  if (target < 0 || target >= props.agent.fallback.length) return
  const next = [...props.agent.fallback]
  const [item] = next.splice(index, 1)
  next.splice(target, 0, item)
  emit('patch', { fallback: next })
}

function saveCommand(): void {
  const trimmed = commandDraft.value.trim()
  if (!trimmed || trimmed === props.agent.command) return
  emit('patch', { command: trimmed })
}

function restoreDefaultCommand(): void {
  const def = currentPreset.value?.defaultCommand
  if (!def) return
  commandDraft.value = def
  if (def !== props.agent.command) {
    emit('patch', { command: def })
  }
}

async function copyExportJson(): Promise<void> {
  try {
    await navigator.clipboard.writeText(exportedProfileJson.value)
    copiedExport.value = true
    setTimeout(() => {
      copiedExport.value = false
    }, 2000)
  } catch {
    // clipboard unavailable
  }
}

function downloadExportJson(): void {
  const blob = new Blob([exportedProfileJson.value], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = `${props.agent.id}-agent.json`
  link.click()
  URL.revokeObjectURL(url)
}
</script>

<template>
  <Teleport to="body">
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
      @click.self="emit('back')"
    >
      <section
        ref="dialogRef"
        data-testid="agent-subpanel-dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        class="flex max-h-[82vh] w-[560px] max-w-full flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper focus:outline-none"
        @keydown.esc.stop="emit('back')"
        @keydown.tab="trapFocus($event, dialogRef)"
      >
        <header class="flex shrink-0 items-center justify-between gap-3 border-b border-line px-4 py-3">
          <div class="flex min-w-0 items-center gap-2">
            <h2 :id="titleId" class="truncate text-control font-bold text-ink">
              {{ SUBPANEL_TITLES[subpanel] }}
            </h2>
            <span class="truncate text-caption text-muted">· {{ agent.name }}</span>
          </div>
          <UiCloseButton ref="closeButtonRef" data-testid="agent-subpanel-close" @press="emit('back')" />
        </header>

        <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-5">
          <UiNotice v-if="failure !== null" :text="failure" @close="emit('clearFailure')" />

    <!-- Avatar -->
    <div v-if="subpanel === 'avatar'" class="flex flex-col gap-3">
      <p v-if="agent.builtin" class="text-caption text-muted">{{ BUILTIN_TEXT }}</p>
      <div v-else class="flex flex-col gap-2">
        <span :id="avatarLabelId" class="text-label font-medium text-muted">{{ t('agents.subpanel.choosePortrait') }}</span>
        <AvatarPicker v-model="avatarModel" :label-id="avatarLabelId" :unavailable="avatarOwners" />
      </div>
    </div>

    <!-- Modelos de reserva -->
    <div v-else-if="subpanel === 'backup'" class="flex flex-col gap-4">
      <div class="flex flex-col gap-1.5">
        <span class="text-label font-medium text-muted">{{ t('agents.subpanel.failoverPolicy') }}</span>
        <UiSegmented
          :label="t('agents.subpanel.failoverPolicy')"
          :model-value="agent.backupMode ?? 'global'"
          :options="BACKUP_MODE_OPTIONS"
          :disabled="saving"
          @update:model-value="emit('patch', { backupMode: $event as AgentBackupMode })"
        />
      </div>

      <div class="flex flex-col gap-2">
        <span class="text-label font-medium text-muted">{{ t('agents.subpanel.backupOrder') }}</span>
        <p v-if="agent.fallback.length === 0" class="text-caption text-muted">
          {{ t('agents.subpanel.noBackupModels') }}
        </p>
        <ul v-else class="flex flex-col gap-1.5">
          <li
            v-for="(item, index) in agent.fallback"
            :key="`${item.cli}-${index}`"
            class="flex items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-caption"
          >
            <span class="truncate font-medium text-ink">
              {{ index + 1 }}. {{ item.cli }} · {{ item.model || item.modelTier || t('agents.subpanel.defaultModelFallback') }}
            </span>
            <span class="flex items-center gap-1">
              <button
                type="button"
                class="cursor-pointer rounded-sm px-1.5 py-0.5 text-small text-muted hover:bg-surface hover:text-ink disabled:cursor-not-allowed disabled:opacity-40"
                :class="INK_FOCUS_CLASSES"
                :disabled="index === 0 || saving || agent.builtin"
                :aria-label="t('agents.subpanel.moveUp')"
                @click="moveBackupTarget(index, -1)"
              >
                &uarr;
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-sm px-1.5 py-0.5 text-small text-muted hover:bg-surface hover:text-ink disabled:cursor-not-allowed disabled:opacity-40"
                :class="INK_FOCUS_CLASSES"
                :disabled="index === agent.fallback.length - 1 || saving || agent.builtin"
                :aria-label="t('agents.subpanel.moveDown')"
                @click="moveBackupTarget(index, 1)"
              >
                &darr;
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-sm px-1.5 py-0.5 text-small text-danger hover:bg-surface disabled:cursor-not-allowed disabled:opacity-40"
                :class="INK_FOCUS_CLASSES"
                :disabled="saving || agent.builtin"
                :aria-label="t('agents.subpanel.removeBackup')"
                @click="removeBackupTarget(index)"
              >
                &times;
              </button>
            </span>
          </li>
        </ul>

        <div v-if="!agent.builtin" class="flex flex-wrap items-end gap-2 pt-1">
          <label class="flex min-w-28 flex-1 flex-col gap-1">
            <span class="text-small text-muted">{{ t('agents.subpanel.providerLabel') }}</span>
            <UiSelect v-model="newBackupCli" :options="providerOptions" :label="t('agents.subpanel.providerReserveAria')" />
          </label>
          <label class="flex min-w-28 flex-1 flex-col gap-1">
            <span class="text-small text-muted">{{ t('agents.subpanel.tierLabel') }}</span>
            <UiSelect v-model="newBackupTier" :options="TIER_OPTIONS" :label="t('agents.subpanel.tierReserveAria')" />
          </label>
          <UiButton variant="quiet" size="sm" :disabled="saving" @press="addBackupTarget()">
            {{ t('common.add') }}
          </UiButton>
        </div>
      </div>
    </div>

    <!-- Cor do chat -->
    <div v-else-if="subpanel === 'chatColor'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.chatColorHint') }}
      </p>
      <div class="grid grid-cols-2 gap-2">
        <button
          type="button"
          class="flex cursor-pointer items-center gap-2.5 rounded-md border px-3 py-2 text-left text-caption"
          :class="[
            INK_FOCUS_CLASSES,
            !agent.chatColor ? 'border-accent bg-accent-soft font-semibold text-ink' : 'border-line bg-surface hover:bg-surface-2 text-ink',
          ]"
          :disabled="agent.builtin || saving"
          @click="emit('patch', { chatColor: null })"
        >
          <span class="size-3.5 rounded-full border border-line bg-surface-2" aria-hidden="true" />
          <span>{{ t('common.none') }}</span>
        </button>
        <button
          v-for="color in AGENT_CHAT_COLORS"
          :key="color.id"
          type="button"
          class="flex cursor-pointer items-center gap-2.5 rounded-md border px-3 py-2 text-left text-caption"
          :class="[
            INK_FOCUS_CLASSES,
            findChatColor(agent.chatColor)?.id === color.id
              ? 'border-accent bg-accent-soft font-semibold text-ink'
              : 'border-line bg-surface hover:bg-surface-2 text-ink',
          ]"
          :disabled="agent.builtin || saving"
          @click="emit('patch', { chatColor: color.id })"
        >
          <span class="size-3.5 shrink-0 rounded-full border border-project-line" :class="color.swatchClass" aria-hidden="true" />
          <span class="truncate">{{ color.label }}</span>
        </button>
      </div>
    </div>

    <!-- Instruções -->
    <div v-else-if="subpanel === 'instructions'" class="flex flex-col gap-3">
      <div class="rounded-md border border-line bg-surface-2 px-3 py-2 text-caption text-muted">
        {{ t('agents.subpanel.currentRole') }} <strong class="font-semibold text-ink">{{ agent.role }}</strong>
      </div>
      <AgentInstructions :key="agent.id" :agent="agent" />
    </div>

    <!-- Memórias -->
    <div v-else-if="subpanel === 'memories'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.memoriesSummary', { memories: learning.memories.length, pending: learning.pendingMemoryCount }) }}
      </p>
      <ul v-if="learning.memories.length > 0" class="flex max-h-56 flex-col gap-1.5 overflow-y-auto">
        <li
          v-for="mem in learning.memories.slice(0, 8)"
          :key="mem.id"
          class="rounded-md border border-line bg-surface-2 px-3 py-2 text-caption text-ink"
        >
          <p class="font-medium">{{ mem.fact }}</p>
          <p v-if="mem.source" class="mt-0.5 truncate text-small text-muted">{{ mem.source }}</p>
        </li>
      </ul>
      <div class="flex justify-end">
        <UiButton variant="quiet" size="sm" @press="navigation.goTo('memoria')">
          {{ t('agents.subpanel.openMemory') }}
        </UiButton>
      </div>
    </div>

    <!-- Habilidades -->
    <div v-else-if="subpanel === 'skills'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.skillsHint') }}
      </p>
      <div class="flex justify-end">
        <UiButton variant="quiet" size="sm" @press="navigation.goTo('skills')">
          {{ t('agents.subpanel.openSkills') }}
        </UiButton>
      </div>
    </div>

    <!-- Arquivos -->
    <div v-else-if="subpanel === 'files'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.filesHint') }}
      </p>
    </div>

    <!-- Artefatos -->
    <div v-else-if="subpanel === 'artifacts'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.artifactsSummary', { count: artifacts.documents.length }) }}
      </p>
      <ul v-if="artifacts.documents.length > 0" class="flex max-h-56 flex-col gap-1.5 overflow-y-auto">
        <li
          v-for="doc in artifacts.documents.slice(0, 8)"
          :key="doc.id"
          class="flex items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-caption"
        >
          <span class="truncate font-medium text-ink">{{ doc.title }}</span>
          <span class="shrink-0 text-small text-muted">{{ doc.kind }}</span>
        </li>
      </ul>
      <div class="flex justify-end">
        <UiButton variant="quiet" size="sm" @press="navigation.goTo('canvas')">
          {{ t('agents.subpanel.openArtifacts') }}
        </UiButton>
      </div>
    </div>

    <!-- Rotinas -->
    <div v-else-if="subpanel === 'routines'" class="flex flex-col gap-3">
      <div class="rounded-md border border-line bg-surface-2 px-3.5 py-3 text-caption text-muted">
        <p class="font-medium text-ink">{{ t('agents.subpanel.routinesZero') }}</p>
        <p class="mt-1">
          {{ t('agents.subpanel.routinesHint') }}
        </p>
      </div>
    </div>

    <!-- Apps / MCP -->
    <div v-else-if="subpanel === 'mcp'" class="flex flex-col gap-3">
      <div class="rounded-md border border-line bg-surface-2 px-3.5 py-3 text-caption">
        <p class="font-medium text-ink">{{ t('agents.subpanel.activeTransport', { transport: currentTransportLabel }) }}</p>
        <p class="mt-1 text-muted">
          {{ t('agents.subpanel.mcpHint', { provider: currentPreset?.label ?? agent.cli }) }}
        </p>
      </div>
    </div>

    <!-- Exportar / Compartilhar -->
    <div v-else-if="subpanel === 'export'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.exportHint') }}
      </p>
      <pre class="max-h-56 overflow-auto rounded-md border border-line bg-surface-2 p-3 font-mono text-small text-ink">{{ exportedProfileJson }}</pre>
      <div class="flex justify-end gap-2">
        <UiButton variant="quiet" size="sm" @press="copyExportJson()">
          {{ copiedExport ? t('agents.subpanel.copied') : t('agents.subpanel.copyJson') }}
        </UiButton>
        <UiButton variant="primary" size="sm" @press="downloadExportJson()">
          {{ t('agents.subpanel.downloadJson') }}
        </UiButton>
      </div>
    </div>

    <!-- Permissões -->
    <div v-else-if="subpanel === 'permissions'" class="flex flex-col gap-3">
      <div class="rounded-md border border-line bg-surface-2 px-3.5 py-3 text-caption">
        <p class="font-medium text-ink">{{ t('agents.subpanel.projectMode', { mode: currentPermissionLabel }) }}</p>
        <p class="mt-1 text-muted">
          {{ t('agents.subpanel.permissionsHint') }}
        </p>
      </div>
      <div class="flex justify-end">
        <UiButton variant="quiet" size="sm" @press="navigation.openSettingsSection(t('settings.sectionNames.permissions'))">
          {{ t('agents.subpanel.configurePermissions') }}
        </UiButton>
      </div>
    </div>

    <!-- Pastas -->
    <div v-else-if="subpanel === 'folders'" class="flex flex-col gap-3">
      <p class="text-caption text-muted">
        {{ t('agents.subpanel.foldersHint', { flag: '--add-dir' }) }}
      </p>
      <ul v-if="(agent.extraDirs ?? []).length > 0" class="flex flex-col gap-1.5">
        <li
          v-for="(dir, index) in agent.extraDirs"
          :key="`${dir}-${index}`"
          class="flex items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-caption"
        >
          <span class="truncate font-mono text-ink">{{ dir }}</span>
          <button
            type="button"
            class="cursor-pointer rounded-sm px-1.5 py-0.5 text-small text-danger hover:bg-surface disabled:cursor-not-allowed disabled:opacity-40"
            :class="INK_FOCUS_CLASSES"
            :disabled="saving || agent.builtin"
            :aria-label="t('agents.subpanel.removeFolder')"
            @click="removeExtraDir(index)"
          >
            &times;
          </button>
        </li>
      </ul>
      <p v-else class="text-caption text-muted">{{ t('agents.subpanel.noExtraFolders') }}</p>

      <div v-if="!agent.builtin" class="flex items-end gap-2">
        <UiField
          v-model="newDir"
          class="min-w-0 flex-1"
          :label="t('agents.subpanel.addDirectory')"
          :placeholder="t('agents.subpanel.addDirectoryPlaceholder')"
          @keydown.enter.prevent="addExtraDir()"
        />
        <UiButton variant="quiet" size="sm" :disabled="saving || !newDir.trim()" @press="addExtraDir()">
          {{ t('common.add') }}
        </UiButton>
      </div>
    </div>

    <!-- Avançado -->
    <div v-else-if="subpanel === 'advanced'" class="flex flex-col gap-4">
      <div class="flex items-center justify-between gap-3 rounded-md border border-line bg-surface-2 px-3.5 py-2.5">
        <div class="min-w-0">
          <p class="text-control font-medium text-ink">{{ t('agents.subpanel.followGlobalLlm') }}</p>
          <p class="text-small text-muted">{{ t('agents.subpanel.followGlobalLlmHint') }}</p>
        </div>
        <UiSwitch
          :label="t('agents.subpanel.followGlobalLlm')"
          :model-value="agent.followDefaultLlm"
          :disabled="saving || agent.builtin"
          @update:model-value="emit('patch', { followDefaultLlm: $event })"
        />
      </div>

      <div class="flex flex-col gap-1.5">
        <div class="flex items-center justify-between gap-2">
          <span class="text-label font-medium text-muted">{{ COMMAND_LABEL }}</span>
          <button
            v-if="!agent.builtin && currentPreset?.defaultCommand"
            type="button"
            class="cursor-pointer text-caption text-accent hover:underline"
            :class="INK_FOCUS_CLASSES"
            @click="restoreDefaultCommand()"
          >
            {{ RESTORE_DEFAULT_LABEL }}
          </button>
        </div>
        <div class="flex items-end gap-2">
          <UiField
            v-model="commandDraft"
            class="min-w-0 flex-1"
            :label="COMMAND_LABEL"
            :disabled="agent.builtin || saving"
          />
          <UiButton
            v-if="!agent.builtin"
            variant="quiet"
            size="sm"
            :disabled="saving || !commandDraft.trim() || commandDraft.trim() === agent.command"
            @press="saveCommand()"
          >
            {{ t('common.save') }}
          </UiButton>
        </div>
      </div>

      <div class="rounded-md border border-line bg-surface-2 px-3.5 py-2.5 text-caption text-muted">
        <p class="font-medium text-ink">{{ t('agents.subpanel.queueOrSteerTitle') }}</p>
        <p class="mt-1">
          {{ t('agents.subpanel.queueOrSteerHint') }}
        </p>
      </div>

      <div v-if="!agent.builtin" class="mt-2 flex items-center justify-between border-t border-line pt-4">
        <span class="text-caption text-muted">{{ t('agents.subpanel.dangerZone') }}</span>
        <UiConfirm
          :label="DELETE_LABEL"
          :message="DELETE_AGENT_MESSAGE"
          :confirm-label="DELETE_AGENT_CONFIRM_LABEL"
          :busy="removing"
          @confirm="emit('remove')"
        />
      </div>
    </div>

    <!-- Me notificar -->
    <div v-else-if="subpanel === 'notifications'" class="flex flex-col gap-3">
      <div class="flex flex-col gap-1.5">
        <button
          v-for="opt in NOTIFICATION_MODE_OPTIONS"
          :key="opt.value"
          type="button"
          class="flex cursor-pointer flex-col gap-0.5 rounded-md border px-3.5 py-2.5 text-left"
          :class="[
            INK_FOCUS_CLASSES,
            (agent.notificationMode ?? 'default') === opt.value
              ? 'border-accent bg-accent-soft'
              : 'border-line bg-surface hover:bg-surface-2',
          ]"
          :disabled="saving || agent.builtin"
          @click="emit('patch', { notificationMode: opt.value })"
        >
          <span class="text-control font-medium text-ink">{{ opt.label }}</span>
          <span class="text-small text-muted">{{ opt.hint }}</span>
        </button>
      </div>
      <p class="text-caption text-muted">{{ NOTIFICATION_NOTE }}</p>
    </div>
        </div>
      </section>
    </div>
  </Teleport>
</template>
