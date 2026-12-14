import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { invoke } from '@tauri-apps/api/core'
import { useFeed } from '../team/useFeed'

export type AwakeMode = 'off' | 'tasks' | 'full' | 'timed'

export const AWAKE_PRESET_MINUTES = [15, 30, 60, 120] as const

const STORAGE_KEY = 'vokia.awake.v1'

interface StoredAwake {
  mode?: string
  timedMinutes?: number
}

function loadStored(): { mode: AwakeMode; timedMinutes: number } {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (!raw) return { mode: 'off', timedMinutes: 30 }
    const parsed = JSON.parse(raw) as StoredAwake
    const mode: AwakeMode =
      parsed.mode === 'tasks' || parsed.mode === 'full' ? parsed.mode : 'off'
    const timedMinutes =
      typeof parsed.timedMinutes === 'number' && parsed.timedMinutes >= 1 && parsed.timedMinutes <= 1440
        ? Math.round(parsed.timedMinutes)
        : 30
    return { mode, timedMinutes }
  } catch {
    return { mode: 'off', timedMinutes: 30 }
  }
}

function saveStored(mode: AwakeMode, timedMinutes: number): void {
  try {
    const persistedMode = mode === 'timed' ? 'off' : mode
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ mode: persistedMode, timedMinutes }))
  } catch {
    // ignora falha de persistência local
  }
}

export function formatAwakeRemaining(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds))
  if (safe < 60) return `${safe}s`
  const hours = Math.floor(safe / 3600)
  const minutes = Math.ceil((safe % 3600) / 60)
  if (hours > 0) {
    return minutes > 0 && minutes < 60 ? `${hours}h${String(minutes).padStart(2, '0')}m` : `${hours}h`
  }
  return `${minutes}m`
}

export const useAwake = defineStore('awake', () => {
  const initial = loadStored()
  const mode = ref<AwakeMode>(initial.mode)
  const timedMinutes = ref<number>(initial.timedMinutes)
  const expiresAt = ref<number | null>(null)
  const nowMs = ref<number>(Date.now())
  const lastError = ref<string | null>(null)
  const feed = useFeed()

  let ticker: ReturnType<typeof setInterval> | null = null

  function stopTicker(): void {
    if (ticker !== null) {
      clearInterval(ticker)
      ticker = null
    }
  }

  function ensureTicker(): void {
    if (ticker !== null) return
    ticker = setInterval(() => {
      nowMs.value = Date.now()
      if (mode.value === 'timed' && expiresAt.value !== null && nowMs.value >= expiresAt.value) {
        mode.value = 'off'
        expiresAt.value = null
        stopTicker()
        saveStored(mode.value, timedMinutes.value)
      }
    }, 1000)
  }

  onScopeDispose(() => {
    stopTicker()
  })

  const remainingSeconds = computed(() => {
    if (mode.value !== 'timed' || expiresAt.value === null) return 0
    return Math.max(0, Math.ceil((expiresAt.value - nowMs.value) / 1000))
  })

  const remainingLabel = computed(() =>
    mode.value === 'timed' && remainingSeconds.value > 0 ? formatAwakeRemaining(remainingSeconds.value) : null,
  )

  const hasActiveTasks = computed(() => feed.pendingAgents.length > 0)

  const isAsserting = computed(() => {
    if (mode.value === 'full') return true
    if (mode.value === 'tasks') return hasActiveTasks.value
    if (mode.value === 'timed') return remainingSeconds.value > 0
    return false
  })

  function setMode(nextMode: AwakeMode, minutes?: number): void {
    if (typeof minutes === 'number' && Number.isFinite(minutes)) {
      timedMinutes.value = Math.min(1440, Math.max(1, Math.round(minutes)))
    }
    mode.value = nextMode
    if (nextMode === 'timed') {
      nowMs.value = Date.now()
      expiresAt.value = nowMs.value + timedMinutes.value * 60_000
      ensureTicker()
    } else {
      expiresAt.value = null
      stopTicker()
    }
    saveStored(mode.value, timedMinutes.value)
  }

  let lastSent: boolean | null = null
  watch(
    isAsserting,
    async (active) => {
      if (lastSent === active) return
      lastSent = active
      try {
        lastError.value = null
        await invoke<boolean>('set_awake_assertion', { active })
      } catch (cause) {
        lastError.value = cause instanceof Error ? cause.message : String(cause)
      }
    },
    { immediate: true },
  )

  return {
    mode,
    timedMinutes,
    remainingSeconds,
    remainingLabel,
    hasActiveTasks,
    isAsserting,
    lastError,
    setMode,
  }
})
