<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { useNavigation } from '../../shell/useNavigation'
import { TRANSCRIPTION_SECTION_TITLE } from '../settings/configuracoesSample'
import { getWhisperStatus, transcribeAudio } from './transcriptionApi'
import { decodeAudioBytesToWav16k, uint8ArrayToBase64 } from './wavEncoder'

const props = defineProps<{
  filePath?: string | null
  attachmentId?: string | null
  mediaUrl?: string | null
}>()

const { t } = useI18n()
const navigation = useNavigation()

const transcribing = ref(false)
const transcript = ref<string | null>(null)
const durationMs = ref<number | null>(null)
const error = ref<string | null>(null)
const needsSetup = ref(false)
const copied = ref(false)

watch(
  () => [props.filePath, props.attachmentId, props.mediaUrl],
  () => {
    transcript.value = null
    durationMs.value = null
    error.value = null
    needsSetup.value = false
    copied.value = false
  },
)

async function runTranscription(): Promise<void> {
  if (transcribing.value) return
  error.value = null
  needsSetup.value = false
  transcribing.value = true

  try {
    const status = await getWhisperStatus()
    if (!status.ready) {
      needsSetup.value = true
      return
    }

    if (props.attachmentId) {
      const res = await transcribeAudio({ attachmentId: props.attachmentId })
      transcript.value = res.text
      durationMs.value = res.durationMs
      return
    }

    if (props.filePath) {
      try {
        const res = await transcribeAudio({ filePath: props.filePath })
        transcript.value = res.text
        durationMs.value = res.durationMs
        return
      } catch (backendErr) {
        if (!props.mediaUrl) throw backendErr
      }
    }

    if (props.mediaUrl) {
      const resp = await fetch(props.mediaUrl)
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`)
      const buffer = await resp.arrayBuffer()
      const wav16k = await decodeAudioBytesToWav16k(buffer)
      const res = await transcribeAudio({ audioBase64: uint8ArrayToBase64(wav16k), hintExt: 'wav' })
      transcript.value = res.text
      durationMs.value = res.durationMs
      return
    }

    throw new Error(t('transcription.errors.transcribeFailed'))
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err)
  } finally {
    transcribing.value = false
  }
}

async function copyTranscript(): Promise<void> {
  if (!transcript.value) return
  await navigator.clipboard.writeText(transcript.value)
  copied.value = true
  setTimeout(() => {
    copied.value = false
  }, 1500)
}
</script>

<template>
  <div class="flex w-full max-w-xl flex-col gap-2" data-testid="audio-transcript-panel">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <UiButton
        variant="quiet"
        size="sm"
        :disabled="transcribing"
        data-testid="audio-transcribe-button"
        @press="void runTranscription()"
      >
        {{
          transcribing
            ? t('transcription.mic.transcribing')
            : t('transcription.panel.transcribeButton')
        }}
      </UiButton>
      <span v-if="durationMs !== null" class="font-mono text-meta text-muted">
        {{ (durationMs / 1000).toFixed(1) }}s
      </span>
    </div>

    <div
      v-if="needsSetup"
      class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-tiny text-muted"
    >
      <span>{{ t('transcription.setup.title') }}</span>
      <UiButton variant="quiet" size="sm" @press="navigation.openSettingsSection(TRANSCRIPTION_SECTION_TITLE)">
        {{ t('transcription.setup.openSettings') }}
      </UiButton>
    </div>

    <p v-if="error" class="text-small text-danger">{{ error }}</p>

    <div
      v-if="transcript !== null"
      class="flex flex-col gap-2 rounded-md border border-line bg-surface-2 p-3 text-label text-ink"
      data-testid="audio-transcript-result"
    >
      <p class="whitespace-pre-wrap select-text">
        {{ transcript || t('transcription.panel.emptyResult') }}
      </p>
      <div v-if="transcript" class="flex justify-end">
        <UiButton variant="quiet" size="sm" @press="void copyTranscript()">
          {{ copied ? t('transcription.panel.copied') : t('transcription.panel.copy') }}
        </UiButton>
      </div>
    </div>
  </div>
</template>
