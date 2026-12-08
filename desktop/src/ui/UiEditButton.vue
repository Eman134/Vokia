<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from './handDrawn'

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
    :class="`inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`"
    @click="emit('press')"
  >
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M12 20h9" />
      <path d="M16.5 3.5a2.121 2.121 0 1 1 3 3L7 19l-4 1 1-4Z" />
    </svg>
  </button>
</template>
