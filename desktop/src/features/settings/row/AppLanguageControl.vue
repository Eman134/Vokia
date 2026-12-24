<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { applyAppLanguage, LANGUAGE_OPTIONS, normalizeAppLanguage } from '../../../i18n'
import UiSelect from '../../../ui/UiSelect.vue'
import { APP_LANGUAGE_SETTING_KEY } from '../settingsApi'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'
import { usePersistedSetting } from './usePersistedSetting'

defineProps<{ label: string }>()

const { t } = useI18n()
const options = computed(() => LANGUAGE_OPTIONS.map((option) => ({ value: option.value, label: option.labelKey ? t(option.labelKey) : option.label })))

const setting = usePersistedSetting(
  {
    key: APP_LANGUAGE_SETTING_KEY,
    initial: 'auto',
    parse: normalizeAppLanguage,
    readErrorKey: 'settings.errors.readLanguage',
    saveErrorKey: 'settings.errors.saveLanguage',
  },
  (value) => void applyAppLanguage(normalizeAppLanguage(value)),
)
const { value, error } = setting

onMounted(() => void setting.load())
</script>

<template>
  <div :class="STACK_CLASSES">
    <UiSelect :options="options" :model-value="value" :label="label" @update:model-value="setting.save(normalizeAppLanguage($event))" />
    <p v-if="error" role="alert" :class="ERROR_CLASSES">{{ error }}</p>
  </div>
</template>
