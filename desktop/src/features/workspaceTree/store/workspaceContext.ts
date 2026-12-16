import type { ComputedRef } from 'vue'

// Projeto e raiz (projeto ou worktree) em que a árvore está; toda chamada ao backend precisa dos dois.
export interface WorkspaceContext {
  projectId: ComputedRef<number | null>
  activeRoot: ComputedRef<string>
}

export interface WorkspaceTarget {
  projectId: number
  rootPath: string
}

export function workspaceTarget({ projectId, activeRoot }: WorkspaceContext): WorkspaceTarget | null {
  const id = projectId.value
  const root = activeRoot.value
  return id === null || !root ? null : { projectId: id, rootPath: root }
}

export function absolutePathIn(root: string, relativePath: string): string {
  if (!root) return relativePath
  const separator = root.includes('\\') ? '\\' : '/'
  const cleanRoot = root.replace(/[\\/]+$/, '')
  const cleanRelative = relativePath.replace(/^[\\/]+/, '').replace(/\//g, separator)
  return `${cleanRoot}${separator}${cleanRelative}`
}
