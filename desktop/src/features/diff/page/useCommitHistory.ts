import { ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import { fetchGitCommitFilesDiff, fetchGitCommitHistory, type GitCommitNode, type WorkspaceGitEntry } from '../../workspaceTree/workspaceTreeApi'
import type { DiffScope } from './useDiffScope'
import type { DiffViewer } from './useDiffViewer'

const HISTORY_LIMIT = 60

// Aba de histórico: lista de commits e os arquivos do commit escolhido.
export function useCommitHistory(scope: DiffScope, viewer: DiffViewer) {
  const projects = useProjects()
  const commits = ref<GitCommitNode[]>([])
  const loading = ref(false)
  const selectedSha = ref<string | null>(null)
  const files = ref<WorkspaceGitEntry[]>([])
  const selectedFile = ref<string | null>(null)

  async function selectCommit(sha: string, filePath?: string): Promise<void> {
    const project = projects.selected
    if (!project) return
    selectedSha.value = sha
    const target = { projectId: project.id, rootPath: scope.activeRootPath.value, sha, relativePath: filePath ?? null }
    await viewer.show(`commit:${JSON.stringify(target)}`, async () => {
      const result = await fetchGitCommitFilesDiff(target)
      if (selectedSha.value !== sha) return result.diffLines
      files.value = result.files
      selectedFile.value = filePath ?? result.files[0]?.path ?? null
      return result.diffLines
    })
  }

  function selectFile(path: string): void {
    if (selectedSha.value) void selectCommit(selectedSha.value, path)
  }

  async function load(showSelection = true): Promise<void> {
    const project = projects.selected
    if (!project) {
      commits.value = []
      return
    }
    loading.value = true
    try {
      commits.value = await fetchGitCommitHistory({ projectId: project.id, rootPath: scope.activeRootPath.value, limit: HISTORY_LIMIT })
      if (showSelection) await openListedCommit()
    } catch {
      // Histórico indisponível (repositório sem commits, por exemplo) deixa a aba vazia.
      commits.value = []
      if (showSelection) viewer.clear()
    } finally {
      loading.value = false
    }
  }

  // O commit aberto continua na tela; sem ele na lista (outro projeto, commit desfeito), abre o mais recente.
  async function openListedCommit(): Promise<void> {
    if (commits.value.some((commit) => commit.sha === selectedSha.value)) return
    if (commits.value.length > 0) return selectCommit(commits.value[0].sha)
    forgetSelection()
    viewer.clear()
  }

  async function reopenSelection(): Promise<void> {
    const previous = selectedSha.value
    await load()
    if (previous && selectedSha.value === previous) await selectCommit(previous, selectedFile.value ?? undefined)
  }

  function forgetSelection(): void {
    selectedSha.value = null
    files.value = []
    selectedFile.value = null
  }

  return { commits, loading, selectedSha, files, selectedFile, selectCommit, selectFile, load, reopenSelection, forgetSelection }
}

export type CommitHistory = ReturnType<typeof useCommitHistory>
