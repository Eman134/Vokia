<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiProgress from '../../ui/UiProgress.vue'
import { useNavigation } from '../../shell/useNavigation'
import { TRANSCRIPTION_SECTION_TITLE } from '../settings/configuracoesSample'
import {
  downloadWhisperModel,
  listenWhisperDownloadProgress,
  type WhisperDownloadProgress,
} from './transcriptionApi'
import type { VoiceRecorderState } from './useVoiceRecorder'
import type { UnlistenFn } from '@tauri-apps/api/event'

const props = defineProps<{
  state: VoiceRecorderState
  elapsedSeconds: number
  needsSetup: boolean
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
const navigation = useNavigation()

const downloading = ref(false)
const downloadProgress = ref<WhisperDownloadProgress | null>(null)
const downloadError = ref<string | null>(null)
const containerRef = ref<HTMLElement | null>(null)
let unlistenProgress: UnlistenFn | null = null

const formattedTime = computed(() => {
  const mins = Math.floor(props.elapsedSeconds / 60)
  const secs = props.elapsedSeconds % 60
  return `${mins}:${secs.toString().padStart(2, '0')}`
})

const buttonLabel = computed(() => {
  if (props.state === 'recording') return t('transcription.mic.stop')
  if (props.state === 'transcribing') return t('transcription.mic.transcribing')
  return t('transcription.mic.start')
})

const progressPercent = computed(() => downloadProgress.value?.percent ?? 0)

function closeSetupOnOutside(event: MouseEvent): void {
  if (!props.needsSetup || downloading.value) return
  if (containerRef.value && !containerRef.value.contains(event.target as Node)) {
    emit('dismiss-setup')
  }
}

function closeSetupOnEscape(event: KeyboardEvent): void {
  if (event.key === 'Escape' && props.needsSetup && !downloading.value) {
    emit('dismiss-setup')
  }
}

onMounted(async () => {
  document.addEventListener('mousedown', closeSetupOnOutside)
  document.addEventListener('keydown', closeSetupOnEscape)
  unlistenProgress = await listenWhisperDownloadProgress((progress) => {
    downloadProgress.value = progress
  })
})

onUnmounted(() => {
  document.removeEventListener('mousedown', closeSetupOnOutside)
  document.removeEventListener('keydown', closeSetupOnEscape)
  unlistenProgress?.()
  unlistenProgress = null
})

watch(
  () => props.needsSetup,
  (open) => {
    if (!open) downloadError.value = null
  },
)

async function startQuickDownload(): Promise<void> {
  if (downloading.value) return
  downloading.value = true
  downloadError.value = null
  downloadProgress.value = null
  try {
    await downloadWhisperModel('base')
    emit('setup-complete')
  } catch (err) {
    downloadError.value = err instanceof Error ? err.message : String(err)
  } finally {
    downloading.value = false
  }
}

function openSettings(): void {
  emit('dismiss-setup')
  navigation.openSettingsSection(TRANSCRIPTION_SECTION_TITLE)
}
</script>

<template>
  <div ref="containerRef" class="relative flex shrink-0 items-center">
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

    <div
      v-if="needsSetup"
      role="dialog"
      :aria-label="t('transcription.setup.title')"
      data-testid="whisper-setup-popover"
      class="absolute right-0 bottom-full z-50 mb-2 w-72 rounded-md border border-line bg-surface p-3 shadow-paper"
    >
      <p class="text-caption font-semibold text-ink">{{ t('transcription.setup.title') }}</p>
      <p class="mt-1 text-tiny text-muted">{{ t('transcription.setup.description') }}</p>

      <div v-if="downloading" class="mt-2.5 flex flex-col gap-1.5">
        <UiProgress :value="progressPercent" />
        <p class="text-meta text-muted">
          {{
            downloadProgress?.stage === 'binary'
              ? t('transcription.setup.downloadingBinary')
              : t('transcription.setup.downloadingModel', { percent: progressPercent })
          }}
        </p>
      </div>

      <p v-if="downloadError" class="mt-2 text-tiny text-danger">{{ downloadError }}</p>

      <div class="mt-3 flex items-center justify-end gap-1.5">
        <UiButton variant="quiet" size="sm" :disabled="downloading" @press="openSettings">
          {{ t('transcription.setup.openSettings') }}
        </UiButton>
        <UiButton variant="primary" size="sm" :disabled="downloading" @press="startQuickDownload">
          {{ downloading ? t('transcription.setup.downloading') : t('transcription.setup.downloadBase') }}
        </UiButton>
      </div>
    </div>
  </div>
</template>
