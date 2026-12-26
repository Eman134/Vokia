<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { PhoneCall } from 'lucide-vue-next'
import UiButton from '../../../../ui/UiButton.vue'
import { agentName } from '../../agents'
import { useConnection } from '../../useConnection'
import { useCallTarget } from './useCallTarget'
import { useVoiceCallStore } from './useVoiceCallStore'

const props = defineProps<{ roomCwd?: string | null }>()

const { t } = useI18n()
const call = useVoiceCallStore()
const connection = useConnection()
const { availability } = useCallTarget(() => props.roomCwd ?? null)

const label = computed(() => {
  const current = availability.value
  return current.target
    ? t('voiceCall.start', { agent: agentName(current.target.agent), place: current.target.place })
    : current.reason
})

function start(): void {
  if (availability.value.target) call.start(availability.value.target)
}
</script>

<template>
  <UiButton
    variant="quiet"
    size="sm"
    class="size-7 shrink-0 !px-0 text-muted hover:text-ink"
    :aria-label="label"
    :title="label"
    :disabled="connection.checking || !availability.target"
    data-testid="voice-call-start"
    @press="start"
  >
    <PhoneCall class="size-3.5" aria-hidden="true" />
  </UiButton>
</template>
