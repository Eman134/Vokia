<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import AgentPicker from '../../agents/AgentPicker.vue'
import type { Agent } from '../events'

defineProps<{
  selected: Agent | null
  counts: Record<string, number>
  countLabel: (count: number) => string
  disabled: boolean
  title: string
  testId: string
}>()
const open = defineModel<boolean>('open', { default: false })
const emit = defineEmits<{ select: [agent: Agent | null] }>()

const TRIGGER_BASE_CLASSES = 'size-6.5 justify-center !px-0'

const { t } = useI18n()
</script>

<template>
  <AgentPicker
    v-model:open="open"
    :model-value="selected"
    :counts="counts"
    :count-label="countLabel"
    :disabled="disabled"
    busy-first
    placement="top"
    floating="absolute"
    trigger-variant="ghost"
    :trigger-class="`${TRIGGER_BASE_CLASSES} ${selected ? 'text-accent' : 'text-muted hover:text-ink'}`"
    :label="t('team.composer.recipientChoose')"
    :title="title"
    :test-id="testId"
    @select="emit('select', $event)"
  >
    <template #trigger>
      <svg class="size-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="4" />
        <path d="M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" />
      </svg>
    </template>
  </AgentPicker>
</template>
