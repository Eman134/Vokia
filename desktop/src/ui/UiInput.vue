<script setup lang="ts">
import {
  CONTROL_DEFAULT_BORDER_CLASSES,
  CONTROL_ERROR_BORDER_CLASSES,
  INPUT_BASE_CLASSES,
} from './formControls'

const model = defineModel<string>({ required: true })

withDefaults(
  defineProps<{
    type?: string
    placeholder?: string
    disabled?: boolean
    mono?: boolean
    error?: boolean
  }>(),
  {
    type: 'text',
    placeholder: undefined,
    disabled: false,
    mono: false,
    error: false,
  },
)
</script>

<template>
  <input
    v-model="model"
    :type="type"
    :placeholder="placeholder"
    :disabled="disabled"
    :spellcheck="mono ? false : undefined"
    :aria-invalid="error || undefined"
    :class="[
      INPUT_BASE_CLASSES,
      mono ? 'font-mono text-meta' : 'text-control',
      error ? CONTROL_ERROR_BORDER_CLASSES : CONTROL_DEFAULT_BORDER_CLASSES,
    ]"
  />
</template>
