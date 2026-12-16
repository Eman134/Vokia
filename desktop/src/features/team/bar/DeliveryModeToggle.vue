<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Agent } from '../events'
import type { DeliveryMode } from './deliveryMode'
import { useFeed } from '../useFeed'

const props = defineProps<{ recipient: Agent | null }>()
const mode = defineModel<DeliveryMode>({ required: true })

const MODE_ORDER: readonly DeliveryMode[] = ['auto', 'now', 'queue']
const MODE_CLASSES: Record<DeliveryMode, string> = {
  now: 'bg-primary-soft text-primary',
  queue: 'bg-surface text-ink',
  auto: 'text-muted hover:text-ink',
}

const { t } = useI18n()
const feed = useFeed()
// No automático o rótulo antecipa o que vai acontecer: fila se o agente estiver ocupado.
const label = computed(() => {
  if (mode.value === 'now') return t('team.composer.deliveryNow')
  if (mode.value === 'queue') return t('team.composer.deliveryQueued')
  return props.recipient && feed.stateOf(props.recipient) !== 'idle' ? t('team.composer.deliveryQueue') : t('team.composer.deliveryAuto')
})

function cycle(): void {
  mode.value = MODE_ORDER[(MODE_ORDER.indexOf(mode.value) + 1) % MODE_ORDER.length]!
}
</script>

<template>
  <button
    type="button"
    class="mr-1.5 shrink-0 cursor-pointer rounded-full px-2 py-0.5 text-caption font-medium transition-colors"
    :class="MODE_CLASSES[mode]"
    :title="t('team.composer.deliveryModeTitle', { mode: label })"
    :aria-label="t('team.composer.deliveryModeAria', { mode: label })"
    @click="cycle"
  >
    {{ label }}
  </button>
</template>
