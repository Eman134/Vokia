import { computed, ref, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { fetchSettings, saveSetting, UPDATER_STATE_SETTING_KEY } from '../settings/settingsApi'
import {
  checkForUpdate,
  getAppVersion,
  relaunchApp,
  type DownloadEvent,
  type Update,
} from './updaterApi'
import {
  DEFAULT_UPDATE_INTERVAL_HOURS,
  isVersionDismissed,
  normalizeUpdateIntervalHours,
  shouldRunAutoCheck,
  type UpdateIntervalHours,
} from './updaterSchedule'

const UPDATE_CHECK_TIMEOUT_MS = 10_000
const AUTO_CHECK_TICK_MS = 15 * 60 * 1000
const PERCENT = 100
const STORAGE_INTERVAL_KEY = 'vokia.updater.intervalHours'
const STORAGE_LAST_CHECKED_KEY = 'vokia.updater.lastCheckedAt'
const STORAGE_DISMISSED_KEY = 'vokia.updater.dismissedVersion'

export type UpdateStatus = 'idle' | 'available' | 'downloading' | 'installing' | 'ready' | 'failed'
export type UpdatePresentation = 'toast' | 'modal'

export interface CheckUpdateOptions {
  silent?: boolean
  presentation?: UpdatePresentation
}

function readStoredNumber(key: string): number | null {
  try {
    const raw = localStorage.getItem(key)
    if (!raw) return null
    const parsed = Number(raw)
    return Number.isFinite(parsed) ? parsed : null
  } catch {
    return null
  }
}

function readStoredString(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

function writeStored(key: string, value: string | null): void {
  try {
    if (value === null) {
      localStorage.removeItem(key)
    } else {
      localStorage.setItem(key, value)
    }
  } catch {
    // localStorage pode estar indisponível em ambientes restritos
  }
}

export const useUpdater = defineStore('updater', () => {
  const status = ref<UpdateStatus>('idle')
  const presentation = ref<UpdatePresentation>('toast')
  // shallowRef: o Update é um recurso do backend, não deve ser envolvido pelo proxy reativo.
  const update = shallowRef<Update | null>(null)
  const installedVersion = ref<string | null>(null)
  const checking = ref(false)
  const upToDate = ref(false)
  const lastCheckedAt = ref<number | null>(readStoredNumber(STORAGE_LAST_CHECKED_KEY))
  const checkIntervalHours = ref<UpdateIntervalHours>(
    normalizeUpdateIntervalHours(readStoredNumber(STORAGE_INTERVAL_KEY) ?? DEFAULT_UPDATE_INTERVAL_HOURS),
  )
  const dismissedVersion = ref<string | null>(readStoredString(STORAGE_DISMISSED_KEY))
  const downloadedBytes = ref(0)
  const totalBytes = ref<number | null>(null)
  const checkError = ref<string | null>(null)
  const installError = ref<string | null>(null)
  let updaterStateTouched = false

  function persistUpdaterStateToDb(): void {
    updaterStateTouched = true
    const payload = JSON.stringify({
      intervalHours: checkIntervalHours.value,
      lastCheckedAt: lastCheckedAt.value,
      dismissedVersion: dismissedVersion.value,
    })
    void saveSetting(UPDATER_STATE_SETTING_KEY, payload).catch(() => {})
  }

  async function loadUpdaterStateFromDb(): Promise<void> {
    try {
      const settings = await fetchSettings()
      if (updaterStateTouched) return
      const raw = settings[UPDATER_STATE_SETTING_KEY]
      if (!raw) {
        if (lastCheckedAt.value !== null || dismissedVersion.value !== null || checkIntervalHours.value !== DEFAULT_UPDATE_INTERVAL_HOURS) {
          const payload = JSON.stringify({
            intervalHours: checkIntervalHours.value,
            lastCheckedAt: lastCheckedAt.value,
            dismissedVersion: dismissedVersion.value,
          })
          void saveSetting(UPDATER_STATE_SETTING_KEY, payload).catch(() => {})
        }
        return
      }
      const parsed = JSON.parse(raw) as {
        intervalHours?: unknown
        lastCheckedAt?: unknown
        dismissedVersion?: unknown
      }
      if (typeof parsed.intervalHours === 'number') {
        checkIntervalHours.value = normalizeUpdateIntervalHours(parsed.intervalHours)
        writeStored(STORAGE_INTERVAL_KEY, String(checkIntervalHours.value))
      }
      if (typeof parsed.lastCheckedAt === 'number' && Number.isFinite(parsed.lastCheckedAt)) {
        lastCheckedAt.value = parsed.lastCheckedAt
        writeStored(STORAGE_LAST_CHECKED_KEY, String(parsed.lastCheckedAt))
      }
      if (typeof parsed.dismissedVersion === 'string') {
        dismissedVersion.value = parsed.dismissedVersion
        writeStored(STORAGE_DISMISSED_KEY, parsed.dismissedVersion)
      }
    } catch {
      // ignora falha fora do runtime Tauri
    }
  }

  void loadUpdaterStateFromDb()

  let autoCheckTimer: ReturnType<typeof setInterval> | null = null
  let visibilityBound = false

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

  function setCheckIntervalHours(hours: UpdateIntervalHours): void {
    const normalized = normalizeUpdateIntervalHours(hours)
    checkIntervalHours.value = normalized
    writeStored(STORAGE_INTERVAL_KEY, String(normalized))
    persistUpdaterStateToDb()
    maybeRunAutoCheck()
  }

  function recordCheckedAt(timestamp: number): void {
    lastCheckedAt.value = timestamp
    writeStored(STORAGE_LAST_CHECKED_KEY, String(timestamp))
    persistUpdaterStateToDb()
  }

  async function check(options: CheckUpdateOptions = {}): Promise<void> {
    if (checking.value || busy.value) return
    const silent = options.silent ?? false
    const nextPresentation: UpdatePresentation = options.presentation ?? (silent ? 'toast' : 'modal')

    checking.value = true
    if (!silent) {
      checkError.value = null
    }
    upToDate.value = false
    await ensureVersion()
    if (!import.meta.env.PROD) {
      recordCheckedAt(Date.now())
      upToDate.value = true
      checking.value = false
      return
    }
    try {
      const found = await checkForUpdate(UPDATE_CHECK_TIMEOUT_MS)
      recordCheckedAt(Date.now())
      if (found !== null) {
        if (
          isVersionDismissed({
            version: found.version,
            dismissedVersion: dismissedVersion.value,
            silent,
          })
        ) {
          await found.close().catch(() => {})
          return
        }
        update.value = found
        presentation.value = nextPresentation
        status.value = 'available'
      } else {
        upToDate.value = true
      }
    } catch (error) {
      if (silent) {
        console.debug('[updater] silent check failed:', error)
      } else {
        checkError.value = t('updater.checkError', { error: String(error) })
      }
    } finally {
      checking.value = false
    }
  }

  function maybeRunAutoCheck(): void {
    if (status.value !== 'idle' || checking.value || busy.value) return
    const isVisible = typeof document === 'undefined' || document.visibilityState === 'visible'
    if (
      shouldRunAutoCheck({
        now: Date.now(),
        lastCheckedAt: lastCheckedAt.value,
        intervalHours: checkIntervalHours.value,
        isVisible,
      })
    ) {
      void check({ silent: true, presentation: 'toast' })
    }
  }

  function onVisibilityOrFocus(): void {
    maybeRunAutoCheck()
  }

  function startAutoCheck(): void {
    void ensureVersion()
    maybeRunAutoCheck()
    if (!autoCheckTimer) {
      autoCheckTimer = setInterval(maybeRunAutoCheck, AUTO_CHECK_TICK_MS)
    }
    if (!visibilityBound && typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', onVisibilityOrFocus)
      window.addEventListener('focus', onVisibilityOrFocus)
      visibilityBound = true
    }
  }

  function stopAutoCheck(): void {
    if (autoCheckTimer) {
      clearInterval(autoCheckTimer)
      autoCheckTimer = null
    }
    if (visibilityBound && typeof document !== 'undefined') {
      document.removeEventListener('visibilitychange', onVisibilityOrFocus)
      window.removeEventListener('focus', onVisibilityOrFocus)
      visibilityBound = false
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

  async function dismissToast(): Promise<void> {
    if (version.value) {
      dismissedVersion.value = version.value
      writeStored(STORAGE_DISMISSED_KEY, version.value)
      persistUpdaterStateToDb()
    }
    await dismissUpdate()
  }

  function openModal(): void {
    presentation.value = 'modal'
  }

  function dismissCheckError(): void {
    checkError.value = null
  }

  return {
    status,
    presentation,
    checking,
    upToDate,
    lastCheckedAt,
    checkIntervalHours,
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
    setCheckIntervalHours,
    startAutoCheck,
    stopAutoCheck,
    check,
    install,
    restart,
    dismissUpdate,
    dismissToast,
    openModal,
    dismissCheckError,
  }
})
