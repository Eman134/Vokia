import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { invoke } from '@tauri-apps/api/core'
import { useFeed } from '../team/useFeed'
import { usePtyTerminals } from '../terminal/usePtyTerminals'
import { AWAKE_CONFIG_SETTING_KEY, fetchSettings, saveSetting } from '../settings/settingsApi'
import { hasActiveAwakeTasks } from './awakeTasks'

export type AwakeMode = 'off' | 'tasks' | 'full' | 'timed'

export const AWAKE_PRESET_MINUTES = [15, 30, 60, 120] as const

const STORAGE_KEY = 'vokia.awake.v1'

interface StoredAwake {
  mode?: string
  timedMinutes?: number
  expiresAt?: number | null
}

interface ParsedAwake {
  mode: AwakeMode
  timedMinutes: number
  expiresAt: number | null
}

function parseStored(raw: string | undefined | null, now = Date.now()): ParsedAwake | null {
  if (!raw) return null
  try {
    const parsed = JSON.parse(raw) as StoredAwake
    const timedMinutes =
      typeof parsed.timedMinutes === 'number' && parsed.timedMinutes >= 1 && parsed.timedMinutes <= 1440
        ? Math.round(parsed.timedMinutes)
        : 30
    const rawExpires =
      typeof parsed.expiresAt === 'number' && Number.isFinite(parsed.expiresAt) ? parsed.expiresAt : null
    if (parsed.mode === 'timed') {
      if (rawExpires !== null && rawExpires > now) {
        return { mode: 'timed', timedMinutes, expiresAt: rawExpires }
      }
      return { mode: 'off', timedMinutes, expiresAt: null }
    }
    const mode: AwakeMode =
      parsed.mode === 'tasks' || parsed.mode === 'full' ? parsed.mode : 'off'
    return { mode, timedMinutes, expiresAt: null }
  } catch {
    return null
  }
}

function loadLocalStored(): ParsedAwake {
  try {
    return parseStored(window.localStorage.getItem(STORAGE_KEY)) ?? {
      mode: 'off',
      timedMinutes: 30,
      expiresAt: null,
    }
  } catch {
    return { mode: 'off', timedMinutes: 30, expiresAt: null }
  }
}

function serializeAwake(mode: AwakeMode, timedMinutes: number, expiresAt: number | null): string {
  return JSON.stringify({
    mode,
    timedMinutes,
    expiresAt: mode === 'timed' ? expiresAt : null,
  })
}

function saveLocalStored(payload: string): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, payload)
  } catch {
    // ignora falha de persistência local
  }
}

function saveStored(mode: AwakeMode, timedMinutes: number, expiresAt: number | null): void {
  const payload = serializeAwake(mode, timedMinutes, expiresAt)
  saveLocalStored(payload)
  void saveSetting(AWAKE_CONFIG_SETTING_KEY, payload).catch(() => {
    // ignora falha ao persistir no banco (ex.: fora do runtime Tauri)
  })
}

export function formatAwakeRemaining(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds))
  if (safe < 60) return `${safe}s`
  const totalMinutes = Math.ceil(safe / 60)
  const hours = Math.floor(totalMinutes / 60)
  const minutes = totalMinutes % 60
  if (hours > 0) {
    return minutes > 0 ? `${hours}h${String(minutes).padStart(2, '0')}m` : `${hours}h`
  }
  return `${minutes}m`
}

export const useAwake = defineStore('awake', () => {
  const initial = loadLocalStored()
  const mode = ref<AwakeMode>(initial.mode)
  const timedMinutes = ref<number>(initial.timedMinutes)
  const expiresAt = ref<number | null>(initial.expiresAt)
  const nowMs = ref<number>(Date.now())
  const lastError = ref<string | null>(null)
  const feed = useFeed()
  const ptyTerminals = usePtyTerminals()
  let userTouched = false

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
        saveStored(mode.value, timedMinutes.value, expiresAt.value)
      }
    }, 1000)
  }

  if (mode.value === 'timed' && expiresAt.value !== null) {
    ensureTicker()
  }

  async function loadFromDb(): Promise<void> {
    try {
      const settings = await fetchSettings()
      if (userTouched) return
      const raw = settings[AWAKE_CONFIG_SETTING_KEY]
      const parsed = parseStored(raw)
      if (!parsed) {
        // Migra configuração já existente no localStorage para o banco.
        if (mode.value !== 'off' || timedMinutes.value !== 30) {
          saveStored(mode.value, timedMinutes.value, expiresAt.value)
        }
        return
      }
      mode.value = parsed.mode
      timedMinutes.value = parsed.timedMinutes
      expiresAt.value = parsed.expiresAt
      nowMs.value = Date.now()
      if (parsed.mode === 'timed' && parsed.expiresAt !== null) {
        ensureTicker()
      } else {
        stopTicker()
      }
      saveLocalStored(serializeAwake(parsed.mode, parsed.timedMinutes, parsed.expiresAt))
    } catch {
      // ignora falha fora do runtime Tauri
    }
  }

  void loadFromDb()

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

  const hasActiveTasks = computed(() =>
    hasActiveAwakeTasks({
      pendingAgentCount: feed.pendingAgents.length,
      ptySessions: ptyTerminals.sessions,
    }),
  )

  const isAsserting = computed(() => {
    if (mode.value === 'full') return true
    if (mode.value === 'tasks') return hasActiveTasks.value
    if (mode.value === 'timed') return remainingSeconds.value > 0
    return false
  })

  function setMode(nextMode: AwakeMode, minutes?: number): void {
    userTouched = true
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
    saveStored(mode.value, timedMinutes.value, expiresAt.value)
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
