<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Mic, MicOff, PhoneOff } from 'lucide-vue-next'
import { useBacklog } from '../../../backlog/useBacklog'
import { formatClock } from '../../../transcription/clock'
import MicrophoneSilencePopover from '../../../transcription/MicrophoneSilencePopover.vue'
import WhisperSetupPopover from '../../../transcription/WhisperSetupPopover.vue'
import { activeToolSummary } from '../../activitySummary'
import { agentName } from '../../agents'
import { useFeed } from '../../useFeed'
import { useRoster } from '../../useRoster'
import CallIntentMenu from './CallIntentMenu.vue'
import { useVoiceCall } from './useVoiceCall'
import { useVoiceCallStore, type VoiceCallTarget } from './useVoiceCallStore'
import VoiceWaveform from './VoiceWaveform.vue'

const props = defineProps<{ target: VoiceCallTarget }>()

const { t } = useI18n()
const call = useVoiceCallStore()
const feed = useFeed()
const roster = useRoster()
const backlog = useBacklog()
const { recorder, heard, held, inFlight, finishing, begin, finish, toggleMute } = useVoiceCall(props.target)
const startedAt = Date.now()
const root = ref<HTMLElement | null>(null)

const reply = computed(() => {
  const last = [...feed.feed]
    .reverse()
    .find(
      (entry) =>
        entry.type === 'message' &&
        entry.from === props.target.agent &&
        entry.time >= startedAt &&
        (!props.target.itemId || entry.itemId === props.target.itemId),
    )
  return last?.type === 'message' ? last.text : null
})

const working = computed(() => inFlight.value || feed.stateOf(props.target.agent) !== 'idle')

// Ordem de prioridade: o que impede a chamada, o que o usuário está dizendo, o que o agente faz, a resposta dele.
const status = computed(() => {
  if (finishing.value) return t('voiceCall.finishing')
  if (recorder.error.value) return recorder.error.value
  if (call.muted) return t('voiceCall.muted')
  if (recorder.noSignal.value) return t('transcription.silence.title')
  if (held.value) return t('voiceCall.retry')
  if (heard.value) return heard.value
  if (working.value) {
    const tool = activeToolSummary(
      feed.liveActivityOf(props.target.agent),
      (id) => backlog.items.find((item) => item.id === id)?.title,
      (id) => roster.nameOf(id),
    )
    return tool?.label ?? t('voiceCall.working', { agent: agentName(props.target.agent) })
  }
  return reply.value ?? t('voiceCall.listening')
})
</script>

<template>
  <div ref="root" class="relative flex min-w-0 items-center gap-2 pl-1.5 pr-0.5" data-testid="voice-call-island">
    <span
      class="size-2 shrink-0 rounded-full"
      :class="call.muted ? 'bg-faint' : 'bg-danger motion-safe:animate-pulse'"
      aria-hidden="true"
    />
    <span class="shrink-0 font-mono text-meta tabular-nums text-ink">{{ formatClock(recorder.elapsedSeconds.value) }}</span>
    <VoiceWaveform :level="call.muted ? 0 : recorder.audioLevel.value" />
    <p
      class="min-w-0 max-w-52 flex-1 truncate text-label sm:max-w-64"
      :class="recorder.error.value || recorder.noSignal.value || held ? 'text-danger' : call.muted ? 'text-warn' : 'text-muted'"
      :title="status"
      aria-live="polite"
      data-testid="voice-call-status"
    >
      {{ status }}
    </p>
    <CallIntentMenu v-model="call.intent" />
    <button
      type="button"
      class="inline-flex size-6.5 shrink-0 cursor-pointer items-center justify-center rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-50"
      :class="call.muted ? 'bg-warn/20 text-warn hover:bg-warn/30' : 'bg-surface-2 text-muted hover:bg-hover hover:text-ink'"
      :aria-pressed="call.muted"
      :aria-label="call.muted ? t('voiceCall.unmute') : t('voiceCall.mute')"
      :title="call.muted ? t('voiceCall.unmute') : t('voiceCall.mute')"
      :disabled="finishing"
      data-testid="voice-call-mute"
      @click="toggleMute"
    >
      <MicOff v-if="call.muted" class="size-3.5" aria-hidden="true" />
      <Mic v-else class="size-3.5" aria-hidden="true" />
    </button>
    <button
      type="button"
      class="inline-flex size-6.5 shrink-0 cursor-pointer items-center justify-center rounded-full bg-danger/12 text-danger transition-colors hover:bg-danger/20 disabled:cursor-not-allowed disabled:opacity-50"
      :aria-label="t('voiceCall.stop')"
      :title="t('voiceCall.stop')"
      :disabled="finishing"
      data-testid="voice-call-stop"
      @click="finish"
    >
      <PhoneOff class="size-3.5" aria-hidden="true" />
    </button>
    <MicrophoneSilencePopover v-if="recorder.noSignal.value" :anchor="root" />
    <WhisperSetupPopover
      v-if="recorder.needsSetup.value"
      :anchor="root"
      @setup-complete="begin"
      @dismiss="finish"
    />
  </div>
</template>
