import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { computed, onScopeDispose, ref, watch } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { startVisibleInterval } from '../../ui/pageVisibility'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useBacklog } from '../backlog/useBacklog'
import { usePrototypeEditor } from '../prototype/usePrototypeEditor'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import { artifactTabKey, panelTabKind } from './store/panelTabs'
import { useActiveFile } from './store/useActiveFile'
import { useEditorLayout } from './store/useEditorLayout'
import { useFileDrag } from './store/useFileDrag'
import { useGitStatus } from './store/useGitStatus'
import { useOpenFiles } from './store/useOpenFiles'
import { usePanelLayout } from './store/usePanelLayout'
import { useProjectWorktrees } from './store/useProjectWorktrees'
import { useTreeDirectories } from './store/useTreeDirectories'
import { absolutePathIn, workspaceTarget } from './store/workspaceContext'
import { deleteWorkspaceFile, openWorkspaceFileExternal, revealWorkspaceFile } from './workspaceTreeApi'
import { buildWorktreeOptions, normalizeWorktreePath, resolveActiveWorktree, type WorkspaceScopeSelection, type WorkspaceWorktreeOption } from './worktreeScope'

export type { WorkspaceEditorLayout } from './store/useEditorLayout'

const PROTOTYPE_KIND = 'prototipo'
const POLL_INTERVAL_MS = 10_000
const REFRESH_DEBOUNCE_MS = 350

export const useWorkspaceTree = defineStore('workspaceTree', () => {
  const projects = useProjects()
  const feed = useFeed()
  const backlog = useBacklog()
  const onlyChanged = ref(false)
  const showHidden = ref(false)
  const filterQuery = ref('')
  const scopeSelection = ref<WorkspaceScopeSelection>({ kind: 'auto' })
  const missingWorktrees = ref<Set<string>>(new Set())

  const projectId = computed(() => projects.selected?.id ?? null)
  const projectName = computed(() => projects.selected?.name ?? '')
  const projectRoot = computed(() => projects.selected?.path?.trim() ?? '')
  const worktrees = useProjectWorktrees(projectId)
  const worktreeOptions = computed<WorkspaceWorktreeOption[]>(() =>
    buildWorktreeOptions(backlog.items, projectRoot.value, feed.screen, worktrees.gitWorktrees.value).filter(
      (option) => !missingWorktrees.value.has(normalizeWorktreePath(option.path)),
    ),
  )
  const activeWorktree = computed(() => resolveActiveWorktree(worktreeOptions.value, scopeSelection.value))
  const hasWorktrees = computed(() => worktreeOptions.value.length > 0)
  const usingWorktree = computed(() => activeWorktree.value !== null)
  const mainBranch = computed(() => worktrees.gitWorktrees.value.find((entry) => entry.isMain)?.branch ?? (usingWorktree.value ? null : git.branch.value))
  const activeRoot = computed(() => activeWorktree.value?.path ?? projectRoot.value)
  const contextLabel = computed(() => (activeWorktree.value ? (activeWorktree.value.publicId ?? activeWorktree.value.title) : projectName.value))
  const available = computed(() => projectId.value !== null && activeRoot.value.length > 0)
  const context = { projectId, activeRoot }

  watch(projectId, () => {
    missingWorktrees.value = new Set()
    worktrees.clear()
    if (watching.value) void worktrees.refreshWorktrees()
  })

  const panel = usePanelLayout()
  const visible = computed(() => available.value && panel.open.value)
  const directories = useTreeDirectories(context, showHidden, (missingRoot) => {
    if (!usingWorktree.value || missingRoot !== activeRoot.value) return false
    const next = new Set(missingWorktrees.value)
    next.add(normalizeWorktreePath(missingRoot))
    missingWorktrees.value = next
    if (scopeSelection.value.kind === 'worktree') {
      scopeSelection.value = { kind: 'auto' }
    }
    return true
  })
  const otherScopeRoots = computed(() => {
    const roots = new Set<string>()
    if (projectRoot.value) roots.add(projectRoot.value)
    for (const option of worktreeOptions.value) roots.add(option.path)
    roots.delete(activeRoot.value)
    return [...roots]
  })
  const git = useGitStatus(context, otherScopeRoots)
  const hasGit = computed(() => available.value && git.isGitRepo.value)
  watch(hasGit, (ready) => {
    if (!ready) onlyChanged.value = false
  })
  const rootOf = (path: string): string => tabs.rootOf(path)
  const activeFile = useActiveFile(context, rootOf)
  const editor = useEditorLayout()
  const tabs = useOpenFiles(activeFile, editor, () => activeRoot.value)
  const isEditorPageActive = computed(
    () => tabs.openFiles.value.length > 0 && editor.editorLayout.value === 'full',
  )
  // Git status, polling e disco só importam com a coluna aberta ou um arquivo à vista no panel.
  const watching = computed(() => {
    const key = activeFile.activeFilePath.value
    const layout = editor.editorLayout.value
    const showsFile = !!key && panelTabKind(key) === 'file' && (layout === 'split' || layout === 'full')
    return visible.value || (available.value && showsFile)
  })
  const activeFileName = computed(() => {
    const current = activeFile.activeFilePath.value
    if (!current) return ''
    return current.split(/[\\/]/).pop() ?? current
  })

  watch(isEditorPageActive, (active, wasActive) => {
    const navigation = useNavigation()
    if (active && !wasActive) {
      navigation.enterEditorPage()
    } else if (!active && wasActive) {
      navigation.restoreSavedPageFromEditor()
    }
  })
  const absolutePathOf = (relativePath: string, rootPath?: string | null) => absolutePathIn(rootPath || rootOf(relativePath), relativePath)
  const drag = useFileDrag(absolutePathOf)

  function selectProjectScope(): void {
    scopeSelection.value = { kind: 'project' }
  }

  function selectWorktreeScope(path: string): void {
    const match = worktreeOptions.value.find((option) => option.path === path)
    if (match) scopeSelection.value = match.isCurrentThread ? { kind: 'auto' } : { kind: 'worktree', path: match.path }
  }

  function toggleWorktreeScope(): void {
    if (usingWorktree.value) return selectProjectScope()
    const target = worktreeOptions.value.find((option) => option.isCurrentThread) ?? worktreeOptions.value[0]
    if (target) selectWorktreeScope(target.path)
  }

  async function runRefresh(): Promise<void> {
    await Promise.all([
      worktrees.refreshWorktrees(),
      git.refreshGitStatus(),
      ...directories.loadedDirs().map((dir) => directories.loadDir(dir)),
    ])
    if (activeFile.activeFilePath.value) await activeFile.reload(true)
  }

  // Poll, eventos do app e ações disparam refresh em rajada; cada um custa vários processos git. Um roda por vez
  // e, enquanto roda, os pedidos novos viram uma única rodada seguinte, que ainda enxerga o que mudou depois do início.
  let refreshInFlight: Promise<void> | null = null
  let refreshTrailing: Promise<void> | null = null

  function refreshAll(): Promise<void> {
    if (!available.value) return Promise.resolve()
    if (!refreshInFlight) {
      refreshInFlight = runRefresh().finally(() => (refreshInFlight = null))
      return refreshInFlight
    }
    refreshTrailing ??= refreshInFlight.then(() => {
      refreshTrailing = null
      return refreshAll()
    })
    return refreshTrailing
  }

  let refreshTimer: ReturnType<typeof setTimeout> | null = null
  let stopPolling: (() => void) | null = null
  const unlisteners: UnlistenFn[] = []

  function scheduleRefresh(): void {
    if (!watching.value) return
    if (refreshTimer !== null) clearTimeout(refreshTimer)
    refreshTimer = setTimeout(() => {
      refreshTimer = null
      void refreshAll()
    }, REFRESH_DEBOUNCE_MS)
  }

  // Com um protótipo na aba principal, outro protótipo troca o da aba principal em vez de abrir no painel.
  function redirectsToMainPrototype(artifactId: string): boolean {
    if (usePrototypeEditor().mainDocumentId === null) return false
    return useArtifacts().documents.some((document) => document.id === artifactId && document.kind === PROTOTYPE_KIND)
  }

  async function openArtifact(artifactId: string, targetProjectId?: number | null): Promise<void> {
    const resolvedProjectId = targetProjectId ?? projectId.value
    if (resolvedProjectId === projectId.value && redirectsToMainPrototype(artifactId)) {
      return useNavigation().openArtifactDocument(artifactId, resolvedProjectId)
    }
    const key = artifactTabKey(artifactId, resolvedProjectId)
    await tabs.selectOpenFile(key)
  }

  async function saveActiveFile(content: string): Promise<boolean> {
    if (activeFile.activeFilePath.value) tabs.keepFileOpen(activeFile.activeFilePath.value)
    return activeFile.save(content, git.refreshGitStatus)
  }

  // `rootPath` leva a ação a outra raiz (worktree) que não a da árvore, como na tela de Diff & review.
  function targetIn(rootPath?: string | null) {
    const target = workspaceTarget(context)
    return target && rootPath ? { ...target, rootPath } : target
  }

  async function revealPath(relativePath: string, rootPath?: string | null): Promise<void> {
    const target = targetIn(rootPath)
    if (target && relativePath) await revealWorkspaceFile({ ...target, relativePath })
  }

  async function openExternalPath(relativePath: string, rootPath?: string | null): Promise<void> {
    const target = targetIn(rootPath)
    if (target && relativePath) await openWorkspaceFileExternal({ ...target, relativePath })
  }

  async function deleteFile(relativePath: string, rootPath?: string | null): Promise<void> {
    const target = targetIn(rootPath)
    if (!target || !relativePath) return
    try {
      await deleteWorkspaceFile({ ...target, relativePath })
    } catch (cause) {
      feed.notify(String(cause))
      return
    }
    if (tabs.rootOf(relativePath) === target.rootPath) await tabs.discardFile(relativePath)
    await refreshAll()
  }

  watch(projectId, () => (scopeSelection.value = { kind: 'auto' }))

  watch(
    activeRoot,
    () => {
      directories.reset()
      if (!available.value) return git.clear()
      void git.refreshGitStatus()
      if (visible.value) void directories.loadDir('')
    },
    { immediate: true },
  )

  watch(showHidden, () => {
    directories.childrenByDir.value = {}
    if (visible.value) void refreshAll()
  })

  watch(
    watching,
    (isWatching) => {
      stopPolling?.()
      stopPolling = null
      if (!isWatching) return
      void refreshAll()
      stopPolling = startVisibleInterval(() => void refreshAll(), POLL_INTERVAL_MS)
    },
    { immediate: true },
  )

  let disposed = false

  async function startListeners(): Promise<void> {
    try {
      const unTree = await listen('workspace:tree-changed', scheduleRefresh)
      if (disposed) {
        unTree()
        return
      }
      unlisteners.push(unTree)
      // Filtra apenas eventos que podem refletir alteração no filesystem; ignora console-line, agent-activity, etc.
      const unEvent = await listen<{ type?: string; state?: string }>('vokia:event', ({ payload }) => {
        const kind = payload?.type
        if (
          kind === 'task-result' ||
          kind === 'backlog-changed' ||
          (kind === 'agent-state' && payload?.state === 'idle')
        ) {
          scheduleRefresh()
        }
      })
      if (disposed) {
        unEvent()
        return
      }
      unlisteners.push(unEvent)
    } catch {
      // Sem runtime Tauri (ex.: prévia no navegador).
    }
  }

  void startListeners()

  onScopeDispose(() => {
    disposed = true
    drag.stop()
    if (refreshTimer !== null) clearTimeout(refreshTimer)
    stopPolling?.()
    for (const unlisten of unlisteners) unlisten()
    unlisteners.length = 0
  })

  return {
    open: panel.open,
    width: panel.width,
    onlyChanged,
    showHidden,
    filterQuery,
    available,
    visible,
    projectName,
    projectRoot,
    worktreeOptions,
    activeWorktree,
    hasWorktrees,
    hasThreadWorktree: hasWorktrees,
    usingWorktree,
    mainBranch,
    activeRoot,
    contextLabel,
    branch: git.branch,
    isGitRepo: git.isGitRepo,
    hasGit,
    childrenByDir: directories.childrenByDir,
    expandedDirs: directories.expandedDirs,
    loadingDirs: directories.loadingDirs,
    dirError: directories.dirError,
    gitEntries: git.gitEntries,
    gitRevision: git.revision,
    gitStatusByPath: git.gitStatusByPath,
    changedFolders: git.changedFolders,
    changedCount: git.changedCount,
    rootsWithDiffs: git.rootsWithDiffs,
    hasAnyDiffs: git.hasAnyDiffs,
    activeFilePath: activeFile.activeFilePath,
    draggingFilePath: drag.draggingFilePath,
    dragPointer: drag.dragPointer,
    dragOverComposer: drag.dragOverComposer,
    setDraggingFile: drag.setDraggingFile,
    startFileDrag: drag.startFileDrag,
    consumeSuppressedClick: drag.consumeSuppressedClick,
    registerComposerDropHandler: drag.registerComposerDropHandler,
    openFiles: tabs.openFiles,
    pinnedFiles: tabs.pinnedFiles,
    previewFilePath: tabs.previewFilePath,
    keepFileOpen: tabs.keepFileOpen,
    addTab: tabs.addTab,
    tabRoots: tabs.tabRoots,
    pendingClose: tabs.pendingClose,
    rootOf,
    draftOf: tabs.draftOf,
    setDraft: tabs.setDraft,
    cancelClose: tabs.cancelClose,
    discardFile: tabs.discardFile,
    restoreTabs: tabs.restore,
    editorLayout: editor.editorLayout,
    editorWidthPct: editor.editorWidthPct,
    isEditorPageActive,
    activeFileName,
    dirtyFiles: tabs.dirtyFiles,
    fileData: activeFile.fileData,
    fileLoading: activeFile.fileLoading,
    fileSaving: activeFile.fileSaving,
    fileError: activeFile.fileError,
    setOpen: panel.setOpen,
    setWidth: panel.setWidth,
    resetWidth: panel.resetWidth,
    toggleOpen: panel.toggleOpen,
    selectProjectScope,
    selectWorktreeScope,
    toggleWorktreeScope,
    refreshWorktrees: worktrees.refreshWorktrees,
    loadDir: directories.loadDir,
    toggleDir: directories.toggleDir,
    refreshAll,
    openFile: tabs.openFile,
    selectOpenFile: tabs.selectOpenFile,
    openFromTree: tabs.selectOpenFile,
    openArtifact,
    closeOpenFile: tabs.closeOpenFile,
    togglePinTab: tabs.togglePinTab,
    reorderOpenFiles: tabs.reorderOpenFiles,
    closeOtherFiles: (keepPath: string) => tabs.closeFiles('others', keepPath),
    closeFilesToRight: (targetPath: string) => tabs.closeFiles('right', targetPath),
    closeFilesToLeft: (targetPath: string) => tabs.closeFiles('left', targetPath),
    closeSavedFiles: () => tabs.closeFiles('saved'),
    closeAllFiles: () => tabs.closeFiles('all'),
    absolutePathOf,
    revealPath,
    openExternalPath,
    deleteFile,
    setEditorLayout: tabs.setEditorLayout,
    setEditorWidthPct: editor.setEditorWidthPct,
    saveActiveFile,
    openExternalActiveFile: activeFile.openExternal,
    revealActiveFile: activeFile.reveal,
  }
})
