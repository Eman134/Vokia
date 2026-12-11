import { computed, ref } from 'vue'
import { defineStore } from 'pinia'

const STORAGE_KEY = 'vokia.shellLayout.v1'

export interface ShellLayoutState {
  showRail: boolean
  showBreadcrumb: boolean
  showPageTitle: boolean
  showConversationSidebar: boolean
  showFilesEdgeTab: boolean
  showActionBar: boolean
}

const DEFAULTS: ShellLayoutState = {
  showRail: true,
  showBreadcrumb: true,
  showPageTitle: true,
  showConversationSidebar: true,
  showFilesEdgeTab: true,
  showActionBar: true,
}

function readStored(): ShellLayoutState {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return { ...DEFAULTS }
    const parsed = JSON.parse(raw) as Partial<ShellLayoutState>
    return {
      showRail: typeof parsed.showRail === 'boolean' ? parsed.showRail : DEFAULTS.showRail,
      showBreadcrumb: typeof parsed.showBreadcrumb === 'boolean' ? parsed.showBreadcrumb : DEFAULTS.showBreadcrumb,
      showPageTitle: typeof parsed.showPageTitle === 'boolean' ? parsed.showPageTitle : DEFAULTS.showPageTitle,
      showConversationSidebar:
        typeof parsed.showConversationSidebar === 'boolean'
          ? parsed.showConversationSidebar
          : DEFAULTS.showConversationSidebar,
      showFilesEdgeTab:
        typeof parsed.showFilesEdgeTab === 'boolean' ? parsed.showFilesEdgeTab : DEFAULTS.showFilesEdgeTab,
      showActionBar: typeof parsed.showActionBar === 'boolean' ? parsed.showActionBar : DEFAULTS.showActionBar,
    }
  } catch {
    return { ...DEFAULTS }
  }
}

export const useShellLayout = defineStore('shellLayout', () => {
  const initial = readStored()
  const showRail = ref(initial.showRail)
  const showBreadcrumb = ref(initial.showBreadcrumb)
  const showPageTitle = ref(initial.showPageTitle)
  const showConversationSidebar = ref(initial.showConversationSidebar)
  const showFilesEdgeTab = ref(initial.showFilesEdgeTab)
  const showActionBar = ref(initial.showActionBar)

  function persist(): void {
    try {
      const payload: ShellLayoutState = {
        showRail: showRail.value,
        showBreadcrumb: showBreadcrumb.value,
        showPageTitle: showPageTitle.value,
        showConversationSidebar: showConversationSidebar.value,
        showFilesEdgeTab: showFilesEdgeTab.value,
        showActionBar: showActionBar.value,
      }
      localStorage.setItem(STORAGE_KEY, JSON.stringify(payload))
    } catch {
      // Ignora erro de armazenamento.
    }
  }

  function toggle(key: keyof ShellLayoutState): void {
    const map = {
      showRail,
      showBreadcrumb,
      showPageTitle,
      showConversationSidebar,
      showFilesEdgeTab,
      showActionBar,
    }
    map[key].value = !map[key].value
    persist()
  }

  function set<K extends keyof ShellLayoutState>(key: K, value: ShellLayoutState[K]): void {
    const map = {
      showRail,
      showBreadcrumb,
      showPageTitle,
      showConversationSidebar,
      showFilesEdgeTab,
      showActionBar,
    }
    map[key].value = value
    persist()
  }

  const isFocusMode = computed(
    () => !showRail.value && !showPageTitle.value && !showConversationSidebar.value && !showActionBar.value,
  )

  function toggleFocusMode(): void {
    const next = !isFocusMode.value
    showRail.value = !next
    showPageTitle.value = !next
    showConversationSidebar.value = !next
    showActionBar.value = !next
    persist()
  }

  function reset(): void {
    showRail.value = DEFAULTS.showRail
    showBreadcrumb.value = DEFAULTS.showBreadcrumb
    showPageTitle.value = DEFAULTS.showPageTitle
    showConversationSidebar.value = DEFAULTS.showConversationSidebar
    showFilesEdgeTab.value = DEFAULTS.showFilesEdgeTab
    showActionBar.value = DEFAULTS.showActionBar
    persist()
  }

  return {
    showRail,
    showBreadcrumb,
    showPageTitle,
    showConversationSidebar,
    showFilesEdgeTab,
    showActionBar,
    isFocusMode,
    toggle,
    set,
    toggleFocusMode,
    reset,
  }
})
