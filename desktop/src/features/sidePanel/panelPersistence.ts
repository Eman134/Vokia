import type { OpenTabsSnapshot } from '../workspaceTree/store/useOpenFiles'
import { TERMINAL_TAB_KEY } from '../workspaceTree/store/panelTabs'

export interface PanelSnapshot extends OpenTabsSnapshot {
  shown: boolean
}

export const EMPTY_PANEL_SNAPSHOT: PanelSnapshot = { tabs: [], pinned: [], active: null, roots: {}, shown: false }

export function panelStorageKey(projectId: number): string {
  return `vokia.sidePanel.tabs.${projectId}`
}

const strings = (value: unknown): string[] => (Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [])

// A aba de terminal é global e tem persistência própria nos terminais: nunca vai no conjunto de um projeto.
export function serializePanel(snapshot: PanelSnapshot): string {
  const tabs = snapshot.tabs.filter((tab) => tab !== TERMINAL_TAB_KEY)
  const active = snapshot.active && tabs.includes(snapshot.active) ? snapshot.active : null
  return JSON.stringify({ ...snapshot, tabs, active })
}

export function parsePanel(raw: string | null): PanelSnapshot {
  if (!raw) return EMPTY_PANEL_SNAPSHOT
  let data: Partial<Record<keyof PanelSnapshot, unknown>>
  try {
    data = JSON.parse(raw) ?? {}
  } catch {
    return EMPTY_PANEL_SNAPSHOT
  }
  const tabs = [...new Set(strings(data.tabs))].filter((tab) => tab !== TERMINAL_TAB_KEY)
  const roots = Object.entries(typeof data.roots === 'object' && data.roots ? data.roots : {})
  return {
    tabs,
    pinned: strings(data.pinned).filter((tab) => tabs.includes(tab)),
    active: typeof data.active === 'string' && tabs.includes(data.active) ? data.active : null,
    roots: Object.fromEntries(roots.filter((entry): entry is [string, string] => typeof entry[1] === 'string' && tabs.includes(entry[0]))),
    shown: data.shown === true,
  }
}
