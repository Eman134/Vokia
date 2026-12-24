<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiProgress from '../../ui/UiProgress.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import {
  deleteWhisperModel,
  downloadWhisperModel,
  getWhisperStatus,
  listenWhisperDownloadProgress,
  saveWhisperConfig,
  type WhisperDownloadProgress,
  type WhisperLanguage,
  type WhisperModelId,
  type WhisperStatus,
} from '../transcription/transcriptionApi'
import DictationWordStream from '../transcription/DictationWordStream.vue'
import MicrophoneSilenceHelp from '../transcription/MicrophoneSilenceHelp.vue'
import { useVoiceRecorder } from '../transcription/useVoiceRecorder'
import type { UnlistenFn } from '@tauri-apps/api/event'

const { t } = useI18n()

const status = ref<WhisperStatus | null>(null)
const loading = ref(true)
const downloadingModel = ref<WhisperModelId | null>(null)
const progress = ref<WhisperDownloadProgress | null>(null)
const errorMessage = ref<string | null>(null)
const testTranscript = ref<string | null>(null)
const voice = useVoiceRecorder()

let unlisten: UnlistenFn | null = null

const languageOptions = computed(() => [
  { label: t('settings.transcription.langAuto'), value: 'auto' },
  { label: t('settings.transcription.langPt'), value: 'pt' },
  { label: t('settings.transcription.langEn'), value: 'en' },
  { label: t('settings.transcription.langEs'), value: 'es' },
])

const progressPercent = computed(() => progress.value?.percent ?? 0)

async function refreshStatus(): Promise<void> {
  loading.value = true
  errorMessage.value = null
  try {
    status.value = await getWhisperStatus()
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : String(err)
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await refreshStatus()
  unlisten = await listenWhisperDownloadProgress((p) => {
    progress.value = p
  })
})

onUnmounted(() => {
  unlisten?.()
  unlisten = null
})

async function persistConfig(patch: Partial<{ model: WhisperModelId; language: WhisperLanguage; livePreview: boolean }>): Promise<void> {
  if (!status.value) return
  errorMessage.value = null
  const next = {
    model: patch.model ?? status.value.activeModel,
    language: patch.language ?? status.value.language,
    livePreview: patch.livePreview ?? status.value.livePreview,
  }
  try {
    await saveWhisperConfig(next)
    status.value = {
      ...status.value,
      activeModel: next.model,
      language: next.language,
      livePreview: next.livePreview,
      ready: status.value.binaryInstalled && status.value.models.some((m) => m.id === next.model && m.downloaded),
    }
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : String(err)
  }
}

async function onDownload(modelId: WhisperModelId): Promise<void> {
  if (downloadingModel.value) return
  downloadingModel.value = modelId
  progress.value = null
  errorMessage.value = null
  try {
    status.value = await downloadWhisperModel(modelId)
    await persistConfig({ model: modelId })
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : String(err)
  } finally {
    downloadingModel.value = null
    progress.value = null
  }
}

async function onDelete(modelId: WhisperModelId): Promise<void> {
  errorMessage.value = null
  try {
    status.value = await deleteWhisperModel(modelId)
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : String(err)
  }
}

async function toggleTestMic(): Promise<void> {
  if (voice.state.value === 'idle') {
    testTranscript.value = null
    await voice.start()
  } else if (voice.state.value === 'recording') {
    const result = await voice.stop()
    testTranscript.value = result
  }
}
</script>

<template>
  <section
    data-testid="settings-transcription-panel"
    :aria-label="t('settings.sectionNames.transcription')"
    class="flex max-w-[860px] flex-col gap-4 rounded-md border border-line bg-surface p-5"
  >
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <div class="flex items-center gap-2">
          <h3 class="text-control font-semibold text-ink">{{ t('settings.transcription.title') }}</h3>
          <UiBadge
            :status="status?.ready ? 'livre' : 'precisa de você'"
            :label="status?.ready ? t('settings.transcription.statusReady') : t('settings.transcription.statusSetupNeeded')"
          />
        </div>
        <p class="mt-0.5 text-caption text-muted">
          {{ t('settings.transcription.description') }}
        </p>
      </div>
    </div>

    <p v-if="errorMessage" role="alert" class="text-small text-danger">{{ errorMessage }}</p>

    <div v-if="status" class="flex flex-col gap-4">
      <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3">
        <div>
          <p class="text-control font-medium text-ink">{{ t('settings.transcription.languageLabel') }}</p>
          <p class="text-tiny text-muted">{{ t('settings.transcription.languageHint') }}</p>
        </div>
        <UiSelect
          :model-value="status.language"
          :options="languageOptions"
          :label="t('settings.transcription.languageLabel')"
          @update:model-value="void persistConfig({ language: $event as WhisperLanguage })"
        />
      </div>

      <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3">
        <div>
          <p class="text-control font-medium text-ink">{{ t('settings.transcription.livePreviewLabel') }}</p>
          <p class="text-tiny text-muted">{{ t('settings.transcription.livePreviewHint') }}</p>
        </div>
        <UiSwitch
          :model-value="status.livePreview"
          :label="t('settings.transcription.livePreviewLabel')"
          @update:model-value="void persistConfig({ livePreview: $event })"
        />
      </div>

      <div class="flex flex-col gap-2 border-t border-line pt-3">
        <div>
          <p class="text-control font-medium text-ink">{{ t('settings.transcription.modelsLabel') }}</p>
          <p class="text-tiny text-muted">{{ t('settings.transcription.modelsHint') }}</p>
        </div>

        <div class="flex flex-col gap-2">
          <div
            v-for="model in status.models"
            :key="model.id"
            class="flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2.5 transition-colors"
            :class="
              status.activeModel === model.id
                ? 'border-ink/40 bg-surface-2'
                : 'border-line bg-paper'
            "
          >
            <div class="flex min-w-0 items-center gap-2.5">
              <button
                type="button"
                class="flex cursor-pointer items-center gap-2 text-left disabled:cursor-not-allowed"
                :disabled="!model.downloaded"
                @click="void persistConfig({ model: model.id })"
              >
                <span
                  class="size-3.5 shrink-0 rounded-full border"
                  :class="
                    status.activeModel === model.id
                      ? 'border-4 border-ink bg-paper'
                      : 'border-line bg-surface'
                  "
                />
                <span class="text-control font-medium text-ink">{{ model.label }}</span>
              </button>
              <span class="font-mono text-meta text-muted">~{{ model.sizeMb }} MB</span>
              <UiBadge v-if="model.downloaded" status="livre" :label="t('settings.transcription.downloaded')" />
            </div>

            <div class="flex items-center gap-2">
              <UiButton
                v-if="!model.downloaded || !status.binaryInstalled"
                variant="quiet"
                size="sm"
                :disabled="downloadingModel !== null"
                @press="void onDownload(model.id)"
              >
                {{
                  downloadingModel === model.id
                    ? t('settings.transcription.downloading')
                    : t('settings.transcription.download')
                }}
              </UiButton>
              <template v-else>
                <UiButton
                  v-if="status.activeModel !== model.id"
                  variant="quiet"
                  size="sm"
                  @press="void persistConfig({ model: model.id })"
                >
                  {{ t('settings.transcription.useModel') }}
                </UiButton>
                <UiButton
                  variant="quiet"
                  size="sm"
                  class="text-danger hover:text-danger"
                  :disabled="downloadingModel !== null"
                  @press="void onDelete(model.id)"
                >
                  {{ t('settings.transcription.delete') }}
                </UiButton>
              </template>
            </div>

            <div v-if="downloadingModel === model.id" class="basis-full pt-1">
              <UiProgress :value="progressPercent" />
              <p class="mt-1 text-meta text-muted">
                {{
                  progress?.stage === 'binary'
                    ? t('transcription.setup.downloadingBinary')
                    : t('transcription.setup.downloadingModel', { percent: progressPercent })
                }}
              </p>
            </div>
          </div>
        </div>
      </div>

      <div class="flex flex-col gap-2 border-t border-line pt-3">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <p class="text-control font-medium text-ink">{{ t('settings.transcription.testTitle') }}</p>
            <p class="text-tiny text-muted">{{ t('settings.transcription.testHint') }}</p>
          </div>
          <UiButton
            :variant="voice.state.value === 'recording' ? 'danger' : 'quiet'"
            size="sm"
            :disabled="!status.ready || voice.state.value === 'transcribing'"
            @press="void toggleTestMic()"
          >
            {{
              voice.state.value === 'recording'
                ? t('transcription.mic.stop')
                : voice.state.value === 'transcribing'
                  ? t('transcription.mic.transcribing')
                  : t('settings.transcription.testButton')
            }}
          </UiButton>
        </div>

        <div
          v-if="voice.liveWords.value.length > 0 || testTranscript !== null"
          class="rounded-md border border-line bg-surface-2 px-3 py-2 text-label text-ink"
        >
          <DictationWordStream v-if="voice.liveWords.value.length > 0" :words="voice.liveWords.value" />
          <span v-else>{{ testTranscript || t('settings.transcription.testEmpty') }}</span>
        </div>
        <MicrophoneSilenceHelp v-if="voice.noSignal.value" />
        <p v-if="voice.error.value" class="text-small text-danger">{{ voice.error.value }}</p>
      </div>
    </div>

    <p v-else-if="loading" class="text-caption text-muted">{{ t('common.loading') }}</p>
  </section>
</template>
