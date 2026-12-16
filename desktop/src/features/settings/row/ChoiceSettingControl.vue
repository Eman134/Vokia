<script setup lang="ts">
import { onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import { CHOICE_SETTINGS, type ChoiceSettingKind, type ChoiceSettingSpec } from './persistedSettings'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'
import { usePersistedSetting } from './usePersistedSetting'

const props = defineProps<{ kind: ChoiceSettingKind; label: string }>()

const { t } = useI18n()
const spec: ChoiceSettingSpec = CHOICE_SETTINGS[props.kind]
const setting = usePersistedSetting(spec)
const { value, error } = setting
const ariaLabel = () => (spec.labelKey ? t(spec.labelKey) : props.label)

onMounted(() => void setting.load())
</script>

<template>
  <div :class="STACK_CLASSES">
    <UiSwitch
      v-if="spec.widget === 'switch'"
      :model-value="value === 'true'"
      :label="ariaLabel()"
      :data-testid="spec.testId"
      @update:model-value="setting.save(String($event))"
    />
    <UiSegmented
      v-else
      :options="spec.options?.() ?? []"
      :model-value="value"
      :label="ariaLabel()"
      :data-testid="spec.testId"
      @update:model-value="setting.save"
    />
    <p v-if="error" role="alert" :class="ERROR_CLASSES">{{ error }}</p>
  </div>
</template>
