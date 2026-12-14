<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiField from '../../ui/UiField.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import { handReveal } from '../../ui/handDrawn'
import {
  SEGMENTED_ACTIVE_CLASSES,
  SEGMENTED_GROUP_CLASSES,
  SEGMENTED_INACTIVE_CLASSES,
  SEGMENTED_MARK_CLASSES,
  SEGMENTED_OPTION_CLASSES,
} from '../../ui/UiSegmented.vue'
import ProjectAvatarPicker from './ProjectAvatarPicker.vue'
import type { CloneMode, OriginKind } from './projectsApi'
import { useNovoProjeto } from './useNovoProjeto'

interface ToggleOption<T extends string> {
  label: string
  value: T
  testid: string
}

const { t } = useI18n()

const originOptions = computed<readonly ToggleOption<OriginKind>[]>(() => [
  { label: t('projects.folderOrigin'), value: 'folder', testid: 'origin-folder' },
  { label: t('projects.githubOrigin'), value: 'github', testid: 'origin-github' },
])
const MODE_OPTIONS: readonly ToggleOption<CloneMode>[] = [
  { label: 'Link', value: 'link', testid: 'mode-link' },
  { label: 'Fork', value: 'fork', testid: 'mode-fork' },
]

const GROUP_CLASSES = `${SEGMENTED_GROUP_CLASSES} w-fit`
const OPTION_CLASSES = `cursor-pointer ${SEGMENTED_OPTION_CLASSES}`
const FOOTER_CLASSES = 'flex items-center justify-end gap-2 pt-1'

const wizard = useNovoProjeto()
const { originKind, path, repo, mode, parentDir, branch, linkedRepo, name, symbol, color, description, busy, error } =
  storeToRefs(wizard)

function errorFor(field: string): string | undefined {
  return error.value?.field === field ? error.value.message : undefined
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <div role="group" :aria-label="t('projects.wizard.originAria')" :class="GROUP_CLASSES">
      <button
        v-for="option in originOptions"
        :key="option.value"
        type="button"
        :data-testid="option.testid"
        :aria-pressed="originKind === option.value"
        :class="[OPTION_CLASSES, originKind === option.value ? SEGMENTED_ACTIVE_CLASSES : SEGMENTED_INACTIVE_CLASSES]"
        @click="originKind = option.value"
      >
        {{ option.label }}
        <UiHandLine :class="[SEGMENTED_MARK_CLASSES, handReveal(originKind === option.value)]" />
      </button>
    </div>

    <template v-if="originKind === 'folder'">
      <div class="flex items-end gap-2">
        <UiField v-model="path" class="min-w-0 flex-1" :label="t('projects.wizard.projectFolderLabel')" :error="errorFor('path')" data-testid="field-path" />
        <UiButton variant="quiet" size="lg" data-testid="pick-folder" @press="wizard.choosePath">
          {{ t('projects.wizard.pickFolder') }}
        </UiButton>
      </div>
      <p v-if="linkedRepo" data-testid="linked-repo" class="text-caption text-muted">{{ t('projects.wizard.linkedRepo') }} · {{ linkedRepo }}</p>
    </template>
    <template v-else>
      <UiField v-model="repo" :label="t('projects.wizard.repoLabel')" :hint="t('projects.wizard.repoHint')" :error="errorFor('repo')" data-testid="field-repo" />
      <div role="group" :aria-label="t('projects.wizard.modeAria')" :class="GROUP_CLASSES">
        <button
          v-for="option in MODE_OPTIONS"
          :key="option.value"
          type="button"
          :data-testid="option.testid"
          :aria-pressed="mode === option.value"
          :class="[OPTION_CLASSES, mode === option.value ? SEGMENTED_ACTIVE_CLASSES : SEGMENTED_INACTIVE_CLASSES]"
          @click="mode = option.value"
        >
          {{ option.label }}
          <UiHandLine :class="[SEGMENTED_MARK_CLASSES, handReveal(mode === option.value)]" />
        </button>
      </div>
      <div class="flex items-end gap-2">
        <UiField v-model="parentDir" class="min-w-0 flex-1" :label="t('projects.wizard.cloneIntoLabel')" :error="errorFor('parentDir')" data-testid="field-parent" />
        <UiButton variant="quiet" size="lg" @press="wizard.chooseParent">{{ t('projects.wizard.pickFolder') }}</UiButton>
      </div>
      <UiField v-model="branch" :label="t('projects.wizard.branchOptionalLabel')" :error="errorFor('branch')" data-testid="field-branch" />
    </template>

    <div class="flex items-end gap-2.5">
      <ProjectAvatarPicker
        :symbol="symbol"
        :color="color"
        @update:symbol="wizard.setSymbol"
        @update:color="color = $event"
      />
      <UiField
        :model-value="name"
        class="min-w-0 flex-1"
        :label="t('projects.edit.nameLabel')"
        :placeholder="t('projects.steps.newProject')"
        data-testid="field-name"
        @update:model-value="wizard.setName"
      />
    </div>
    <p v-if="errorFor('symbol')" role="alert" class="text-small text-danger">{{ errorFor('symbol') }}</p>

    <UiField v-model="description" :label="t('projects.wizard.descriptionOptionalLabel')" data-testid="field-description" />

    <p v-if="errorFor('general')" role="alert" class="text-small text-danger">{{ errorFor('general') }}</p>

    <div :class="FOOTER_CLASSES">
      <UiButton variant="quiet" size="lg" data-testid="step-back" @press="wizard.back">
        {{ t('common.cancel') }}
      </UiButton>
      <UiButton variant="primary" size="lg" :disabled="busy" data-testid="step-choose" @press="wizard.inspect">
        {{ t('projects.wizard.choose') }}
      </UiButton>
    </div>
  </div>
</template>
