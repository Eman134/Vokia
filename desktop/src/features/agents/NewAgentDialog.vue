<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiCombobox from '../../ui/UiCombobox.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { trapFocus } from '../backlog/dialogFocus'
import {
  AVATAR_PROFILES,
  renderAvatarArt,
  resolveAvatarProfile,
} from '../identities/avatarProfiles'
import { useAvatarProfiles } from '../identities/useAvatarProfiles'
import AvatarPicker from '../identities/AvatarPicker.vue'
import ProviderModelPickerModal, {
  type ModelSelectionPayload,
} from '../providers/ProviderModelPickerModal.vue'
import { EFFORT_LABELS, normalizeReasoningEffort } from '../providers/providerModelCatalog'
import { useProviders } from '../providers/useProviders'
import type { AgentDraft, AgentProfile, LlmTarget, ModelTier, ReasoningEffort } from '../team/teamApi'
import { useRoster } from '../team/useRoster'
import {
  AVATAR_LABEL,
  CANCEL_LABEL,
  CREATE_LABEL,
  DEFAULT_PROVIDER_LABEL,
  DIALOG_TITLE,
  EDIT_TITLE,
  EFFORT_LEVEL_LABEL,
  EFFORT_LEVEL_OPTIONS,
  FALLBACK_PROVIDER_LABEL,
  MODEL_LABEL,
  NAME_LABEL,
  NO_ROLES_HINT,
  ROLE_LABEL,
  SAVE_LABEL,
} from './agentFormCopy'
import { COMMAND_LABEL, RESTORE_DEFAULT_LABEL } from './agentesCopy'
import { useRoles } from './useRoles'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const props = defineProps<{ agent?: AgentProfile }>()
const emit = defineEmits<{ saved: [profile: AgentProfile]; close: [] }>()

const { t } = useI18n()
const roster = useRoster()
const roles = useRoles()
const providersStore = useProviders()
const avatarProfilesStore = useAvatarProfiles()
const titleId = useId()
const dialog = ref<HTMLElement>()
const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null

const usedAvatars = new Set(roster.agents.map((agent) => agent.avatar))
// O próprio agente em edição mantém o avatar dele; os demais aparecem como em uso.
const avatarOwners = computed<Record<string, string>>(() =>
  Object.fromEntries(
    roster.agents.filter((agent) => agent.id !== props.agent?.id).map((agent) => [agent.avatar, agent.name]),
  ),
)

const name = ref(props.agent?.name ?? '')
const role = ref(props.agent?.role ?? '')
const title = ref(props.agent?.title ?? '')
const description = ref(props.agent?.description ?? '')
const avatar = ref(
  props.agent?.avatar ?? (AVATAR_PROFILES.find((profile) => !usedAvatars.has(profile.id)) ?? AVATAR_PROFILES[0]).id,
)
const isBuiltin = computed(() => props.agent?.builtin ?? false)
const followDefaultLlm = ref(props.agent?.followDefaultLlm ?? true)
const cli = ref(props.agent?.cli ?? '')
const preset = computed(() => roster.presets.find((candidate) => candidate.id === cli.value))
const modelMode = ref<'tier' | 'custom'>(
  props.agent && props.agent.modelTier == null ? 'custom' : 'tier',
)
const modelTier = ref<ModelTier>(props.agent?.modelTier ?? 'intermediate')
const model = ref(props.agent?.model ?? '')
const reasoningEffort = ref<ReasoningEffort | null>(
  normalizeReasoningEffort(props.agent?.reasoningEffort),
)
const modelPickerOpen = ref(false)
const fallbackSectionRef = ref<HTMLElement>()
const command = ref(props.agent?.command ?? '')
const fallbackCli = ref(props.agent?.fallback[0]?.cli ?? '')
const fallbackTier = ref<ModelTier>(props.agent?.fallback[0]?.modelTier ?? 'intermediate')
const commandId = `${titleId}-command`
const submitting = ref(false)
const failure = ref<string | null>(null)
const discoverError = ref<string | null>(null)
const discoveredModels = ref<string[]>([])

const MODEL_MODE_OPTIONS = computed(() => [
  { label: t('providers.modeByTier'), value: 'tier' },
  { label: t('providers.modeSpecificModel'), value: 'custom' },
])

const discoveringModels = computed(() => Boolean(providersStore.discovering[cli.value]))

const resolvedTierModel = computed(() => {
  const tierModel = preset.value?.tiers?.[modelTier.value]?.trim()
  if (tierModel) return tierModel
  return preset.value?.defaultModel ?? ''
})

const effectiveModel = computed(() =>
  modelMode.value === 'tier' ? resolvedTierModel.value : model.value.trim(),
)

const commandError = computed(() => {
  if (!failure.value) return undefined
  const text = failure.value.toLowerCase()
  if (text.includes('comando') || text.includes('flag')) {
    return failure.value
  }
  return undefined
})

watch(command, () => {
  if (commandError.value) {
    failure.value = null
  }
})

const roleOptions = computed(() => {
  const options = roles.roles.map((candidate) => ({ label: candidate.name, value: candidate.name }))
  // Papel de agente antigo que ainda não está no cadastro continua visível para não ser perdido ao salvar.
  if (role.value !== '' && !options.some((option) => option.value === role.value)) {
    options.push({ label: role.value, value: role.value })
  }
  return options
})
const cliOptions = computed(() => {
  const candidates = isBuiltin.value
    ? roster.presets.filter((candidate) => (candidate.toolTransport ?? (candidate.supportsMcp ? 'mcp-native' : 'none')) !== 'none')
    : roster.presets
  return candidates.map((candidate) => ({ label: candidate.label, value: candidate.id }))
})
const allowedPickerProviderIds = computed(() =>
  isBuiltin.value ? cliOptions.value.map((option) => option.value) : null,
)
const selectedProviderSupportsPerCommandPermissions = computed(
  () => (preset.value?.toolTransport ?? (preset.value?.supportsMcp ? 'mcp-native' : 'none')) === 'mcp-native',
)
const activeEffortSpec = computed(() => {
  const fromStore = providersStore.providers.find((p) => p.id === cli.value)?.effort
  return fromStore ?? preset.value?.effort ?? null
})
const supportedEffortsForCurrentModel = computed<ReasoningEffort[]>(() => {
  const spec = activeEffortSpec.value
  if (!spec) return []
  const target = effectiveModel.value.toLowerCase()
  for (const rule of spec.modelRules ?? []) {
    const pat = rule.pattern.trim().toLowerCase()
    if (pat && target.includes(pat)) {
      return rule.levels
        .map((lvl) => normalizeReasoningEffort(lvl))
        .filter((lvl): lvl is ReasoningEffort => lvl !== null)
    }
  }
  if (!spec.applyToAllModels) return []
  return spec.levels
    .map((lvl) => normalizeReasoningEffort(lvl))
    .filter((lvl): lvl is ReasoningEffort => lvl !== null)
})
const effortSegmentedOptions = computed(() =>
  supportedEffortsForCurrentModel.value.map((value) => ({
    label: EFFORT_LABELS[value],
    value,
  })),
)
const currentReasoningEffortValue = computed<string>({
  get: () => {
    const current = reasoningEffort.value
    const supported = supportedEffortsForCurrentModel.value
    if (current && supported.includes(current)) return current
    const def = normalizeReasoningEffort(activeEffortSpec.value?.defaultLevel)
    if (def && supported.includes(def)) return def
    return supported[0] ?? ''
  },
  set: (val) => {
    reasoningEffort.value = normalizeReasoningEffort(val)
  },
})
const fallbackCliOptions = computed(() => {
  const compatible = isBuiltin.value
    ? roster.presets.filter((candidate) => (candidate.toolTransport ?? (candidate.supportsMcp ? 'mcp-native' : 'none')) !== 'none')
    : roster.presets
  return [
    { label: t('agents.form.useGlobalFallback'), value: '' },
    ...compatible.map((candidate) => ({ label: candidate.label, value: candidate.id })),
  ]
})
const modelOptions = computed(() => {
  const base = preset.value?.models ?? []
  const merged = new Set([...base, ...discoveredModels.value])
  return Array.from(merged)
})

const selectedAvatarProfile = computed(() =>
  resolveAvatarProfile(avatar.value, avatarProfilesStore.profiles),
)
const headerAvatarArt = computed(() => renderAvatarArt(selectedAvatarProfile.value))
const headerDisplayName = computed(
  () => name.value.trim() || (props.agent ? EDIT_TITLE : DIALOG_TITLE),
)
const headerSubtitle = computed(() => {
  const parts = [title.value.trim(), role.value.trim()].filter(Boolean)
  return parts.length > 0 ? parts.join(' · ') : t('agents.form.newAgentSubtitle')
})

const canSave = computed(() => {
  if (submitting.value) return false
  if (props.agent?.builtin) {
    return followDefaultLlm.value || (cli.value !== '' && effectiveModel.value !== '')
  }
  if (name.value.trim() === '' || role.value === '') return false
  if (followDefaultLlm.value) return true
  return cli.value !== '' && effectiveModel.value !== ''
})

let skipCliReset = false

watch(cli, () => {
  discoveredModels.value = []
  discoverError.value = null
  if (skipCliReset) {
    skipCliReset = false
    return
  }
  model.value = preset.value?.defaultModel ?? ''
  command.value = ''
  reasoningEffort.value = null
})

function handlePickerSelect(payload: ModelSelectionPayload): void {
  const changedCli = payload.cli !== cli.value
  if (changedCli) {
    skipCliReset = true
    cli.value = payload.cli
    command.value = ''
  }
  modelMode.value = 'custom'
  model.value = payload.model
  reasoningEffort.value = payload.reasoningEffort
  modelPickerOpen.value = false
}

function handlePickerOpenBackup(): void {
  modelPickerOpen.value = false
  void nextTick(() => {
    fallbackSectionRef.value?.scrollIntoView({ behavior: 'smooth', block: 'nearest' })
  })
}

async function refreshModels(): Promise<void> {
  if (!cli.value || discoveringModels.value) return
  discoverError.value = null
  try {
    const result = await providersStore.discover(cli.value)
    discoveredModels.value = result.models
    if (result.warning) {
      discoverError.value = result.warning
    }
  } catch (err) {
    discoverError.value = String(err)
  }
}

function restoreDefaultCommand(): void {
  command.value = ''
  failure.value = null
}

function focusName(): void {
  dialog.value?.querySelector('input')?.focus()
}

async function dismissFailure(): Promise<void> {
  failure.value = null
  await nextTick()
  focusName()
}

function close(): void {
  if (submitting.value) return
  previousFocus?.focus()
  emit('close')
}

function buildFallbackList(): LlmTarget[] {
  if (!fallbackCli.value) return []
  const targetPreset = roster.presets.find((candidate) => candidate.id === fallbackCli.value)
  const targetModel =
    targetPreset?.tiers?.[fallbackTier.value]?.trim() || targetPreset?.defaultModel || ''
  return [
    {
      cli: fallbackCli.value,
      modelTier: fallbackTier.value,
      model: targetModel,
    },
  ]
}

async function submit(): Promise<void> {
  if (!canSave.value) return
  submitting.value = true
  failure.value = null
  const fallback = buildFallbackList()
  try {
    let profile: AgentProfile
    const effectiveEffort =
      supportedEffortsForCurrentModel.value.length > 0 ? reasoningEffort.value : null
    if (props.agent?.builtin) {
      profile = await roster.updateBuiltin(props.agent.id, {
        cli: cli.value,
        modelTier: modelMode.value === 'tier' ? modelTier.value : null,
        model: effectiveModel.value,
        reasoningEffort: effectiveEffort,
        fallback,
        followDefaultLlm: followDefaultLlm.value,
      })
    } else {
      const draft: AgentDraft = {
        name: name.value,
        role: role.value,
        avatar: avatar.value,
        cli: cli.value,
        model: effectiveModel.value,
        modelTier: modelMode.value === 'tier' ? modelTier.value : null,
        reasoningEffort: effectiveEffort,
        command: command.value.trim(),
        followDefaultLlm: followDefaultLlm.value,
        fallback,
        title: title.value.trim() || null,
        description: description.value.trim() || null,
        chatColor: props.agent?.chatColor ?? null,
        extraDirs: props.agent?.extraDirs ?? [],
        notificationMode: props.agent?.notificationMode ?? null,
        backupMode: props.agent?.backupMode ?? null,
      }
      profile = props.agent ? await roster.update(props.agent.id, draft) : await roster.create(draft)
    }
    submitting.value = false
    previousFocus?.focus()
    emit('saved', profile)
    emit('close')
  } catch (error) {
    failure.value = String(error)
    submitting.value = false
    await nextTick()
    focusName()
  }
}

onMounted(focusName)
</script>

<template>
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @click.self="close()">
    <section
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      class="relative flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-lg border border-line bg-surface shadow-paper"
      @keydown.esc.stop="close()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <header class="flex shrink-0 items-center gap-3.5 border-b border-line px-6 py-4 pr-12">
        <div class="grid size-11 shrink-0 place-items-center rounded-lg border border-line bg-canvas">
          <svg width="36" height="36" viewBox="0 0 64 64" aria-hidden="true">
            <g v-html="headerAvatarArt" />
          </svg>
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <h2 :id="titleId" class="truncate text-control font-bold text-ink">
              {{ headerDisplayName }}
            </h2>
            <span class="shrink-0 rounded-sm border border-line bg-canvas px-1.5 py-0.5 text-tiny font-medium text-muted">
              {{ agent ? EDIT_TITLE : DIALOG_TITLE }}
            </span>
          </div>
          <p class="truncate text-caption text-muted">{{ headerSubtitle }}</p>
        </div>
        <UiCloseButton class="absolute right-3.5 top-3.5 z-10" @press="close()" />
      </header>

      <div class="flex-1 overflow-y-auto px-6 py-5">
        <fieldset :disabled="submitting" class="m-0 flex min-w-0 flex-col gap-5 border-0 p-0">
          <section class="flex flex-col gap-3.5 rounded-md border border-line bg-canvas/40 p-4">
            <h3 class="text-label font-semibold uppercase tracking-wide text-muted">
              {{ t('agents.form.identitySection') }}
            </h3>

            <p v-if="isBuiltin" class="text-caption text-muted">
              {{ t('agents.form.builtinIdentityHint') }}
            </p>

            <template v-else>
              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2" @keydown.enter.prevent="submit()">
                <UiField v-model="name" :label="NAME_LABEL" />
                <label class="flex flex-col gap-1.5">
                  <span class="text-label font-medium text-muted">{{ ROLE_LABEL }}</span>
                  <UiSelect
                    v-model="role"
                    :options="roleOptions"
                    :label="ROLE_LABEL"
                    :placeholder="t('agents.form.rolePlaceholder')"
                  />
                </label>
              </div>
              <p v-if="roleOptions.length === 0" class="text-caption text-muted">{{ NO_ROLES_HINT }}</p>

              <div @keydown.enter.prevent="submit()">
                <UiField
                  v-model="title"
                  :label="t('agents.form.titleLabel')"
                  :placeholder="t('agents.titlePlaceholder')"
                />
              </div>

              <label class="flex flex-col gap-1.5">
                <span class="flex items-center justify-between gap-2">
                  <span class="text-label font-medium text-muted">{{ t('agents.form.descriptionLabel') }}</span>
                  <span class="text-tiny tabular-nums text-faint">{{ description.length }}/500</span>
                </span>
                <textarea
                  v-model="description"
                  rows="2"
                  maxlength="500"
                  :placeholder="t('agents.descriptionPlaceholder')"
                  :class="`w-full min-w-0 resize-y rounded-md border border-line bg-surface px-3 py-2 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`"
                />
              </label>

              <div class="flex flex-col gap-2">
                <div class="flex items-center justify-between gap-2">
                  <span :id="`${titleId}-avatar`" class="text-label font-medium text-muted">{{ AVATAR_LABEL }}</span>
                  <span class="text-tiny font-medium text-muted">{{ selectedAvatarProfile.nome }}</span>
                </div>
                <AvatarPicker v-model="avatar" :label-id="`${titleId}-avatar`" :unavailable="avatarOwners" />
              </div>
            </template>
          </section>

          <section class="flex flex-col gap-3.5 rounded-md border border-line bg-canvas/40 p-4">
            <h3 class="text-label font-semibold uppercase tracking-wide text-muted">
              {{ t('agents.form.modelSection') }}
            </h3>

            <label class="flex cursor-pointer items-start gap-2.5 rounded-md border border-line bg-surface px-3 py-2.5 text-caption text-ink hover:bg-hover/40">
              <input v-model="followDefaultLlm" type="checkbox" class="mt-0.5 size-4 shrink-0 accent-accent" />
              <span class="flex flex-col gap-0.5">
                <span class="font-medium text-ink">{{ t('agents.form.followGlobalDefault') }}</span>
                <span class="text-small text-muted">{{ t('agents.form.followGlobalHint') }}</span>
              </span>
            </label>

            <template v-if="!followDefaultLlm">
              <div class="flex flex-col gap-1.5">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-label font-medium text-muted">{{ DEFAULT_PROVIDER_LABEL }}</span>
                  <button
                    type="button"
                    data-testid="agent-open-model-picker"
                    :class="`cursor-pointer rounded-sm px-1.5 py-0.5 text-small font-medium text-accent hover:bg-hover ${INK_FOCUS_CLASSES}`"
                    @click="modelPickerOpen = true"
                  >
                    {{ t('agents.form.openCatalog') }}
                  </button>
                </div>
                <UiSelect
                  v-model="cli"
                  data-testid="agent-default-provider"
                  :options="cliOptions"
                  :label="DEFAULT_PROVIDER_LABEL"
                />
                <p
                  v-if="isBuiltin && !selectedProviderSupportsPerCommandPermissions"
                  class="text-small text-muted"
                >
                  {{ t('agents.form.sandboxHint') }}
                </p>
              </div>

              <div class="flex flex-col gap-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <span class="text-label font-medium text-muted">{{ EFFORT_LEVEL_LABEL }}</span>
                  <UiSegmented
                    v-model="modelMode"
                    :options="MODEL_MODE_OPTIONS"
                    :label="EFFORT_LEVEL_LABEL"
                  />
                </div>

                <template v-if="modelMode === 'tier'">
                  <UiSelect
                    v-model="modelTier"
                    data-testid="agent-tier-select"
                    :options="EFFORT_LEVEL_OPTIONS"
                    :label="EFFORT_LEVEL_LABEL"
                  />
                  <p v-if="resolvedTierModel" class="text-small text-muted">
                    {{ t('agents.form.resolvesTo') }} <span class="font-mono text-ink">{{ resolvedTierModel }}</span>
                  </p>
                </template>

                <template v-else>
                  <label class="flex flex-col gap-1.5">
                    <span class="text-label font-medium text-muted">{{ MODEL_LABEL }}</span>
                    <UiCombobox
                      v-model="model"
                      data-testid="agent-model-combobox"
                      :options="modelOptions"
                      :loading="discoveringModels"
                      :show-refresh="true"
                      :refresh-label="t('agents.form.refreshModels')"
                      :placeholder="t('agents.form.modelPlaceholder')"
                      @refresh="refreshModels()"
                    />
                  </label>
                  <p v-if="discoverError" class="text-small text-warn-text">{{ discoverError }}</p>
                </template>

                <div
                  v-if="effortSegmentedOptions.length > 0"
                  data-testid="agent-reasoning-effort"
                  class="flex flex-wrap items-center justify-between gap-2 pt-1"
                >
                  <span class="text-label font-medium text-muted">{{ t('agents.form.reasoningEffort') }}</span>
                  <UiSegmented
                    v-model="currentReasoningEffortValue"
                    :options="effortSegmentedOptions"
                    :label="t('agents.form.reasoningEffort')"
                  />
                </div>
              </div>
            </template>

            <div ref="fallbackSectionRef" class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label class="flex min-w-0 flex-col gap-1.5">
                <span class="text-label font-medium text-muted">{{ FALLBACK_PROVIDER_LABEL }}</span>
                <UiSelect
                  v-model="fallbackCli"
                  data-testid="agent-fallback-provider"
                  :options="fallbackCliOptions"
                  :label="FALLBACK_PROVIDER_LABEL"
                />
              </label>
              <label v-if="fallbackCli !== ''" class="flex min-w-0 flex-col gap-1.5">
                <span class="text-label font-medium text-muted">{{ EFFORT_LEVEL_LABEL }}</span>
                <UiSelect
                  v-model="fallbackTier"
                  :options="EFFORT_LEVEL_OPTIONS"
                  :label="EFFORT_LEVEL_LABEL"
                />
              </label>
            </div>

            <div v-if="!isBuiltin && !followDefaultLlm" class="flex flex-col gap-1.5">
              <div class="flex items-baseline justify-between gap-3">
                <label :for="commandId" class="text-label font-medium text-muted">{{ COMMAND_LABEL }}</label>
                <button
                  type="button"
                  class="cursor-pointer text-caption text-muted hover:text-ink hover:underline disabled:cursor-not-allowed disabled:opacity-50"
                  :disabled="submitting || command === ''"
                  @click="restoreDefaultCommand()"
                >
                  {{ RESTORE_DEFAULT_LABEL }}
                </button>
              </div>
              <input
                :id="commandId"
                v-model="command"
                :placeholder="preset?.defaultCommand ?? ''"
                :disabled="submitting"
                :class="[
                  `h-9 w-full min-w-0 rounded-md border bg-surface px-3 font-mono text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`,
                  commandError ? 'border-danger' : 'border-line',
                ]"
                :aria-invalid="Boolean(commandError)"
                @keydown.enter.prevent="submit()"
              />
              <span v-if="commandError" role="alert" class="text-small text-danger">{{ commandError }}</span>
            </div>
          </section>
        </fieldset>
      </div>

      <footer class="flex shrink-0 flex-col gap-3 border-t border-line px-6 py-4">
        <UiNotice v-if="failure !== null && !commandError" :text="failure" @close="dismissFailure()" />
        <div class="flex justify-end gap-2">
          <UiButton variant="quiet" size="lg" @press="close()">{{ CANCEL_LABEL }}</UiButton>
          <UiButton variant="primary" size="lg" :disabled="!canSave" @press="submit()">
            {{ agent ? SAVE_LABEL : CREATE_LABEL }}
          </UiButton>
        </div>
      </footer>
    </section>

    <ProviderModelPickerModal
      :open="modelPickerOpen"
      :title="t('agents.form.selectModelTitle')"
      :selected-provider-id="cli"
      :selected-model="model"
      :selected-model-tier="modelMode === 'tier' ? modelTier : null"
      :selected-effort="reasoningEffort"
      :allowed-provider-ids="allowedPickerProviderIds"
      :show-backup-shortcut="true"
      @close="modelPickerOpen = false"
      @select="handlePickerSelect"
      @open-backup="handlePickerOpenBackup()"
    />
  </div>
</template>
