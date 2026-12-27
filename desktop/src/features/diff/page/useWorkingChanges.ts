import { computed, ref, type Ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import {
  fetchWorkspaceGitStatus,
  readWorkspaceFile,
  type WorkspaceDiffLine,
  type WorkspaceGitEntry,
  type WorkspaceFileContent,
} from '../../workspaceTree/workspaceTreeApi'
import { causeMessage } from './diffStyle'
import type { DiffScope } from './useDiffScope'
import type { DiffViewer } from './useDiffViewer'

// Arquivo novo ainda fora do git não tem diff: mostra o começo do conteúdo como linhas adicionadas.
const UNTRACKED_PREVIEW_LINES = 300

interface LoadOptions {
  silent?: boolean
  showSelection?: boolean
}

function linesOf(file: WorkspaceFileContent): WorkspaceDiffLine[] {
  if (file.diffLines.length > 0) return file.diffLines
  if (file.gitStatus !== 'untracked' || !file.content) return []
  return file.content
    .split('\n')
    .slice(0, UNTRACKED_PREVIEW_LINES)
    .map((text, index) => ({ kind: 'add', text, oldLine: null, newLine: index + 1 }))
}

// Mudanças do diretório de trabalho: lista, seleção para commit e o arquivo aberto no diff.
export function useWorkingChanges(scope: DiffScope, viewer: DiffViewer, error: Ref<string | null>) {
  const projects = useProjects()
  const loading = ref(false)
  const isGitRepo = ref(true)
  const branch = ref<string | null>(null)
  const entries = ref<WorkspaceGitEntry[]>([])
  const selectedPath = ref<string | null>(null)
  const selectedForCommit = ref<Set<string>>(new Set())
  let selectionScope = ''
  let loadSeq = 0

  const selectedEntry = computed(() => entries.value.find((entry) => entry.path === selectedPath.value) ?? null)
  const allSelected = computed(() => entries.value.length > 0 && entries.value.every((entry) => selectedForCommit.value.has(entry.path)))

  function toggleAll(): void {
    selectedForCommit.value = allSelected.value ? new Set() : new Set(entries.value.map((entry) => entry.path))
  }

  function toggleFile(path: string): void {
    const next = new Set(selectedForCommit.value)
    if (!next.delete(path)) next.add(path)
    selectedForCommit.value = next
  }

  function setChecked(paths: readonly string[], checked: boolean): void {
    const next = new Set(selectedForCommit.value)
    for (const path of paths) {
      if (checked) next.add(path)
      else next.delete(path)
    }
    selectedForCommit.value = next
  }

  async function selectFile(path: string): Promise<void> {
    const project = projects.selected
    if (!project) return
    selectedPath.value = path
    const target = {
      projectId: project.id,
      rootPath: scope.activeRootPath.value,
      relativePath: path,
      baseRef: scope.activeBaseRef.value,
      targetRef: scope.activeTargetRef.value,
    }
    await viewer.show(`file:${JSON.stringify(target)}`, async () => linesOf(await readWorkspaceFile(target)))
  }

  // `silent` é a atualização de fundo: não mexe no carregando nem no aviso de erro antes da resposta.
  // `showSelection` falso atualiza só a lista, sem tirar da tela o diff do commit aberto no histórico.
  async function load({ silent = false, showSelection = true }: LoadOptions = {}): Promise<void> {
    const project = projects.selected
    if (!project) return
    const seq = ++loadSeq
    if (!silent) {
      loading.value = true
      error.value = null
    }
    try {
      const status = await fetchWorkspaceGitStatus({
        projectId: project.id,
        rootPath: scope.activeRootPath.value,
        baseRef: scope.activeBaseRef.value,
        targetRef: scope.activeTargetRef.value,
      })
      if (seq !== loadSeq) return
      error.value = null
      isGitRepo.value = status.isGitRepo
      branch.value = status.branch
      entries.value = status.entries
      keepSelection(`${project.id}:${scope.activeRootPath.value ?? ''}`)
      if (showSelection) await reopenSelection()
    } catch (cause) {
      if (seq === loadSeq) error.value = causeMessage(cause)
    } finally {
      if (seq === loadSeq) loading.value = false
    }
  }

  // Nada vem marcado; recarregar preserva o que o usuário marcou, sem levar a marca a outro projeto ou worktree.
  function keepSelection(scopeKey: string): void {
    const kept = scopeKey === selectionScope ? entries.value.filter((entry) => selectedForCommit.value.has(entry.path)) : []
    selectedForCommit.value = new Set(kept.map((entry) => entry.path))
    selectionScope = scopeKey
  }

  // Mantém o arquivo aberto se ele ainda mudou; senão abre o primeiro da lista.
  async function reopenSelection(): Promise<void> {
    if (entries.value.length === 0) {
      selectedPath.value = null
      viewer.clear()
      return
    }
    const stillChanged = entries.value.some((entry) => entry.path === selectedPath.value)
    await selectFile(stillChanged ? selectedPath.value! : entries.value[0].path)
  }

  return { loading, isGitRepo, branch, entries, selectedPath, selectedEntry, selectedForCommit, allSelected, toggleAll, toggleFile, setChecked, selectFile, load }
}

export type WorkingChanges = ReturnType<typeof useWorkingChanges>
