import { ref, type Ref } from 'vue'
import { listWorkspaceDir, type WorkspaceDirEntry } from '../workspaceTreeApi'
import { workspaceTarget, type WorkspaceContext } from './workspaceContext'

function withItem(set: Set<string>, item: string, present: boolean): Set<string> {
  const next = new Set(set)
  if (present) next.add(item)
  else next.delete(item)
  return next
}

function isMissingDirError(error: unknown): boolean {
  const message = String(error).toLowerCase()
  return (
    message.includes('os error 2') ||
    message.includes('enoent') ||
    message.includes('no such file') ||
    message.includes('cannot find') ||
    message.includes('não pode encontrar')
  )
}

// Pastas carregadas sob demanda: só as expandidas são lidas, e o recarregamento repete exatamente essas.
export function useTreeDirectories(
  context: WorkspaceContext,
  showHidden: Ref<boolean>,
  onRootMissing?: (rootPath: string) => boolean,
) {
  const childrenByDir = ref<Record<string, WorkspaceDirEntry[]>>({})
  const expandedDirs = ref<Set<string>>(new Set())
  const loadingDirs = ref<Set<string>>(new Set())
  const dirError = ref<string | null>(null)

  async function loadDir(relativePath = ''): Promise<void> {
    const target = workspaceTarget(context)
    if (!target) return
    // Reler uma pasta já listada é silencioso: o pulso trocaria o selo dela a cada atualização de fundo.
    const firstLoad = !(relativePath in childrenByDir.value)
    if (firstLoad) loadingDirs.value = withItem(loadingDirs.value, relativePath, true)
    try {
      const entries = await listWorkspaceDir({ ...target, relativePath, showHidden: showHidden.value })
      childrenByDir.value = { ...childrenByDir.value, [relativePath]: entries }
      dirError.value = null
    } catch (error) {
      if (relativePath === '' && isMissingDirError(error) && onRootMissing?.(target.rootPath)) {
        dirError.value = null
        return
      }
      if (relativePath !== '' && isMissingDirError(error)) return forgetDir(relativePath)
      dirError.value = String(error)
    } finally {
      if (firstLoad) loadingDirs.value = withItem(loadingDirs.value, relativePath, false)
    }
  }

  // Pasta expandida que sumiu do disco sai da árvore sozinha, sem trocar a lista inteira por um erro.
  function forgetDir(relativePath: string): void {
    expandedDirs.value = withItem(expandedDirs.value, relativePath, false)
    const { [relativePath]: _removed, ...remaining } = childrenByDir.value
    childrenByDir.value = remaining
  }

  async function toggleDir(relativePath: string): Promise<void> {
    const expanding = !expandedDirs.value.has(relativePath)
    expandedDirs.value = withItem(expandedDirs.value, relativePath, expanding)
    if (expanding && !(relativePath in childrenByDir.value)) await loadDir(relativePath)
  }

  function loadedDirs(): string[] {
    return ['', ...expandedDirs.value]
  }

  function reset(): void {
    childrenByDir.value = {}
    expandedDirs.value = new Set()
    dirError.value = null
  }

  return { childrenByDir, expandedDirs, loadingDirs, dirError, loadDir, toggleDir, loadedDirs, reset }
}
