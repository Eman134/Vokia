<script setup lang="ts">
import { onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { CONTINUATION_MAX_COUNT_SETTING_KEY } from '../settingsApi'
import { ERROR_CLASSES, INPUT_CLASSES, STACK_CLASSES } from './settingRowClasses'
import { usePersistedSetting } from './usePersistedSetting'

const DEFAULT_MAX_COUNT = 5
const MIN_MAX_COUNT = 0
const MAX_MAX_COUNT = 50
const RADIX = 10

defineProps<{ label: string }>()

const { t } = useI18n()

function inRange(raw: string | undefined): string | null {
  const parsed = raw === undefined ? Number.NaN : Number.parseInt(raw, RADIX)
  return !Number.isNaN(parsed) && parsed >= MIN_MAX_COUNT && parsed <= MAX_MAX_COUNT ? String(parsed) : null
}

const setting = usePersistedSetting({
  key: CONTINUATION_MAX_COUNT_SETTING_KEY,
  initial: String(DEFAULT_MAX_COUNT),
  parse: inRange,
  readErrorKey: 'settings.errors.readContinuationMax',
  saveErrorKey: 'settings.errors.saveContinuationMax',
})
const { value, error } = setting

// O campo aceita digitação livre: o valor sai preso ao intervalo e o campo volta ao gravado.
async function commit(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement
  const raw = Number.parseInt(input.value, RADIX)
  if (!Number.isNaN(raw)) await setting.save(String(Math.min(MAX_MAX_COUNT, Math.max(MIN_MAX_COUNT, raw))))
  input.value = value.value
}

onMounted(() => void setting.load())
</script>

<template>
  <div :class="STACK_CLASSES">
    <div class="flex items-center gap-2">
      <input
        :value="value"
        type="number"
        :min="MIN_MAX_COUNT"
        :max="MAX_MAX_COUNT"
        :aria-label="label"
        data-testid="continuation-max-count-input"
        :class="[INPUT_CLASSES, INK_FOCUS_CLASSES]"
        @change="commit"
      />
      <span class="text-caption text-muted">{{ t('settings.turnsUnit') }}</span>
    </div>
    <p v-if="error" role="alert" :class="ERROR_CLASSES">{{ error }}</p>
  </div>
</template>
