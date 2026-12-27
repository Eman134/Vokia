<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSelect from '../../../ui/UiSelect.vue'
import BypassWarning from '../../permissions/BypassWarning.vue'
import { EXECUTION_MODE_INFO, EXECUTION_MODES, type ExecutionMode } from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'

const { t } = useI18n()
const executionMode = useExecutionMode()
const warningOpen = ref(false)
const mode = computed(() => executionMode.globalDefaultMode)
const options = computed(() => EXECUTION_MODES.map((value) => ({ label: EXECUTION_MODE_INFO[value].label, value })))

function choose(next: ExecutionMode): void {
  if (next === mode.value) return
  // Bypass global afeta todos os projetos sem override: sempre pede confirmação explícita.
  if (next === 'bypass') {
    warningOpen.value = true
    return
  }
  void executionMode.setGlobalDefault(next)
}

function acceptWarning(): void {
  executionMode.acknowledgeWarning()
  void executionMode.setGlobalDefault('bypass')
}
</script>

<template>
  <div :class="STACK_CLASSES" data-testid="execution-mode-setting">
    <UiSelect :model-value="mode" :options="options" :label="t('settings.executionModeLabel')" @update:model-value="choose($event as ExecutionMode)" />
    <p class="text-small" :class="mode === 'bypass' ? 'text-danger' : 'text-muted'">{{ EXECUTION_MODE_INFO[mode].description }}</p>
    <p v-if="executionMode.error" role="alert" :class="ERROR_CLASSES">{{ executionMode.error }}</p>
    <BypassWarning v-model:open="warningOpen" scope="global" @accept="acceptWarning" />
  </div>
</template>
