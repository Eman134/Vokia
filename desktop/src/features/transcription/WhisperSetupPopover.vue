<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UnlistenFn } from '@tauri-apps/api/event'
import UiButton from '../../ui/UiButton.vue'
import UiProgress from '../../ui/UiProgress.vue'
import { useNavigation } from '../../shell/useNavigation'
import { TRANSCRIPTION_SECTION_TITLE } from '../settings/configuracoesSample'
import {
  downloadWhisperModel,
  listenWhisperDownloadProgress,
  type WhisperDownloadProgress,
} from './transcriptionApi'

// Clique dentro da âncora (botão que abriu) não conta como clique fora.
const props = defineProps<{ anchor: HTMLElement | null }>()

const emit = defineEmits<{
  'setup-complete': []
  dismiss: []
}>()

const { t } = useI18n()
const navigation = useNavigation()

const downloading = ref(false)
const downloadProgress = ref<WhisperDownloadProgress | null>(null)
const downloadError = ref<string | null>(null)
const progressPercent = computed(() => downloadProgress.value?.percent ?? 0)
let unlistenProgress: UnlistenFn | null = null
let unmounted = false

function closeOnOutside(event: MouseEvent): void {
  if (downloading.value) return
  if (props.anchor && !props.anchor.contains(event.target as Node)) emit('dismiss')
}

function closeOnEscape(event: KeyboardEvent): void {
  if (event.key === 'Escape' && !downloading.value) emit('dismiss')
}

onMounted(async () => {
  document.addEventListener('mousedown', closeOnOutside)
  document.addEventListener('keydown', closeOnEscape)
  const unlisten = await listenWhisperDownloadProgress((progress) => {
    downloadProgress.value = progress
  })
  if (unmounted) unlisten()
  else unlistenProgress = unlisten
})

onUnmounted(() => {
  unmounted = true
  document.removeEventListener('mousedown', closeOnOutside)
  document.removeEventListener('keydown', closeOnEscape)
  unlistenProgress?.()
})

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
  emit('dismiss')
  navigation.openSettingsSection(TRANSCRIPTION_SECTION_TITLE)
}
</script>

<template>
  <div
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
</template>
