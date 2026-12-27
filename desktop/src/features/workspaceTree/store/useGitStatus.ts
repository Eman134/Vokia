import { computed, ref, type Ref } from 'vue'
import { fetchWorkspaceGitStatus, type WorkspaceGitFileStatus } from '../workspaceTreeApi'
import { workspaceTarget, type WorkspaceContext } from './workspaceContext'

// Status do git da raiz ativa e as pastas que contêm arquivos alterados (para marcar na árvore).
export function useGitStatus(context: WorkspaceContext, otherRoots?: Ref<string[]>) {
  const isGitRepo = ref(false)
  const branch = ref<string | null>(null)
  const gitEntries = ref<{ path: string; status: WorkspaceGitFileStatus }[]>([])
  const rootsWithDiffs = ref<Set<string>>(new Set())
  // Sobe a cada leitura: editar de novo um arquivo já alterado não muda a lista, mas muda o diff dele.
  const revision = ref(0)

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
  const hasAnyDiffs = computed(() => changedCount.value > 0 || rootsWithDiffs.value.size > 0)

  function clear(): void {
    isGitRepo.value = false
    branch.value = null
    gitEntries.value = []
    rootsWithDiffs.value = new Set()
  }

  async function refreshGitStatus(): Promise<void> {
    const target = workspaceTarget(context)
    if (!target) {
      clear()
      return
    }
    try {
      const extras = otherRoots?.value ?? []
      const [status, extraResults] = await Promise.all([
        fetchWorkspaceGitStatus(target),
        Promise.all(
          extras.map(async (rootPath) => {
            try {
              const res = await fetchWorkspaceGitStatus({ projectId: target.projectId, rootPath })
              return res.entries.length > 0 ? rootPath : null
            } catch {
              return null
            }
          }),
        ),
      ])
      isGitRepo.value = status.isGitRepo
      branch.value = status.branch
      gitEntries.value = status.entries
      const nextDiffs = new Set<string>()
      if (status.entries.length > 0) nextDiffs.add(target.rootPath)
      for (const path of extraResults) {
        if (path) nextDiffs.add(path)
      }
      rootsWithDiffs.value = nextDiffs
      revision.value += 1
    } catch {
      // Mantém o último estado conhecido em caso de falha pontual.
    }
  }

  return { isGitRepo, branch, gitEntries, gitStatusByPath, changedFolders, changedCount, rootsWithDiffs, hasAnyDiffs, revision, refreshGitStatus, clear }
}
