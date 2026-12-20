import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { computed, onScopeDispose, ref, watch } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useBacklog } from '../backlog/useBacklog'
import { usePrototypeEditor } from '../prototype/usePrototypeEditor'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import { artifactTabKey } from './store/panelTabs'
import { useActiveFile } from './store/useActiveFile'
import { useEditorLayout } from './store/useEditorLayout'
import { useFileDrag } from './store/useFileDrag'
import { useGitStatus } from './store/useGitStatus'
import { useOpenFiles } from './store/useOpenFiles'
import { usePanelLayout } from './store/usePanelLayout'
import { useTreeDirectories } from './store/useTreeDirectories'
import { absolutePathIn, workspaceTarget } from './store/workspaceContext'
import { deleteWorkspaceFile, openWorkspaceFileExternal, revealWorkspaceFile } from './workspaceTreeApi'
import { buildWorktreeOptions, resolveActiveWorktree, type WorkspaceScopeSelection, type WorkspaceWorktreeOption } from './worktreeScope'

export type { WorkspaceEditorLayout } from './store/useEditorLayout'

const PROTOTYPE_KIND = 'prototipo'
const POLL_INTERVAL_MS = 3000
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
  const worktreeOptions = computed<WorkspaceWorktreeOption[]>(() =>
    buildWorktreeOptions(backlog.items, projectRoot.value, feed.screen).filter(
      (option) => !missingWorktrees.value.has(option.path),
    ),
  )
  const activeWorktree = computed(() => resolveActiveWorktree(worktreeOptions.value, scopeSelection.value))
  const hasWorktrees = computed(() => worktreeOptions.value.length > 0)
  const usingWorktree = computed(() => activeWorktree.value !== null)
  const activeRoot = computed(() => activeWorktree.value?.path ?? projectRoot.value)
  const contextLabel = computed(() => (activeWorktree.value ? (activeWorktree.value.publicId ?? activeWorktree.value.title) : projectName.value))
  const available = computed(() => projectId.value !== null && activeRoot.value.length > 0)
  const context = { projectId, activeRoot }

  watch(projectId, () => {
    missingWorktrees.value = new Set()
  })

  const panel = usePanelLayout(available)
  const visible = computed(() => available.value && (panel.open.value || panel.pinned.value))
  const directories = useTreeDirectories(context, showHidden, (missingRoot) => {
    if (!usingWorktree.value || missingRoot !== activeRoot.value) return false
    const next = new Set(missingWorktrees.value)
    next.add(missingRoot)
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
  const activeFile = useActiveFile(context)
  const editor = useEditorLayout()
  const tabs = useOpenFiles(activeFile, editor)
  const isEditorPageActive = computed(
    () => tabs.openFiles.value.length > 0 && editor.editorLayout.value === 'full',
  )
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
  const absolutePathOf = (relativePath: string, rootPath?: string | null) => absolutePathIn(rootPath || activeRoot.value, relativePath)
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
    await Promise.all([git.refreshGitStatus(), ...directories.loadedDirs().map((dir) => directories.loadDir(dir))])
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
  let pollTimer: ReturnType<typeof setInterval> | null = null
  const unlisteners: UnlistenFn[] = []

  function scheduleRefresh(): void {
    if (!visible.value) return
    if (refreshTimer !== null) clearTimeout(refreshTimer)
    refreshTimer = setTimeout(() => {
      refreshTimer = null
      void refreshAll()
    }, REFRESH_DEBOUNCE_MS)
  }

  // Solto, o painel flutua por cima do editor que acabou de abrir: escolher arquivo nele o fixa ao lado.
  async function openFromTree(relativePath: string): Promise<void> {
    if (!panel.pinned.value && !panel.compact.value) panel.setPinned(true)
    await tabs.selectOpenFile(relativePath)
  }

  // Com um protótipo na aba principal, outro protótipo troca o da aba principal em vez de abrir no painel.
  function redirectsToMainPrototype(artifactId: string): boolean {
    if (usePrototypeEditor().mainDocumentId === null) return false
    return useArtifacts().documents.some((document) => document.id === artifactId && document.kind === PROTOTYPE_KIND)
  }

  async function openArtifact(artifactId: string, options?: { compact?: boolean }): Promise<void> {
    if (redirectsToMainPrototype(artifactId)) return useNavigation().openArtifactDocument(artifactId)
    const key = artifactTabKey(artifactId)
    await tabs.selectOpenFile(key)
    if (options?.compact !== false) {
      panel.setCompact(true)
    }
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
    if (!rootPath || rootPath === activeRoot.value) await tabs.closeOpenFile(relativePath)
    await refreshAll()
  }

  watch(projectId, () => (scopeSelection.value = { kind: 'auto' }))

  watch(
    activeRoot,
    () => {
      directories.reset()
      tabs.closeAll()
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
    visible,
    (isVisible) => {
      if (pollTimer !== null) clearInterval(pollTimer)
      pollTimer = null
      if (!isVisible) return
      void refreshAll()
      pollTimer = setInterval(() => void refreshAll(), POLL_INTERVAL_MS)
    },
    { immediate: true },
  )

  async function startListeners(): Promise<void> {
    try {
      unlisteners.push(await listen('workspace:tree-changed', scheduleRefresh))
      unlisteners.push(await listen('vokia:event', scheduleRefresh))
    } catch {
      // Sem runtime Tauri (ex.: prévia no navegador).
    }
  }

  void startListeners()

  onScopeDispose(() => {
    drag.stop()
    if (refreshTimer !== null) clearTimeout(refreshTimer)
    if (pollTimer !== null) clearInterval(pollTimer)
    for (const unlisten of unlisteners) unlisten()
  })

  return {
    open: panel.open,
    pinned: panel.pinned,
    compact: panel.compact,
    panelCategory: panel.category,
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
    startArtifactDrag: drag.startArtifactDrag,
    consumeSuppressedClick: drag.consumeSuppressedClick,
    registerComposerDropHandler: drag.registerComposerDropHandler,
    openFiles: tabs.openFiles,
    pinnedFiles: tabs.pinnedFiles,
    previewFilePath: tabs.previewFilePath,
    keepFileOpen: tabs.keepFileOpen,
    editorLayout: editor.editorLayout,
    editorWidthPct: editor.editorWidthPct,
    isEditorPageActive,
    activeFileName,
    dirtyFiles: tabs.dirtyFiles,
    fileData: activeFile.fileData,
    fileLoading: activeFile.fileLoading,
    fileSaving: activeFile.fileSaving,
    fileError: activeFile.fileError,
    setPinned: panel.setPinned,
    setCompact: panel.setCompact,
    setPanelCategory: panel.setCategory,
    setWidth: panel.setWidth,
    toggleOpen: panel.toggleOpen,
    collapseToEdge: panel.collapseToEdge,
    closePopup: panel.closePopup,
    selectProjectScope,
    selectWorktreeScope,
    toggleWorktreeScope,
    loadDir: directories.loadDir,
    toggleDir: directories.toggleDir,
    refreshAll,
    openFile: tabs.openFile,
    selectOpenFile: tabs.selectOpenFile,
    openFromTree,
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
    setFileDirty: tabs.setFileDirty,
    saveActiveFile,
    closeFile: tabs.closeAll,
    openExternalActiveFile: activeFile.openExternal,
    revealActiveFile: activeFile.reveal,
  }
})
