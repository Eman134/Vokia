<script setup lang="ts">
import {
  CONTROL_DEFAULT_BORDER_CLASSES,
  CONTROL_ERROR_BORDER_CLASSES,
  INPUT_BASE_CLASSES,
} from './formControls'
const model = defineModel<string>({ required: true })

defineProps<{
  label: string
  hint?: string
  description?: string
  placeholder?: string
  error?: string
  mono?: boolean
}>()

const INPUT_CLASSES = INPUT_BASE_CLASSES
const INPUT_TEXT_CLASSES = 'text-control'
const INPUT_MONO_CLASSES = 'font-mono text-meta'
const INPUT_BORDER_CLASSES = CONTROL_DEFAULT_BORDER_CLASSES
const INPUT_ERROR_BORDER_CLASSES = CONTROL_ERROR_BORDER_CLASSES
</script>

<template>
  <label class="flex flex-col gap-1.5">
    <span class="flex items-baseline justify-between gap-3 text-label font-medium text-muted">
      {{ label }}
      <kbd v-if="hint" class="font-mono text-tiny font-normal text-faint">{{ hint }}</kbd>
    </span>
    <input
      v-model="model"
      :placeholder="placeholder"
      :spellcheck="mono ? false : undefined"
      :class="[
        INPUT_CLASSES,
        mono ? INPUT_MONO_CLASSES : INPUT_TEXT_CLASSES,
        error ? INPUT_ERROR_BORDER_CLASSES : INPUT_BORDER_CLASSES,
      ]"
      :aria-invalid="Boolean(error) || undefined"
    />
    <span v-if="error" role="alert" class="text-small text-danger">{{ error }}</span>
    <span v-else-if="description" class="text-pretty text-meta text-muted">{{ description }}</span>
  </label>
</template>
