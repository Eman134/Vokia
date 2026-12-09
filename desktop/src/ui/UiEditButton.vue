<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from './handDrawn'

const { t } = useI18n()

const props = withDefaults(
  defineProps<{
    label?: string
    disabled?: boolean
  }>(),
  {
    label: undefined,
    disabled: false,
  },
)

const resolvedLabel = computed(() => props.label ?? t('common.edit'))
const emit = defineEmits<{ press: [] }>()
</script>

<template>
  <button
    type="button"
    :disabled="disabled"
    :aria-label="resolvedLabel"
    :title="resolvedLabel"
    :class="ICON_BUTTON_CLASSES"
    @click="emit('press')"
  >
    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M9.8 3.2 12.8 6.2 5.4 13.6 2.4 13.6 2.4 10.6Z" />
      <path d="M8.5 4.5 11.5 7.5" />
    </svg>
  </button>
</template>
