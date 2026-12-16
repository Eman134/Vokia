<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSelect from '../../../ui/UiSelect.vue'
import BypassWarning from '../../permissions/BypassWarning.vue'
import { EXECUTION_MODE_INFO, EXECUTION_MODES, type ExecutionMode } from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { useModeChoice } from '../../permissions/useModeChoice'
import { useProjects } from '../../projects/useProjects'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'

const { t } = useI18n()
const projects = useProjects()
const executionMode = useExecutionMode()
const projectId = computed(() => projects.selected?.id ?? null)
const { warningOpen, choose, acceptWarning } = useModeChoice(projectId)
const mode = computed(() => executionMode.modeOf(projectId.value))
const options = computed(() => EXECUTION_MODES.map((value) => ({ label: EXECUTION_MODE_INFO[value].label, value })))

onMounted(() => {
  if (projectId.value !== null) void executionMode.load(projectId.value)
})
</script>

<template>
  <div :class="STACK_CLASSES" data-testid="execution-mode-setting">
    <span v-if="projectId === null" class="text-small text-muted">{{ t('settings.selectProject') }}</span>
    <template v-else>
      <UiSelect :model-value="mode" :options="options" :label="t('settings.executionModeLabel')" @update:model-value="choose($event as ExecutionMode)" />
      <p class="text-small" :class="EXECUTION_MODE_INFO[mode].warn ? 'text-warn-text' : 'text-muted'">{{ EXECUTION_MODE_INFO[mode].description }}</p>
    </template>
    <p v-if="executionMode.error" role="alert" :class="ERROR_CLASSES">{{ executionMode.error }}</p>
    <BypassWarning v-model:open="warningOpen" @accept="acceptWarning" />
  </div>
</template>
