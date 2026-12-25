<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Mic, MicOff, PhoneOff } from 'lucide-vue-next'
import { useBacklog } from '../../../backlog/useBacklog'
import { useEphemeral } from '../../../workHub/ephemeral/useEphemeral'
import { formatClock } from '../../../transcription/clock'
import WhisperSetupPopover from '../../../transcription/WhisperSetupPopover.vue'
import { activeToolSummary } from '../../activitySummary'
import { agentName } from '../../agents'
import AgentPortrait from '../../AgentPortrait.vue'
import { useFeed } from '../../useFeed'
import { useRoster } from '../../useRoster'
import CallIntentMenu from './CallIntentMenu.vue'
import { useVoiceCallStore } from './useVoiceCallStore'
import type { VoiceCallSession } from './voiceCallSession'
import type { VoiceCallTarget } from './voiceCallTarget'
import VoiceWaveform from './VoiceWaveform.vue'

const props = defineProps<{ target: VoiceCallTarget; session: VoiceCallSession }>()

const PORTRAIT_SIZE = 20

const { t } = useI18n()
const call = useVoiceCallStore()
const feed = useFeed()
const roster = useRoster()
const backlog = useBacklog()
const ephemeral = useEphemeral()
const { recorder, inbox, heard, held, inFlight, finishing, begin, finish, toggleMute } = props.session
const root = ref<HTMLElement | null>(null)
const destination = computed(() => ({ agent: agentName(props.target.agent), place: props.target.place }))

onMounted(() => (call.visibleIslands += 1))
onUnmounted(() => (call.visibleIslands -= 1))

// Com o cartão da chamada aberto, a linha de status já diz que falta som.
watch(
  () => recorder.noSignal.value && !inbox.card.value,
  (silent) => (call.noSignal = silent),
)

const working = computed(
  () =>
    inFlight.value ||
    (props.target.kind === 'room' ? ephemeral.isSending(props.target.roomId) : feed.stateOf(props.target.agent) !== 'idle'),
)

// Ordem de prioridade: o que impede a chamada, o que o usuário está dizendo, o que o agente espera/faz, e por fim mutado ou ouvindo.
const status = computed(() => {
  if (finishing.value) return t('voiceCall.finishing')
  if (recorder.error.value) return recorder.error.value
  if (recorder.noSignal.value) return t('transcription.silence.title')
  if (held.value) return t('voiceCall.retry')
  if (heard.value) return heard.value
  if (inbox.card.value) return t('voiceCall.waiting')
  if (working.value) {
    const tool = activeToolSummary(
      props.target.kind === 'room' ? ephemeral.pendingOf(props.target.roomId)?.activity : feed.liveActivityOf(props.target.agent),
      (id) => backlog.items.find((item) => item.id === id)?.title,
      (id) => roster.nameOf(id),
    )
    return tool?.label ?? t('voiceCall.working', { agent: agentName(props.target.agent) })
  }
  if (call.muted) return t('voiceCall.muted')
  return t('voiceCall.listening', destination.value)
})

const showingMutedIdle = computed(
  () =>
    call.muted &&
    !finishing.value &&
    !recorder.error.value &&
    !held.value &&
    !heard.value &&
    !inbox.card.value &&
    !working.value,
)
</script>

<template>
  <div ref="root" class="relative flex min-w-0 items-center gap-2 pl-1.5 pr-0.5" data-testid="voice-call-island">
    <span
      class="size-2 shrink-0 rounded-full"
      :class="call.muted ? 'bg-faint' : 'bg-danger motion-safe:animate-pulse'"
      aria-hidden="true"
    />
    <span class="inline-flex shrink-0" :title="t('voiceCall.destination', destination)" data-testid="voice-call-destination">
      <AgentPortrait :who="target.agent" :size="PORTRAIT_SIZE" />
    </span>
    <span class="shrink-0 font-mono text-meta tabular-nums text-ink">{{ formatClock(recorder.elapsedSeconds.value) }}</span>
    <VoiceWaveform :level="call.muted ? 0 : recorder.audioLevel.value" />
    <p
      class="min-w-0 max-w-52 flex-1 truncate text-label sm:max-w-64"
      :class="recorder.error.value || recorder.noSignal.value || held ? 'text-danger' : showingMutedIdle ? 'text-warn' : 'text-muted'"
      :title="status"
      aria-live="polite"
      data-testid="voice-call-status"
    >
      {{ status }}
    </p>
    <CallIntentMenu :model-value="call.intent" @update:model-value="void call.chooseIntent($event)" />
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
    <WhisperSetupPopover
      v-if="recorder.needsSetup.value"
      :anchor="root"
      @setup-complete="begin"
      @dismiss="finish"
    />
  </div>
</template>
