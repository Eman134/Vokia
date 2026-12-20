<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useQueueCard } from './useQueueCard'

const LINK_CLASSES = `inline-flex min-w-0 max-w-full cursor-pointer items-center gap-1 rounded-md bg-surface-2 px-1.5 text-caption text-muted hover:text-ink ${INK_FOCUS_CLASSES}`

const props = defineProps<{ itemId: string }>()
const { t } = useI18n()
const queueCard = useQueueCard()
const card = computed(() => queueCard.cardOf(props.itemId))
const text = computed(() => (card.value?.title ? `${card.value.label} · ${card.value.title}` : (card.value?.label ?? '')))
</script>

<template>
  <button v-if="card" type="button" :class="LINK_CLASSES" :title="t('team.queue.openCard', { card: text })" data-testid="queue-card-link" @click="queueCard.open(card.id)">
    <span class="min-w-0 truncate">{{ text }}</span>
  </button>
</template>
