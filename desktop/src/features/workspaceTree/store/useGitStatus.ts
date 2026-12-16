import { computed, ref } from 'vue'
import { fetchWorkspaceGitStatus, type WorkspaceGitFileStatus } from '../workspaceTreeApi'
import { workspaceTarget, type WorkspaceContext } from './workspaceContext'

// Status do git da raiz ativa e as pastas que contêm arquivos alterados (para marcar na árvore).
export function useGitStatus(context: WorkspaceContext) {
  const isGitRepo = ref(false)
  const branch = ref<string | null>(null)
  const gitEntries = ref<{ path: string; status: WorkspaceGitFileStatus }[]>([])

  const gitStatusByPath = computed(() => new Map(gitEntries.value.map((entry) => [entry.path, entry.status])))
  const changedFolders = computed(() => {
    const dirs = new Set<string>()
    for (const entry of gitEntries.value) {
      const parts = entry.path.split('/')
      for (let depth = 1; depth < parts.length; depth++) dirs.add(parts.slice(0, depth).join('/'))
    }
    return dirs
  })
  const changedCount = computed(() => gitEntries.value.length)

  function clear(): void {
    isGitRepo.value = false
    branch.value = null
    gitEntries.value = []
  }

  async function refreshGitStatus(): Promise<void> {
    const target = workspaceTarget(context)
    if (!target) {
      clear()
      return
    }
    try {
      const status = await fetchWorkspaceGitStatus(target)
      isGitRepo.value = status.isGitRepo
      branch.value = status.branch
      gitEntries.value = status.entries
    } catch {
      // Mantém o último estado conhecido em caso de falha pontual.
    }
  }

  return { isGitRepo, branch, gitEntries, gitStatusByPath, changedFolders, changedCount, refreshGitStatus, clear }
}
