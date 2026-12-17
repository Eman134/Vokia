import type { useWorkspaceTree } from '../useWorkspaceTree'
import type { TreeMenuTarget } from './treePanelShared'

type WorkspaceTree = ReturnType<typeof useWorkspaceTree>

export type TreeMenuAction = 'open' | 'openFull' | 'openExternal' | 'reveal' | 'copyPath' | 'copyRelative' | 'toggleDir' | 'refreshDir' | 'pinTab' | 'closeTab' | 'delete'

async function copyText(value: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(value)
  } catch {
    // Sem permissão de área de transferência a cópia é ignorada.
  }
}

const ACTIONS: Record<TreeMenuAction, (tree: WorkspaceTree, target: TreeMenuTarget) => unknown> = {
  open: (tree, { path }) => tree.openFromTree(path),
  openFull: async (tree, { path }) => {
    await tree.openFromTree(path)
    tree.setEditorLayout('full')
  },
  openExternal: (tree, { path, rootPath }) => tree.openExternalPath(path, rootPath),
  reveal: (tree, { path, rootPath }) => tree.revealPath(path, rootPath),
  copyPath: (tree, { path, rootPath }) => copyText(tree.absolutePathOf(path, rootPath)),
  copyRelative: (_tree, { path }) => copyText(path),
  toggleDir: (tree, { path }) => tree.toggleDir(path),
  refreshDir: (tree, { path }) => tree.loadDir(path),
  pinTab: (tree, { path }) => tree.togglePinTab(path),
  closeTab: (tree, { path }) => tree.closeOpenFile(path),
  delete: (tree, { path, rootPath }) => tree.deleteFile(path, rootPath),
}

export async function runTreeMenuAction(tree: WorkspaceTree, action: TreeMenuAction, target: TreeMenuTarget): Promise<void> {
  await ACTIONS[action](tree, target)
}
