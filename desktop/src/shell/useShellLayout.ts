import { computed, reactive, toRefs } from 'vue'
import { defineStore } from 'pinia'
import { fetchSettings, saveSetting, SHELL_LAYOUT_SETTING_KEY } from '../features/settings/settingsApi'

const STORAGE_KEY = 'vokia.shellLayout.v1'

export const PAGES_PLACEMENTS = ['island', 'fixed', 'subbar', 'hidden'] as const
export type PagesPlacement = (typeof PAGES_PLACEMENTS)[number]

interface ShellToggles {
  showRail: boolean
  showBreadcrumb: boolean
  showPageTitle: boolean
  showActionBar: boolean
  islandExpanded: boolean
  dockExpanded: boolean
}
export type ShellToggle = keyof ShellToggles

export interface ShellLayoutState extends ShellToggles {
  pagesPlacement: PagesPlacement
  hiddenPages: string[]
}

const TOGGLE_DEFAULTS: ShellToggles = {
  showRail: true,
  showBreadcrumb: true,
  showPageTitle: true,
  showActionBar: true,
  islandExpanded: false,
  dockExpanded: true,
}
const TOGGLE_KEYS = Object.keys(TOGGLE_DEFAULTS) as ShellToggle[]

function defaults(): ShellLayoutState {
  return { ...TOGGLE_DEFAULTS, pagesPlacement: 'island', hiddenPages: [] }
}

function parseLayout(raw: string): Partial<ShellLayoutState> {
  const parsed = JSON.parse(raw) as Partial<Record<keyof ShellLayoutState, unknown>>
  const layout: Partial<ShellLayoutState> = {}
  for (const key of TOGGLE_KEYS) {
    const value = parsed[key]
    if (typeof value === 'boolean') layout[key] = value
  }
  const placement = PAGES_PLACEMENTS.find((candidate) => candidate === parsed.pagesPlacement)
  if (placement) layout.pagesPlacement = placement
  if (Array.isArray(parsed.hiddenPages)) {
    layout.hiddenPages = parsed.hiddenPages.filter((page): page is string => typeof page === 'string')
  }
  return layout
}

function readStored(): ShellLayoutState {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    return raw ? { ...defaults(), ...parseLayout(raw) } : defaults()
  } catch {
    return defaults()
  }
}

export const useShellLayout = defineStore('shellLayout', () => {
  const state = reactive<ShellLayoutState>(readStored())
  let layoutTouched = false

  function persistLocal(): void {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
    } catch {
      // Ignora erro de armazenamento.
    }
  }

  function saveRemote(): void {
    void saveSetting(SHELL_LAYOUT_SETTING_KEY, JSON.stringify(state)).catch(() => {})
  }

  function patch(changes: Partial<ShellLayoutState>): void {
    layoutTouched = true
    Object.assign(state, changes)
    persistLocal()
    saveRemote()
  }

  async function loadFromDb(): Promise<void> {
    try {
      const raw = (await fetchSettings())[SHELL_LAYOUT_SETTING_KEY]
      if (layoutTouched) return
      if (!raw) {
        if (localStorage.getItem(STORAGE_KEY)) saveRemote()
        return
      }
      Object.assign(state, parseLayout(raw))
      persistLocal()
    } catch {
      // Ignora falha fora do runtime Tauri.
    }
  }

  void loadFromDb()

  function toggle(key: ShellToggle): void {
    patch({ [key]: !state[key] })
  }

  function togglePageVisibility(page: string): void {
    const hidden = state.hiddenPages.includes(page)
    patch({ hiddenPages: hidden ? state.hiddenPages.filter((entry) => entry !== page) : [...state.hiddenPages, page] })
  }

  const isFocusMode = computed(() => !state.showRail && !state.showPageTitle && !state.showActionBar)

  function toggleFocusMode(): void {
    const visible = isFocusMode.value
    patch({ showRail: visible, showPageTitle: visible, showActionBar: visible })
  }

  function reset(): void {
    patch(defaults())
  }

  return { ...toRefs(state), isFocusMode, patch, toggle, togglePageVisibility, toggleFocusMode, reset }
})
