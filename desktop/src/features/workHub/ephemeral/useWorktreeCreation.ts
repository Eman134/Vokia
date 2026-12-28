import { ref, watch } from 'vue'
import { createProjectWorktree } from '../../backlog/cardWorkspaceApi'
import type { SelectedGitRef } from './gitRefs'

interface WorktreeCreationParams {
  projectId: () => number | null
  select: (ref: SelectedGitRef) => void
  refresh: () => Promise<void>
}

type CreationRequest = NonNullable<Parameters<typeof createProjectWorktree>[1]>

export function useWorktreeCreation({ projectId, select, refresh }: WorktreeCreationParams) {
  const creating = ref(false)
  const error = ref<string | null>(null)

  watch(projectId, () => (error.value = null))

  async function create(request: CreationRequest): Promise<boolean> {
    const target = projectId()
    if (target === null || creating.value) return false
    creating.value = true
    error.value = null
    try {
      const created = await createProjectWorktree(target, request)
      // O preparo pode demorar: a escolha não vale para o projeto aberto no meio do caminho.
      if (projectId() !== target) return false
      select({ label: created.branch, path: created.path, kind: 'worktree', base: created.branch })
      await refresh()
      return true
    } catch (failure) {
      if (projectId() === target) error.value = String(failure)
      return false
    } finally {
      creating.value = false
    }
  }

  return { creating, error, create }
}
