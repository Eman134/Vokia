<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { trapFocus } from '../backlog/dialogFocus'
import { renderAvatarArt, resolveAvatarProfile } from '../identities/avatarProfiles'
import { useAvatarProfiles } from '../identities/useAvatarProfiles'
import ProviderModelPickerModal, { type ModelSelectionPayload } from '../providers/ProviderModelPickerModal.vue'
import { normalizeReasoningEffort } from '../providers/providerModelCatalog'
import type { AgentProfile } from '../team/teamApi'
import { CANCEL_LABEL, CREATE_LABEL, DIALOG_TITLE, EDIT_TITLE, EFFORT_LEVEL_OPTIONS, SAVE_LABEL } from './agentFormCopy'
import AgentCommandField from './form/AgentCommandField.vue'
import AgentFallbackFields from './form/AgentFallbackFields.vue'
import AgentIdentitySection from './form/AgentIdentitySection.vue'
import AgentModelFields from './form/AgentModelFields.vue'
import { LABEL_CLASSES, SECTION_CLASSES, SECTION_TITLE_CLASSES } from './form/formClasses'
import { useAgentForm } from './form/useAgentForm'

const props = defineProps<{ agent?: AgentProfile }>()
const emit = defineEmits<{ saved: [profile: AgentProfile]; close: [] }>()

const { t } = useI18n()
const avatarProfiles = useAvatarProfiles()
const titleId = useId()
const dialog = ref<HTMLElement>()
const fallbackFields = ref<InstanceType<typeof AgentFallbackFields>>()
const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
const form = useAgentForm(props.agent)
const choice = form.choice

const avatarProfile = computed(() => resolveAvatarProfile(form.avatar.value, avatarProfiles.profiles))
const headerArt = computed(() => renderAvatarArt(avatarProfile.value))
const modeTitle = computed(() => (props.agent ? EDIT_TITLE : DIALOG_TITLE))
const headerName = computed(() => form.name.value.trim() || modeTitle.value)
const headerSubtitle = computed(() => {
  const parts = [form.title.value.trim(), form.role.value.trim()].filter(Boolean)
  return parts.length > 0 ? parts.join(' · ') : t('agents.form.newAgentSubtitle')
})

function focusName(): void {
  dialog.value?.querySelector('input')?.focus()
}

function close(): void {
  if (form.submitting.value) return
  previousFocus?.focus()
  emit('close')
}

async function submit(): Promise<void> {
  const profile = await form.save()
  if (profile) {
    previousFocus?.focus()
    emit('saved', profile)
    emit('close')
    return
  }
  await nextTick()
  focusName()
}

function openBackupFromPicker(): void {
  choice.pickerOpen.value = false
  void nextTick(() => fallbackFields.value?.scrollIntoView())
}

const isEconomyPicker = computed(() => choice.economyPickerOpen.value)
const anyPickerOpen = computed(() => choice.pickerOpen.value || choice.economyPickerOpen.value)

function closePicker(): void {
  choice.pickerOpen.value = false
  choice.economyPickerOpen.value = false
}

function handlePickerSelect(payload: ModelSelectionPayload): void {
  if (isEconomyPicker.value) choice.applyEconomyPickerSelection(payload)
  else choice.applyPickerSelection(payload)
}

onMounted(focusName)
</script>

<template>
  <Teleport to="body">
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @click.self="close()">
    <section
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      class="relative flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
      @keydown.esc.stop="close()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <header class="flex shrink-0 items-center gap-3.5 border-b border-line px-6 py-4 pr-12">
        <div class="grid size-11 shrink-0 place-items-center rounded-md border border-line bg-surface-2">
          <svg width="36" height="36" viewBox="0 0 64 64" aria-hidden="true"><g v-html="headerArt" /></svg>
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <h2 :id="titleId" class="truncate text-control font-bold text-ink">{{ headerName }}</h2>
            <span class="shrink-0 rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted">{{ modeTitle }}</span>
          </div>
          <p class="truncate text-caption text-muted">{{ headerSubtitle }}</p>
        </div>
        <UiCloseButton class="absolute right-3.5 top-3.5 z-10" @press="close()" />
      </header>

      <div class="flex-1 overflow-y-auto px-6 py-5">
        <fieldset :disabled="form.submitting.value" class="m-0 flex min-w-0 flex-col gap-5 border-0 p-0">
          <AgentIdentitySection :form="form" :avatar-name="avatarProfile.nome" :id-prefix="titleId" @submit="submit()" />
          <section :class="SECTION_CLASSES">
            <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.form.modelSection') }}</h3>
            <label class="flex cursor-pointer items-start gap-2.5 rounded-md border border-line bg-surface px-3 py-2.5 text-caption text-ink hover:bg-hover/40">
              <input v-model="choice.followDefaultLlm.value" type="checkbox" class="mt-0.5 size-4 shrink-0 accent-accent" />
              <span class="flex flex-col gap-0.5">
                <span class="font-medium text-ink">{{ t('agents.form.followGlobalDefault') }}</span>
                <span class="text-small text-muted">{{ t('agents.form.followGlobalHint') }}</span>
              </span>
            </label>
            <div v-if="choice.followDefaultLlm.value" class="flex flex-col gap-1.5">
              <span :class="LABEL_CLASSES">{{ t('agents.subpanel.followTierLabel') }}</span>
              <UiSelect v-model="choice.modelTier.value" data-testid="new-agent-follow-tier" :options="EFFORT_LEVEL_OPTIONS" :label="t('agents.subpanel.followTierLabel')" />
            </div>
            <AgentModelFields v-else :choice="choice" />
            <AgentFallbackFields ref="fallbackFields" :form="form" />
            <AgentCommandField v-if="!choice.isBuiltin && !choice.followDefaultLlm.value" :form="form" :input-id="`${titleId}-command`" @submit="submit()" />
          </section>
        </fieldset>
      </div>

      <footer class="flex shrink-0 flex-col gap-3 border-t border-line px-6 py-4">
        <div class="flex justify-end gap-2">
          <UiButton variant="quiet" size="lg" @press="close()">{{ CANCEL_LABEL }}</UiButton>
          <UiButton variant="primary" size="lg" :disabled="!form.canSave.value" @press="submit()">{{ agent ? SAVE_LABEL : CREATE_LABEL }}</UiButton>
        </div>
      </footer>
    </section>

    <ProviderModelPickerModal
      :open="anyPickerOpen"
      :title="isEconomyPicker ? t('agents.panel.economyModelPickerTitle') : t('agents.form.selectModelTitle')"
      :selected-provider-id="isEconomyPicker ? (choice.economyModel.value?.cli ?? choice.cli.value) : choice.cli.value"
      :selected-model="isEconomyPicker ? (choice.economyModel.value?.model ?? choice.model.value) : choice.model.value"
      :selected-model-tier="isEconomyPicker ? (choice.economyModel.value?.modelTier ?? null) : choice.selectedTier.value"
      :selected-effort="isEconomyPicker ? normalizeReasoningEffort(choice.economyModel.value?.reasoningEffort) : choice.reasoningEffort.value"
      :allowed-provider-ids="choice.pickerProviderIds.value"
      :show-backup-shortcut="!isEconomyPicker"
      @close="closePicker()"
      @select="handlePickerSelect"
      @open-backup="openBackupFromPicker()"
    />
  </div>
  </Teleport>
</template>
