<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from './handDrawn'

const { t } = useI18n()
const emit = defineEmits<{ press: [] }>()
</script>

<template>
  <button type="button" :class="ICON_BUTTON_CLASSES" :aria-label="t('common.close')" :title="t('common.close')" @click="emit('press')">
    <svg
      width="15"
      height="15"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M4 4l8 8M12 4l-8 8" />
    </svg>
  </button>
</template>
