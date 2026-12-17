import { ref, type Ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import {
  checkoutGitBranch,
  commitGitFiles,
  fetchGitRepoSummary,
  syncGitAction,
  undoLastGitCommit,
  type GitRepoSummary,
} from '../../workspaceTree/workspaceTreeApi'
import { causeMessage } from './diffStyle'
import type { DiffScope } from './useDiffScope'

export type SyncAction = 'fetch' | 'pull' | 'push'

interface GitActionsArgs {
  scope: DiffScope
  error: Ref<string | null>
  refreshAll: () => Promise<void>
}

// Ações que mudam o repositório (commit, desfazer, sincronizar, trocar de branch) e o resumo do remoto.
export function useGitActions({ scope, error, refreshAll }: GitActionsArgs) {
  const projects = useProjects()
  const summary = ref<GitRepoSummary | null>(null)
  const commitSummary = ref('')
  const commitDescription = ref('')
  const committing = ref(false)
  const syncing = ref(false)
  const syncAction = ref<SyncAction | null>(null)
  const syncNotice = ref<string | null>(null)
  let noticeTimer: ReturnType<typeof setTimeout> | null = null

  function showSyncNotice(message: string): void {
    if (noticeTimer !== null) clearTimeout(noticeTimer)
    syncNotice.value = message
    noticeTimer = setTimeout(() => {
      syncNotice.value = null
      noticeTimer = null
    }, 3000)
  }

  // Roda a ação no projeto aberto, recarrega tudo depois e põe a falha no aviso da página.
  async function run(busy: Ref<boolean> | null, action: (projectId: number, rootPath: string | null) => Promise<unknown>): Promise<boolean> {
    const project = projects.selected
    if (!project || busy?.value) return false
    if (busy) busy.value = true
    error.value = null
    try {
      await action(project.id, scope.activeRootPath.value)
      await refreshAll()
      return true
    } catch (cause) {
      error.value = causeMessage(cause)
      return false
    } finally {
      if (busy) busy.value = false
    }
  }

  async function loadSummary(): Promise<void> {
    const project = projects.selected
    if (!project) {
      summary.value = null
      return
    }
    try {
      summary.value = await fetchGitRepoSummary({ projectId: project.id, rootPath: scope.activeRootPath.value })
    } catch {
      // Sem resumo, a página só esconde os botões de sincronizar.
      summary.value = null
    }
  }

  async function commit(paths: string[]): Promise<void> {
    const title = commitSummary.value.trim()
    if (!title || paths.length === 0) return
    const done = await run(committing, (projectId, rootPath) =>
      commitGitFiles({ projectId, rootPath, paths, summary: title, description: commitDescription.value.trim() || null }),
    )
    if (!done) return
    commitSummary.value = ''
    commitDescription.value = ''
  }

  function undoLastCommit(): Promise<boolean> {
    return run(committing, (projectId, rootPath) => undoLastGitCommit({ projectId, rootPath }))
  }

  async function sync(action: SyncAction): Promise<boolean> {
    syncAction.value = action
    syncNotice.value = null
    try {
      const result = await run(syncing, async (projectId, rootPath) => {
        const output = await syncGitAction({ projectId, rootPath, action })
        return output
      })
      if (result) showSyncNotice(action)
      return result
    } finally {
      syncAction.value = null
    }
  }

  function switchBranch(branch: string): Promise<boolean> {
    if (!branch) return Promise.resolve(false)
    return run(null, (projectId, rootPath) => checkoutGitBranch({ projectId, rootPath, branch }))
  }

  return { summary, commitSummary, commitDescription, committing, syncing, syncAction, syncNotice, loadSummary, commit, undoLastCommit, sync, switchBranch }
}

export type GitActions = ReturnType<typeof useGitActions>
