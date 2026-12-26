import { onScopeDispose, ref, watch, type ComputedRef } from 'vue'
import { fetchCardWorkspaceOptions } from '../backlog/cardWorkspaceApi'
import { onEvent } from '../team/eventRegistry'
import type { Project } from '../projects/projectsApi'
import { checkoutGitBranch, fetchWorkspaceGitStatus, type WorkspaceDiffTotals } from './workspaceTreeApi'

const REFRESH_DELAY_MS = 800
const REMOTE_BRANCH_PREFIX = 'origin/'

// Branch e linhas alteradas de um projeto. Atualiza quando um agente termina, o backlog muda ou a janela volta ao foco.
export function useProjectGit(project: ComputedRef<Project | null>) {
  const branch = ref<string | null>(null)
  const totals = ref<WorkspaceDiffTotals | null>(null)
  const branches = ref<string[]>([])
  const switching = ref(false)
  const error = ref<string | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined

  function clear(): void {
    branch.value = null
    totals.value = null
    branches.value = []
  }

  async function refresh(): Promise<void> {
    const target = project.value
    if (!target || target.path.trim() === '') return clear()
    try {
      const status = await fetchWorkspaceGitStatus({ projectId: target.id, includeTotals: true })
      if (project.value?.id !== target.id) return
      branch.value = status.isGitRepo ? status.branch : null
      totals.value = status.totals ?? null
    } catch {
      // Pasta ausente ou sem git: as páginas aparecem sem branch nem contagem.
      if (project.value?.id === target.id) clear()
    }
  }

  function scheduleRefresh(): void {
    clearTimeout(timer)
    timer = setTimeout(() => void refresh(), REFRESH_DELAY_MS)
  }

  async function loadBranches(): Promise<void> {
    const target = project.value
    error.value = null
    if (!target || branch.value === null) return
    try {
      const options = await fetchCardWorkspaceOptions(target.id)
      if (project.value?.id === target.id) {
        branches.value = options.branches.map((item) => item.name).filter((name) => !name.startsWith(REMOTE_BRANCH_PREFIX))
      }
    } catch (cause) {
      error.value = String(cause)
    }
  }

  async function switchBranch(name: string): Promise<boolean> {
    const target = project.value
    if (!target || switching.value || name === branch.value) return false
    switching.value = true
    error.value = null
    try {
      await checkoutGitBranch({ projectId: target.id, branch: name })
      await refresh()
      return true
    } catch (cause) {
      error.value = String(cause)
      return false
    } finally {
      switching.value = false
    }
  }

  watch(
    () => project.value?.id,
    () => {
      clear()
      void refresh()
    },
    { immediate: true },
  )
  const unregister = [
    onEvent('backlog-changed', (event) => event.projectId === project.value?.id && scheduleRefresh()),
    onEvent('agent-state', (event) => event.state === 'idle' && event.projectId === project.value?.id && scheduleRefresh()),
  ]
  window.addEventListener('focus', scheduleRefresh)
  onScopeDispose(() => {
    clearTimeout(timer)
    unregister.forEach((off) => off())
    window.removeEventListener('focus', scheduleRefresh)
  })

  return { branch, totals, branches, switching, error, refresh, loadBranches, switchBranch }
}
