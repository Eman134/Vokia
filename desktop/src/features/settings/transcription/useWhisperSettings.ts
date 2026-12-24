import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import {
  deleteWhisperModel,
  downloadWhisperModel,
  getWhisperStatus,
  listenWhisperDownloadProgress,
  updateWhisperConfig,
  type WhisperConfig,
  type WhisperDownloadProgress,
  type WhisperModelId,
  type WhisperStatus,
} from '../../transcription/transcriptionApi'

export function useWhisperSettings() {
  const status = ref<WhisperStatus | null>(null)
  const loading = ref(true)
  const errorMessage = ref<string | null>(null)
  const downloadingModel = ref<WhisperModelId | null>(null)
  const progress = ref<WhisperDownloadProgress | null>(null)
  const progressPercent = computed(() => progress.value?.percent ?? 0)
  let unlisten: UnlistenFn | null = null
  let unmounted = false

  async function run(load: () => Promise<WhisperStatus>): Promise<void> {
    errorMessage.value = null
    try {
      status.value = await load()
    } catch (err) {
      errorMessage.value = err instanceof Error ? err.message : String(err)
    }
  }

  function update(patch: Partial<WhisperConfig>): Promise<void> {
    return run(() => updateWhisperConfig(patch))
  }

  async function download(model: WhisperModelId): Promise<void> {
    if (downloadingModel.value) return
    downloadingModel.value = model
    progress.value = null
    await run(async () => {
      await downloadWhisperModel(model)
      return updateWhisperConfig({ model })
    })
    downloadingModel.value = null
    progress.value = null
  }

  // Remover o modelo em uso passa para outro já baixado, em vez de deixar a voz sem funcionar.
  function remove(model: WhisperModelId): Promise<void> {
    return run(async () => {
      const next = await deleteWhisperModel(model)
      const substitute = next.models.find((one) => one.downloaded)
      return next.activeModel === model && substitute ? updateWhisperConfig({ model: substitute.id }) : next
    })
  }

  onMounted(async () => {
    await run(getWhisperStatus)
    loading.value = false
    const stop = await listenWhisperDownloadProgress((next) => {
      progress.value = next
    })
    if (unmounted) stop()
    else unlisten = stop
  })
  onUnmounted(() => {
    unmounted = true
    unlisten?.()
  })

  return { status, loading, errorMessage, downloadingModel, progress, progressPercent, update, download, remove }
}
