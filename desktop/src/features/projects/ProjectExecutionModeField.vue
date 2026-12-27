<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../ui/UiSegmented.vue'
import BypassWarning from '../permissions/BypassWarning.vue'
import { EXECUTION_MODE_INFO, EXECUTION_MODES, type ExecutionMode } from '../permissions/executionModes'
import { useExecutionMode } from '../permissions/useExecutionMode'

const { t } = useI18n()
const mode = defineModel<ExecutionMode>({ required: true })
const store = useExecutionMode()
const warningOpen = ref(false)
const options = computed(() => EXECUTION_MODES.map((value) => ({ label: EXECUTION_MODE_INFO[value].label, value })))

function choose(next: ExecutionMode): void {
  if (next === 'bypass' && !store.warningAcknowledged) {
    warningOpen.value = true
    return
  }
  mode.value = next
}

function acceptWarning(): void {
  store.acknowledgeWarning()
  mode.value = 'bypass'
}
</script>

<template>
  <div class="flex flex-col gap-2" data-testid="wizard-execution-mode">
    <span class="text-label font-medium text-ink">{{ t('projects.wizard.step2ExecutionModeLabel') }}</span>
    <UiSegmented
      class="w-fit max-w-full"
      :model-value="mode"
      :options="options"
      :label="t('projects.wizard.step2ExecutionModeLabel')"
      @update:model-value="choose"
    />
    <p class="text-caption" :class="mode === 'bypass' ? 'text-danger' : 'text-muted'">
      {{ EXECUTION_MODE_INFO[mode].description }}
    </p>
    <BypassWarning v-model:open="warningOpen" scope="project" @accept="acceptWarning" />
  </div>
</template>
