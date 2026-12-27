import { ref, type Ref } from 'vue'
import { fetchCardWorkspaceOptions, type WorktreeEntry } from '../../backlog/cardWorkspaceApi'

// Lista real de worktrees do repositório (`git worktree list`) para o seletor do painel.
export function useProjectWorktrees(projectId: Ref<number | null>) {
  const gitWorktrees = ref<WorktreeEntry[]>([])
  let seq = 0

  function clear(): void {
    seq += 1
    gitWorktrees.value = []
  }

  async function refreshWorktrees(): Promise<void> {
    const id = projectId.value
    if (id === null) {
      clear()
      return
    }
    const token = ++seq
    try {
      const options = await fetchCardWorkspaceOptions(id)
      if (token !== seq) return
      gitWorktrees.value = options.isGitRepo ? options.worktrees : []
    } catch {
      // Mantém a última lista conhecida em caso de falha pontual.
    }
  }

  return { gitWorktrees, refreshWorktrees, clear }
}
