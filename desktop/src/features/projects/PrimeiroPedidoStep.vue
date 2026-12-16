<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import ProjectIcon from './ProjectIcon.vue'
import { resolveProjectColor } from './projectColors'
import { useNovoProjeto } from './useNovoProjeto'

const { t } = useI18n()
const wizard = useNovoProjeto()
const {
  name,
  symbol,
  color,
  path,
  repo,
  originKind,
  permissionLevel,
  setupCommand,
  verificationCommands,
  firstRequest,
  busy,
  error,
  linkedRepo,
} = storeToRefs(wizard)

const resolvedColor = computed(() => resolveProjectColor(color.value))
const displayPath = computed(() =>
  originKind.value === 'folder' ? path.value : repo.value,
)
const permissionLabel = computed(() => {
  if (permissionLevel.value === 'leitura') return t('projects.edit.permissionRead')
  if (permissionLevel.value === 'liberado') return t('projects.edit.permissionFull')
  return t('projects.edit.permissionEdit')
})
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-center gap-3 rounded-md border border-line bg-surface-2/50 p-3.5">
      <span
        class="grid size-10 shrink-0 place-items-center overflow-hidden rounded-full border border-line bg-surface"
      >
        <ProjectIcon :icon="symbol" :color="resolvedColor" class="size-5" />
      </span>
      <div class="min-w-0 flex-1">
        <p class="truncate text-body font-semibold text-ink">
          {{ name || t('projects.steps.newProject') }}
        </p>
        <p class="truncate font-mono text-tiny text-muted">{{ displayPath }}</p>
      </div>
      <span class="shrink-0 rounded-full border border-line bg-surface px-2.5 py-0.5 text-tiny text-muted">
        {{ permissionLabel }}
      </span>
    </div>

    <div v-if="setupCommand.trim() || verificationCommands.trim()" class="flex flex-wrap gap-2 text-tiny text-muted">
      <span v-if="setupCommand.trim()" class="rounded-md bg-surface-2 px-2 py-1 font-mono">
        setup: {{ setupCommand.trim() }}
      </span>
      <span v-if="verificationCommands.trim()" class="rounded-md bg-surface-2 px-2 py-1 font-mono">
        gate: {{ verificationCommands.trim() }}
      </span>
    </div>

    <p v-if="originKind === 'folder' && linkedRepo" data-testid="linked-repo" class="text-caption text-muted">
      {{ t('projects.wizard.linkedRepo') }} · {{ linkedRepo }}
    </p>

    <div class="flex flex-col gap-1.5">
      <label for="wizard-first-request" class="text-label font-medium text-ink">
        {{ t('projects.wizard.step3RequestLabel') }}
      </label>
      <textarea
        id="wizard-first-request"
        v-model="firstRequest"
        rows="3"
        class="w-full rounded-md border border-line bg-surface px-3 py-2 text-body text-ink placeholder:text-muted focus:border-accent focus:outline-none"
        :placeholder="t('projects.wizard.step3RequestPlaceholder')"
        data-testid="wizard-first-request"
      />
    </div>

    <div v-if="error?.field === 'general'" data-testid="create-error">
      <UiNotice :text="error.message" @close="error = null" />
    </div>

    <div class="flex flex-wrap items-center justify-end gap-2 pt-1">
      <UiButton variant="quiet" size="lg" data-testid="step-back" @press="wizard.back">
        {{ t('common.back') }}
      </UiButton>
      <UiButton
        v-if="firstRequest.trim()"
        variant="approve"
        size="lg"
        :disabled="busy"
        data-testid="step-create-and-send"
        @press="wizard.create(true)"
      >
        {{ t('projects.wizard.createAndSend') }}
      </UiButton>
      <UiButton
        variant="primary"
        size="lg"
        :disabled="busy"
        data-testid="step-create"
        @press="wizard.create(false)"
      >
        {{ t('projects.wizard.finish') }}
      </UiButton>
    </div>
  </div>
</template>
