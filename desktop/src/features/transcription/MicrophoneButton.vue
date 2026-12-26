<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { formatClock } from './clock'
import { getWhisperStatus } from './transcriptionApi'
import type { VoiceRecorderState } from './useVoiceRecorder'
import MicrophoneSilencePopover from './MicrophoneSilencePopover.vue'
import WhisperSetupPopover from './WhisperSetupPopover.vue'

const props = defineProps<{
  state: VoiceRecorderState
  elapsedSeconds: number
  needsSetup: boolean
  noSignal: boolean
  error: string | null
  disabled?: boolean
  testId?: string
}>()

const emit = defineEmits<{
  toggle: []
  'setup-complete': []
  'dismiss-setup': []
}>()

const { t } = useI18n()

const containerRef = ref<HTMLElement | null>(null)
const isAvailable = ref(false)

async function checkAvailability(): Promise<void> {
  try {
    const status = await getWhisperStatus()
    isAvailable.value = status.ready || (status.binaryInstalled && status.models.some((m) => m.downloaded))
  } catch {
    isAvailable.value = false
  }
}

onMounted(() => {
  void checkAvailability()
})

const shouldShow = computed(
  () => isAvailable.value || props.state !== 'idle' || props.needsSetup,
)

function onSetupComplete(): void {
  void checkAvailability()
  emit('setup-complete')
}

const formattedTime = computed(() => formatClock(props.elapsedSeconds))

const buttonLabel = computed(() => {
  if (props.state === 'recording') return t('transcription.mic.stop')
  if (props.state === 'transcribing') return t('transcription.mic.transcribing')
  return t('transcription.mic.start')
})
</script>

<template>
  <div v-if="shouldShow" ref="containerRef" class="relative flex shrink-0 items-center">
    <UiButton
      variant="quiet"
      size="sm"
      :class="
        state === 'recording'
          ? 'h-6.5 shrink-0 gap-1.5 rounded-full bg-danger/12 px-2 text-danger hover:bg-danger/18'
          : 'size-6.5 shrink-0 !px-0 text-muted hover:text-ink'
      "
      :aria-label="buttonLabel"
      :aria-pressed="state === 'recording'"
      :aria-busy="state === 'transcribing'"
      :title="error ?? buttonLabel"
      :disabled="disabled || state === 'transcribing'"
      :data-testid="testId ?? 'composer-mic-button'"
      @press="emit('toggle')"
    >
      <template v-if="state === 'recording'">
        <span class="size-2 shrink-0 rounded-full bg-danger motion-safe:animate-pulse" aria-hidden="true" />
        <span class="font-mono text-meta tabular-nums">{{ formattedTime }}</span>
      </template>
      <svg
        v-else-if="state === 'transcribing'"
        viewBox="0 0 24 24"
        class="size-3.5 shrink-0 motion-safe:animate-spin"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        aria-hidden="true"
      >
        <path d="M21 12a9 9 0 1 1-6.219-8.56" />
      </svg>
      <svg
        v-else
        viewBox="0 0 24 24"
        class="size-3.5 shrink-0"
        fill="none"
        stroke="currentColor"
        stroke-width="1.9"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
        <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
        <line x1="12" x2="12" y1="19" y2="22" />
      </svg>
    </UiButton>

    <MicrophoneSilencePopover v-if="noSignal" :anchor="containerRef" />
    <WhisperSetupPopover
      v-if="needsSetup"
      :anchor="containerRef"
      @setup-complete="onSetupComplete"
      @dismiss="emit('dismiss-setup')"
    />
  </div>
</template>
