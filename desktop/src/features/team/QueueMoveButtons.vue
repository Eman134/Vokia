<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import type { QueueMove } from './requestQueueRunner'

defineProps<{
  canUp: boolean
  canDown: boolean
  targetName: string
}>()

const emit = defineEmits<{
  move: [direction: QueueMove]
}>()

const { t } = useI18n()
</script>

<template>
  <UiButton
    variant="quiet"
    size="sm"
    :disabled="!canUp"
    :aria-label="t('team.queue.upAria', { name: targetName })"
    data-testid="queue-move-up"
    @press="emit('move', 'up')"
  >
    {{ t('team.queue.up') }}
  </UiButton>
  <UiButton
    variant="quiet"
    size="sm"
    :disabled="!canDown"
    :aria-label="t('team.queue.downAria', { name: targetName })"
    data-testid="queue-move-down"
    @press="emit('move', 'down')"
  >
    {{ t('team.queue.down') }}
  </UiButton>
</template>
