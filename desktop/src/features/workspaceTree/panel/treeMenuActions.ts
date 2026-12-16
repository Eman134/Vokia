import type { useWorkspaceTree } from '../useWorkspaceTree'

type WorkspaceTree = ReturnType<typeof useWorkspaceTree>

export type TreeMenuAction = 'open' | 'openFull' | 'openExternal' | 'reveal' | 'copyPath' | 'copyRelative' | 'toggleDir' | 'refreshDir' | 'pinTab' | 'closeTab'

async function copyText(value: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(value)
  } catch {
    // Sem permissão de área de transferência a cópia é ignorada.
  }
}

const ACTIONS: Record<TreeMenuAction, (tree: WorkspaceTree, path: string) => unknown> = {
  open: (tree, path) => tree.openFromTree(path),
  openFull: async (tree, path) => {
    await tree.openFromTree(path)
    tree.setEditorLayout('full')
  },
  openExternal: (tree, path) => tree.openExternalPath(path),
  reveal: (tree, path) => tree.revealPath(path),
  copyPath: (tree, path) => copyText(tree.absolutePathOf(path)),
  copyRelative: (_tree, path) => copyText(path),
  toggleDir: (tree, path) => tree.toggleDir(path),
  refreshDir: (tree, path) => tree.loadDir(path),
  pinTab: (tree, path) => tree.togglePinTab(path),
  closeTab: (tree, path) => tree.closeOpenFile(path),
}

export async function runTreeMenuAction(tree: WorkspaceTree, action: TreeMenuAction, path: string): Promise<void> {
  await ACTIONS[action](tree, path)
}
