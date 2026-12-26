<script setup lang="ts">
import {
  CONTROL_DEFAULT_BORDER_CLASSES,
  CONTROL_ERROR_BORDER_CLASSES,
  TEXTAREA_BASE_CLASSES,
} from './formControls'

const model = defineModel<string>({ required: true })

withDefaults(
  defineProps<{
    rows?: number
    placeholder?: string
    disabled?: boolean
    mono?: boolean
    error?: boolean
  }>(),
  {
    rows: 3,
    placeholder: undefined,
    disabled: false,
    mono: false,
    error: false,
  },
)
</script>

<template>
  <textarea
    v-model="model"
    :rows="rows"
    :placeholder="placeholder"
    :disabled="disabled"
    :spellcheck="mono ? false : undefined"
    :aria-invalid="error || undefined"
    :class="[
      TEXTAREA_BASE_CLASSES,
      mono ? 'font-mono text-meta' : 'text-control',
      error ? CONTROL_ERROR_BORDER_CLASSES : CONTROL_DEFAULT_BORDER_CLASSES,
    ]"
  />
</template>
