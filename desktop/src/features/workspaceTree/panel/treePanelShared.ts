import type { InjectionKey, Ref } from 'vue'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { WorkspaceGitFileStatus } from '../workspaceTreeApi'

export interface TreeMenuTarget {
  path: string
  isDir: boolean
}

export type OpenTreeContextMenu = (event: MouseEvent, target: TreeMenuTarget) => void

// Árvore, lista de alterados e editores abertos compartilham o menu de contexto e o contêiner da navegação por teclado.
export const OPEN_TREE_CONTEXT_MENU: InjectionKey<OpenTreeContextMenu> = Symbol('openTreeContextMenu')
export const TREE_LIST_CONTAINER: InjectionKey<Ref<HTMLElement | undefined>> = Symbol('treeListContainer')

// Letras do git: iguais em qualquer idioma.
export const STATUS_BADGE: Record<WorkspaceGitFileStatus, { letter: string; className: string }> = {
  modified: { letter: 'M', className: 'text-warn' },
  added: { letter: 'A', className: 'text-ok' },
  untracked: { letter: 'U', className: 'text-ok' },
  deleted: { letter: 'D', className: 'text-danger' },
  renamed: { letter: 'R', className: 'text-accent' },
}

const LIST_NAV_KEYS = new Set(['ArrowDown', 'ArrowUp', 'Home', 'End'])

export function isListNavKey(key: string): boolean {
  return LIST_NAV_KEYS.has(key)
}

export const ICON_BTN_CLASSES = `inline-flex size-6.5 cursor-pointer items-center justify-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
export const ICON_BTN_ACTIVE_CLASSES = 'bg-accent-soft text-accent'
export const ICON_STROKE = { fill: 'none', stroke: 'currentColor', 'stroke-width': '1.5', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' } as const

// O menu de contexto é teleportado para o body: clicar nele não é "clique fora" do painel.
export const TREE_MENU_SELECTOR = '[data-testid="workspace-tree-context-menu"]'
