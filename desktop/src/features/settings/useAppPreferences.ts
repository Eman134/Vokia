import { ref } from 'vue'
import { defineStore } from 'pinia'
import { fetchSettings, saveSetting } from './settingsApi'

export const ACTIONBAR_MODE_SETTING_KEY = 'actionbar_mode'
export const ACTIONBAR_SHOW_FLAME_SETTING_KEY = 'actionbar_show_flame'
export const ACTIONBAR_SHOW_STEPS_SETTING_KEY = 'actionbar_show_steps'
export const PROTOTYPE_ASSEMBLE_SETTING_KEY = 'prototype_assemble_animation'
export const PROTOTYPE_HELP_DISMISSED_SETTING_KEY = 'prototype_help_dismissed'
export const BALLOON_DURATION_SETTING_KEY = 'balloon_duration_sec'

export type ActionBarMode = 'auto' | 'always-open'

const DEFAULT_BALLOON_DURATION_SEC = 8
const MIN_BALLOON_DURATION_SEC = 3
const MAX_BALLOON_DURATION_SEC = 60

function parseActionBarMode(raw: string | undefined): ActionBarMode {
  return raw === 'always-open' ? 'always-open' : 'auto'
}

function parseBool(raw: string | undefined, fallback: boolean): boolean {
  if (raw === 'true') return true
  if (raw === 'false') return false
  return fallback
}

function parseDuration(raw: string | undefined): number {
  const num = Number(raw)
  if (!Number.isFinite(num)) return DEFAULT_BALLOON_DURATION_SEC
  return Math.max(MIN_BALLOON_DURATION_SEC, Math.min(MAX_BALLOON_DURATION_SEC, Math.round(num)))
}

export const useAppPreferences = defineStore('appPreferences', () => {
  const loaded = ref(false)
  const actionBarMode = ref<ActionBarMode>('auto')
  const actionBarShowFlame = ref(true)
  const actionBarShowSteps = ref(true)
  const balloonDurationSec = ref(DEFAULT_BALLOON_DURATION_SEC)
  const prototypeAssembleAnimation = ref(true)
  const prototypeHelpDismissed = ref(false)

  function hydrate(settings: Record<string, string>): void {
    actionBarMode.value = parseActionBarMode(settings[ACTIONBAR_MODE_SETTING_KEY])
    actionBarShowFlame.value = parseBool(settings[ACTIONBAR_SHOW_FLAME_SETTING_KEY], true)
    actionBarShowSteps.value = parseBool(settings[ACTIONBAR_SHOW_STEPS_SETTING_KEY], true)
    balloonDurationSec.value = parseDuration(settings[BALLOON_DURATION_SETTING_KEY])
    prototypeAssembleAnimation.value = parseBool(settings[PROTOTYPE_ASSEMBLE_SETTING_KEY], true)
    prototypeHelpDismissed.value = parseBool(settings[PROTOTYPE_HELP_DISMISSED_SETTING_KEY], false)
    loaded.value = true
  }

  async function load(): Promise<void> {
    try {
      const settings = await fetchSettings()
      hydrate(settings)
    } catch {
      // Mantém padrões.
    }
  }

  async function setActionBarMode(next: ActionBarMode): Promise<void> {
    const prev = actionBarMode.value
    actionBarMode.value = next
    try {
      await saveSetting(ACTIONBAR_MODE_SETTING_KEY, next)
    } catch (error) {
      actionBarMode.value = prev
      throw error
    }
  }

  async function setActionBarShowFlame(next: boolean): Promise<void> {
    const prev = actionBarShowFlame.value
    actionBarShowFlame.value = next
    try {
      await saveSetting(ACTIONBAR_SHOW_FLAME_SETTING_KEY, String(next))
    } catch (error) {
      actionBarShowFlame.value = prev
      throw error
    }
  }

  async function setActionBarShowSteps(next: boolean): Promise<void> {
    const prev = actionBarShowSteps.value
    actionBarShowSteps.value = next
    try {
      await saveSetting(ACTIONBAR_SHOW_STEPS_SETTING_KEY, String(next))
    } catch (error) {
      actionBarShowSteps.value = prev
      throw error
    }
  }

  async function setPrototypeAssembleAnimation(next: boolean): Promise<void> {
    const prev = prototypeAssembleAnimation.value
    prototypeAssembleAnimation.value = next
    try {
      await saveSetting(PROTOTYPE_ASSEMBLE_SETTING_KEY, String(next))
    } catch (error) {
      prototypeAssembleAnimation.value = prev
      throw error
    }
  }

  async function dismissPrototypeHelp(): Promise<void> {
    if (prototypeHelpDismissed.value) return
    prototypeHelpDismissed.value = true
    await saveSetting(PROTOTYPE_HELP_DISMISSED_SETTING_KEY, 'true')
  }

  async function setBalloonDurationSec(next: number): Promise<void> {
    const clamped = parseDuration(String(next))
    const prev = balloonDurationSec.value
    balloonDurationSec.value = clamped
    try {
      await saveSetting(BALLOON_DURATION_SETTING_KEY, String(clamped))
    } catch (error) {
      balloonDurationSec.value = prev
      throw error
    }
  }

  return {
    loaded,
    actionBarMode,
    actionBarShowFlame,
    actionBarShowSteps,
    balloonDurationSec,
    prototypeAssembleAnimation,
    setPrototypeAssembleAnimation,
    prototypeHelpDismissed,
    dismissPrototypeHelp,
    hydrate,
    load,
    setActionBarMode,
    setActionBarShowFlame,
    setActionBarShowSteps,
    setBalloonDurationSec,
  }
})
