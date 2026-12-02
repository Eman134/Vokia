import { computed, ref, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import {
  checkForUpdate,
  getAppVersion,
  relaunchApp,
  type DownloadEvent,
  type Update,
} from './updaterApi'

const UPDATE_CHECK_TIMEOUT_MS = 10_000
const PERCENT = 100

export type UpdateStatus = 'idle' | 'available' | 'downloading' | 'installing' | 'ready' | 'failed'

export const useUpdater = defineStore('updater', () => {
  const status = ref<UpdateStatus>('idle')
  // shallowRef: o Update é um recurso do backend, não deve ser envolvido pelo proxy reativo.
  const update = shallowRef<Update | null>(null)
  const installedVersion = ref<string | null>(null)
  const checking = ref(false)
  const upToDate = ref(false)
  const lastCheckedAt = ref<number | null>(null)
  const downloadedBytes = ref(0)
  const totalBytes = ref<number | null>(null)
  const checkError = ref<string | null>(null)
  const installError = ref<string | null>(null)

  const busy = computed<boolean>(() => status.value === 'downloading' || status.value === 'installing')
  const version = computed<string | null>(() => update.value?.version ?? null)
  const currentVersion = computed<string | null>(
    () => update.value?.currentVersion ?? installedVersion.value,
  )
  const releaseDate = computed<string | null>(() => update.value?.date ?? null)
  const notes = computed<string | null>(() => update.value?.body?.trim() ?? null)
  const readyText = computed<string | null>(() =>
    version.value === null ? null : t('updater.versionReady', { version: version.value }),
  )
  const progressPercent = computed<number | null>(() =>
    totalBytes.value ? Math.round((downloadedBytes.value / totalBytes.value) * PERCENT) : null,
  )

  async function ensureVersion(): Promise<void> {
    if (installedVersion.value !== null) return
    try {
      installedVersion.value = await getAppVersion()
    } catch {
      // Ambiente fora do runtime Tauri (ex.: preview web)
    }
  }

  async function check(): Promise<void> {
    if (checking.value || busy.value) return
    checking.value = true
    checkError.value = null
    upToDate.value = false
    await ensureVersion()
    if (!import.meta.env.PROD) {
      lastCheckedAt.value = Date.now()
      upToDate.value = true
      checking.value = false
      return
    }
    try {
      const found = await checkForUpdate(UPDATE_CHECK_TIMEOUT_MS)
      lastCheckedAt.value = Date.now()
      if (found !== null) {
        update.value = found
        status.value = 'available'
      } else {
        upToDate.value = true
      }
    } catch (error) {
      checkError.value = t('updater.checkError', { error: String(error) })
    } finally {
      checking.value = false
    }
  }

  function trackDownload(event: DownloadEvent): void {
    switch (event.event) {
      case 'Started':
        totalBytes.value = event.data.contentLength ?? null
        break
      case 'Progress':
        downloadedBytes.value += event.data.chunkLength
        break
    }
  }

  async function install(): Promise<void> {
    const current = update.value
    if (current === null || busy.value) {
      return
    }
    status.value = 'downloading'
    downloadedBytes.value = 0
    totalBytes.value = null
    try {
      await current.download(trackDownload)
      status.value = 'installing'
      await current.install()
      status.value = 'ready'
    } catch (error) {
      status.value = 'failed'
      installError.value = t('updater.installError', { error: String(error) })
    }
  }

  async function restart(): Promise<void> {
    try {
      await relaunchApp()
    } catch (error) {
      installError.value = t('updater.restartError', { error: String(error) })
    }
  }

  async function dismissUpdate(): Promise<void> {
    const current = update.value
    update.value = null
    status.value = 'idle'
    installError.value = null
    try {
      await current?.close()
    } catch (error) {
      console.error(t('updater.releaseError', { error: String(error) }))
    }
  }

  function dismissCheckError(): void {
    checkError.value = null
  }

  return {
    status,
    checking,
    upToDate,
    lastCheckedAt,
    busy,
    version,
    currentVersion,
    releaseDate,
    notes,
    readyText,
    progressPercent,
    checkError,
    installError,
    ensureVersion,
    check,
    install,
    restart,
    dismissUpdate,
    dismissCheckError,
  }
})
