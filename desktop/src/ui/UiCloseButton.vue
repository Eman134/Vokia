<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from './handDrawn'
import UiIcon from './UiIcon.vue'

// `compact` serve a avisos e post-its: menor e com hover na própria tinta, que funciona sobre o amarelo.
const COMPACT_CLASSES = 'size-6! enabled:hover:border-transparent! enabled:hover:bg-ink/10!'

const props = defineProps<{ compact?: boolean; label?: string }>()
const { t } = useI18n()
const emit = defineEmits<{ press: [] }>()
</script>

<template>
  <button type="button" :class="[ICON_BUTTON_CLASSES, compact && COMPACT_CLASSES]" :aria-label="props.label ?? t('common.close')" :title="props.label ?? t('common.close')" @click="emit('press')">
    <UiIcon :icon="X" :size="compact ? 13 : 15" />
  </button>
</template>
