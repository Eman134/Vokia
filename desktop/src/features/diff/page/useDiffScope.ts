import { computed, ref } from 'vue'
import { useNavigation } from '../../../shell/useNavigation'
import { fetchCardWorkspaceOptions, type CardWorkspaceOptions } from '../../backlog/cardWorkspaceApi'
import { useProjects } from '../../projects/useProjects'
import type { DiffTarget } from '../../sidePanel/useSidePanel'
import { normalizeWorktreePath } from '../../workspaceTree/worktreeScope'

// Escopo do diff: qual worktree e quais refs de base e alvo a página compara.
export function useDiffScope() {
  const projects = useProjects()
  const navigation = useNavigation()
  const options = ref<CardWorkspaceOptions | null>(null)
  const rootPath = ref<string | null>(null)
  const baseRef = ref('')
  const targetRef = ref('')

  const matchesPath = (a: string, b: string | null) => b !== null && normalizeWorktreePath(a) === normalizeWorktreePath(b)
  const worktree = computed(() => options.value?.worktrees.find((wt) => matchesPath(wt.path, rootPath.value)) ?? null)
  const activeRootPath = computed(() => rootPath.value || null)
  const activeBaseRef = computed(() => baseRef.value.trim() || null)
  const activeTargetRef = computed(() => targetRef.value.trim() || null)
  const localBranches = computed(() => options.value?.branches.filter((item) => !item.name.startsWith('origin/')) ?? [])
  const extraWorktrees = computed(() => options.value?.worktrees.filter((item) => !item.isMain) ?? [])

  async function loadOptions(): Promise<void> {
    const project = projects.selected
    if (!project) {
      options.value = null
      return
    }
    try {
      const loaded = await fetchCardWorkspaceOptions(project.id)
      if (projects.selected?.id !== project.id) return
      options.value = loaded
      if (rootPath.value && !options.value.worktrees.some((wt) => matchesPath(wt.path, rootPath.value))) rootPath.value = null
    } catch {
      if (projects.selected?.id !== project.id) return
      // Sem worktrees e branches a página ainda mostra o diff do diretório principal.
      options.value = null
    }
  }

  function reset(): void {
    rootPath.value = null
    baseRef.value = ''
    targetRef.value = ''
  }

  function applyTarget(pending: DiffTarget | null): void {
    if (!pending) return
    if (pending.rootPath !== undefined) rootPath.value = pending.rootPath ?? null
    if (pending.baseRef !== undefined) baseRef.value = pending.baseRef ?? ''
    if (pending.targetRef !== undefined) targetRef.value = pending.targetRef ?? ''
  }

  return {
    options,
    rootPath,
    baseRef,
    targetRef,
    worktree,
    activeRootPath,
    activeBaseRef,
    activeTargetRef,
    localBranches,
    extraWorktrees,
    loadOptions,
    reset,
    applyTarget,
    applyPendingTarget: () => applyTarget(navigation.takePendingDiffTarget()),
  }
}

export type DiffScope = ReturnType<typeof useDiffScope>
