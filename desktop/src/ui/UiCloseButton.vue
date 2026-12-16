<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from './handDrawn'
import UiIcon from './UiIcon.vue'

const { t } = useI18n()
const emit = defineEmits<{ press: [] }>()
</script>

<template>
  <button type="button" :class="ICON_BUTTON_CLASSES" :aria-label="t('common.close')" :title="t('common.close')" @click="emit('press')">
    <UiIcon :icon="X" :size="15" />
  </button>
</template>
