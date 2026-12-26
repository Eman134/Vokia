<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { CHIP_TONE_CLASSES, MESSAGE_CHIP_CLASSES } from './mentionChips'

defineProps<{ author: string; text: string }>()
const emit = defineEmits<{ remove: [] }>()

const { t } = useI18n()
</script>

<template>
  <span :class="[MESSAGE_CHIP_CLASSES, CHIP_TONE_CLASSES.quote, 'min-w-0 shrink-0 self-start']" :title="text">
    <span class="truncate">↩ {{ t('team.composer.replyingTo', { author }) }}</span>
    <button type="button" class="cursor-pointer hover:text-ink" :aria-label="t('team.composer.removeQuote')" @click="emit('remove')">×</button>
  </span>
</template>
