import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import {
  buildWorktreeOptions,
  resolveActiveWorktree,
  type WorkspaceScopeSelection,
  type WorkspaceWorktreeOption,
} from './worktreeScope'
import {
  fetchWorkspaceGitStatus,
  listWorkspaceDir,
  openWorkspaceFileExternal,
  readWorkspaceFile,
  revealWorkspaceFile,
  writeWorkspaceFile,
  type WorkspaceDirEntry,
  type WorkspaceFileContent,
  type WorkspaceGitFileStatus,
} from './workspaceTreeApi'

const PINNED_KEY = 'vokia.workspaceTree.pinned'
const WIDTH_KEY = 'vokia.workspaceTree.width'
const EDITOR_WIDTH_KEY = 'vokia.workspaceTree.editorWidthPct'
const DEFAULT_WIDTH = 276
const MIN_WIDTH = 220
const MAX_WIDTH = 480
const DEFAULT_EDITOR_WIDTH_PCT = 52
const MIN_EDITOR_WIDTH_PCT = 30
const MAX_EDITOR_WIDTH_PCT = 78
const POLL_INTERVAL_MS = 3000
const REFRESH_DEBOUNCE_MS = 350
const DRAG_START_DISTANCE_PX = 6
const COMPOSER_DROP_ZONE_SELECTOR = '[data-composer-drop-zone]'

export type WorkspaceEditorLayout = 'hidden' | 'split' | 'full' | 'collapsed'

function readStoredEditorWidthPct(): number {
  try {
    const raw = Number(localStorage.getItem(EDITOR_WIDTH_KEY))
    if (Number.isFinite(raw) && raw >= MIN_EDITOR_WIDTH_PCT && raw <= MAX_EDITOR_WIDTH_PCT) return raw
  } catch {
    // Sem acesso ao localStorage.
  }
  return DEFAULT_EDITOR_WIDTH_PCT
}

function readStoredPinned(): boolean {
  try {
    return localStorage.getItem(PINNED_KEY) === 'true'
  } catch {
    return false
  }
}

function readStoredWidth(): number {
  try {
    const raw = Number(localStorage.getItem(WIDTH_KEY))
    if (Number.isFinite(raw) && raw >= MIN_WIDTH && raw <= MAX_WIDTH) return raw
  } catch {
    // Sem acesso ao localStorage.
  }
  return DEFAULT_WIDTH
}

export const useWorkspaceTree = defineStore('workspaceTree', () => {
  const projects = useProjects()
  const feed = useFeed()
  const backlog = useBacklog()

  const pinned = ref(readStoredPinned())
  const open = ref(pinned.value)
  const width = ref(readStoredWidth())
  const onlyChanged = ref(false)
  const showHidden = ref(false)
  const filterQuery = ref('')
  const scopeSelection = ref<WorkspaceScopeSelection>({ kind: 'auto' })

  const childrenByDir = ref<Record<string, WorkspaceDirEntry[]>>({})
  const expandedDirs = ref<Set<string>>(new Set())
  const loadingDirs = ref<Set<string>>(new Set())
  const dirError = ref<string | null>(null)

  const isGitRepo = ref(false)
  const branch = ref<string | null>(null)
  const gitEntries = ref<{ path: string; status: WorkspaceGitFileStatus }[]>([])

  const activeFilePath = ref<string | null>(null)
  const draggingFilePath = ref<string | null>(null)
  const dragPointer = ref<{ x: number; y: number } | null>(null)
  const dragOverComposer = ref(false)
  const openFiles = ref<string[]>([])
  const pinnedFiles = ref<Set<string>>(new Set())
  const previewFilePath = ref<string | null>(null)
  const editorLayout = ref<WorkspaceEditorLayout>('hidden')
  const editorWidthPct = ref(readStoredEditorWidthPct())
  const dirtyFiles = ref<Set<string>>(new Set())
  const fileData = ref<WorkspaceFileContent | null>(null)
  const fileLoading = ref(false)
  const fileSaving = ref(false)
  const fileError = ref<string | null>(null)

  let refreshTimer: ReturnType<typeof setTimeout> | null = null
  let pollTimer: ReturnType<typeof setInterval> | null = null
  let unlistenTree: UnlistenFn | null = null
  let unlistenEvents: UnlistenFn | null = null

  const projectId = computed(() => projects.selected?.id ?? null)
  const projectName = computed(() => projects.selected?.name ?? '')
  const projectRoot = computed(() => projects.selected?.path?.trim() ?? '')

  const worktreeOptions = computed<WorkspaceWorktreeOption[]>(() =>
    buildWorktreeOptions(backlog.items, projectRoot.value, feed.screen),
  )

  const activeWorktree = computed<WorkspaceWorktreeOption | null>(() =>
    resolveActiveWorktree(worktreeOptions.value, scopeSelection.value),
  )

  const hasWorktrees = computed(() => worktreeOptions.value.length > 0)
  const hasThreadWorktree = computed(() => hasWorktrees.value)
  const usingWorktree = computed(() => activeWorktree.value !== null)
  const activeRoot = computed(() => activeWorktree.value?.path ?? projectRoot.value)
  const contextLabel = computed(() => {
    if (activeWorktree.value) {
      return activeWorktree.value.publicId ?? activeWorktree.value.title
    }
    return projectName.value
  })

  const available = computed(() => projectId.value !== null && activeRoot.value.length > 0)
  const visible = computed(() => available.value && (open.value || pinned.value))

  const gitStatusByPath = computed(() => {
    const map = new Map<string, WorkspaceGitFileStatus>()
    for (const entry of gitEntries.value) {
      map.set(entry.path, entry.status)
    }
    return map
  })

  const changedFolders = computed(() => {
    const dirs = new Set<string>()
    for (const entry of gitEntries.value) {
      const parts = entry.path.split('/')
      for (let i = 1; i < parts.length; i++) {
        dirs.add(parts.slice(0, i).join('/'))
      }
    }
    return dirs
  })

  const changedCount = computed(() => gitEntries.value.length)

  function setPinned(next: boolean): void {
    pinned.value = next
    if (next) open.value = true
    try {
      localStorage.setItem(PINNED_KEY, String(next))
    } catch {
      // Ignora erro de armazenamento.
    }
  }

  function setWidth(next: number): void {
    const clamped = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(next)))
    width.value = clamped
    try {
      localStorage.setItem(WIDTH_KEY, String(clamped))
    } catch {
      // Ignora erro de armazenamento.
    }
  }

  function toggleOpen(): void {
    if (!available.value) return
    if (pinned.value) {
      setPinned(false)
      open.value = false
      return
    }
    open.value = !open.value
  }

  function closePopup(): void {
    if (pinned.value) return
    open.value = false
  }

  function selectProjectScope(): void {
    scopeSelection.value = { kind: 'project' }
  }

  function selectWorktreeScope(path: string): void {
    const match = worktreeOptions.value.find((opt) => opt.path === path)
    if (!match) return
    scopeSelection.value = match.isCurrentThread ? { kind: 'auto' } : { kind: 'worktree', path: match.path }
  }

  function toggleWorktreeScope(): void {
    if (usingWorktree.value) {
      selectProjectScope()
      return
    }
    const target = worktreeOptions.value.find((opt) => opt.isCurrentThread) ?? worktreeOptions.value[0]
    if (target) selectWorktreeScope(target.path)
  }

  async function loadDir(relativePath = ''): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    if (id === null || !root) return
    const nextLoading = new Set(loadingDirs.value)
    nextLoading.add(relativePath)
    loadingDirs.value = nextLoading
    try {
      const entries = await listWorkspaceDir({
        projectId: id,
        rootPath: root,
        relativePath,
        showHidden: showHidden.value,
      })
      childrenByDir.value = { ...childrenByDir.value, [relativePath]: entries }
      dirError.value = null
    } catch (error) {
      dirError.value = String(error)
    } finally {
      const done = new Set(loadingDirs.value)
      done.delete(relativePath)
      loadingDirs.value = done
    }
  }

  async function refreshGitStatus(): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    if (id === null || !root) {
      isGitRepo.value = false
      branch.value = null
      gitEntries.value = []
      return
    }
    try {
      const status = await fetchWorkspaceGitStatus({ projectId: id, rootPath: root })
      isGitRepo.value = status.isGitRepo
      branch.value = status.branch
      gitEntries.value = status.entries
    } catch {
      // Mantém último estado conhecido em caso de falha pontual.
    }
  }

  async function refreshAll(): Promise<void> {
    if (!available.value) return
    const dirsToReload = ['', ...expandedDirs.value]
    await Promise.all([refreshGitStatus(), ...dirsToReload.map((dir) => loadDir(dir))])
    if (activeFilePath.value) {
      await reloadActiveFile(true)
    }
  }

  function scheduleRefresh(): void {
    if (!visible.value) return
    if (refreshTimer !== null) clearTimeout(refreshTimer)
    refreshTimer = setTimeout(() => {
      refreshTimer = null
      void refreshAll()
    }, REFRESH_DEBOUNCE_MS)
  }

  async function toggleDir(relativePath: string): Promise<void> {
    const next = new Set(expandedDirs.value)
    if (next.has(relativePath)) {
      next.delete(relativePath)
      expandedDirs.value = next
      return
    }
    next.add(relativePath)
    expandedDirs.value = next
    if (!(relativePath in childrenByDir.value)) {
      await loadDir(relativePath)
    }
  }

  function keepFileOpen(relativePath: string): void {
    if (previewFilePath.value === relativePath) {
      previewFilePath.value = null
    }
  }

  async function openFile(relativePath: string): Promise<void> {
    if (!openFiles.value.includes(relativePath)) {
      const prevPreview = previewFilePath.value
      if (
        prevPreview &&
        prevPreview !== relativePath &&
        !pinnedFiles.value.has(prevPreview) &&
        !dirtyFiles.value.has(prevPreview)
      ) {
        openFiles.value = openFiles.value.map((p) => (p === prevPreview ? relativePath : p))
      } else {
        openFiles.value = [...openFiles.value, relativePath]
      }
      previewFilePath.value = relativePath
    }
    activeFilePath.value = relativePath
    if (editorLayout.value === 'hidden' || editorLayout.value === 'collapsed') {
      editorLayout.value = 'split'
    }
    await reloadActiveFile(false)
  }

  async function selectOpenFile(relativePath: string): Promise<void> {
    if (!openFiles.value.includes(relativePath)) {
      await openFile(relativePath)
      return
    }
    const prevPreview = previewFilePath.value
    if (
      prevPreview &&
      prevPreview !== relativePath &&
      !pinnedFiles.value.has(prevPreview) &&
      !dirtyFiles.value.has(prevPreview)
    ) {
      openFiles.value = openFiles.value.filter((p) => p !== prevPreview)
      previewFilePath.value = null
    }
    activeFilePath.value = relativePath
    if (editorLayout.value === 'hidden' || editorLayout.value === 'collapsed') {
      editorLayout.value = 'split'
    }
    await reloadActiveFile(false)
  }

  // Solto, o painel flutua por cima do editor que acabou de abrir: escolher arquivo nele o fixa ao lado.
  async function openFromTree(relativePath: string): Promise<void> {
    if (!pinned.value) setPinned(true)
    await selectOpenFile(relativePath)
  }

  async function closeOpenFile(relativePath: string): Promise<void> {
    const idx = openFiles.value.indexOf(relativePath)
    if (idx === -1) return
    if (previewFilePath.value === relativePath) {
      previewFilePath.value = null
    }
    const nextList = openFiles.value.filter((path) => path !== relativePath)
    openFiles.value = nextList
    if (dirtyFiles.value.has(relativePath)) {
      const nextDirty = new Set(dirtyFiles.value)
      nextDirty.delete(relativePath)
      dirtyFiles.value = nextDirty
    }
    if (activeFilePath.value === relativePath) {
      const fallback = nextList[idx] ?? nextList[idx - 1] ?? null
      activeFilePath.value = fallback
      if (fallback) {
        await reloadActiveFile(false)
      } else {
        fileData.value = null
        fileError.value = null
        editorLayout.value = 'hidden'
      }
    }
  }

  function setEditorLayout(next: WorkspaceEditorLayout): void {
    if (next === 'split' || next === 'full') {
      if (openFiles.value.length === 0) return
      if (!activeFilePath.value) {
        activeFilePath.value = openFiles.value[0] ?? null
        if (activeFilePath.value) void reloadActiveFile(false)
      }
    }
    editorLayout.value = next
  }

  function setEditorWidthPct(next: number): void {
    const clamped = Math.max(MIN_EDITOR_WIDTH_PCT, Math.min(MAX_EDITOR_WIDTH_PCT, Math.round(next * 10) / 10))
    editorWidthPct.value = clamped
    try {
      localStorage.setItem(EDITOR_WIDTH_KEY, String(clamped))
    } catch {
      // Ignora erro de armazenamento.
    }
  }

  function setDraggingFile(relativePath: string | null): void {
    draggingFilePath.value = relativePath
  }

  let composerDropHandler: ((absolutePath: string) => void | Promise<void>) | null = null
  let suppressedClick = false
  let stopActiveDrag: (() => void) | null = null

  function registerComposerDropHandler(handler: (absolutePath: string) => void | Promise<void>): () => void {
    composerDropHandler = handler
    return () => {
      if (composerDropHandler === handler) composerDropHandler = null
    }
  }

  function consumeSuppressedClick(): boolean {
    if (!suppressedClick) return false
    suppressedClick = false
    return true
  }

  function startFileDrag(relativePath: string, event: PointerEvent): void {
    if (event.button !== 0) return
    stopActiveDrag?.()
    const startX = event.clientX
    const startY = event.clientY
    let active = false
    let prevCursor = ''

    const isOverComposer = (x: number, y: number): boolean =>
      Boolean(document.elementFromPoint(x, y)?.closest(COMPOSER_DROP_ZONE_SELECTOR))

    const cleanup = (): void => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', onCancel)
      if (active) {
        document.body.style.cursor = prevCursor
        document.body.classList.remove('select-none')
      }
      draggingFilePath.value = null
      dragPointer.value = null
      dragOverComposer.value = false
      stopActiveDrag = null
    }

    const onMove = (moveEvent: PointerEvent): void => {
      if (!active) {
        if (Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) < DRAG_START_DISTANCE_PX) return
        active = true
        prevCursor = document.body.style.cursor
        document.body.style.cursor = 'grabbing'
        document.body.classList.add('select-none')
        draggingFilePath.value = relativePath
      }
      dragPointer.value = { x: moveEvent.clientX, y: moveEvent.clientY }
      dragOverComposer.value = isOverComposer(moveEvent.clientX, moveEvent.clientY)
    }

    const onUp = (upEvent: PointerEvent): void => {
      const wasActive = active
      const droppedOnComposer = wasActive && isOverComposer(upEvent.clientX, upEvent.clientY)
      cleanup()
      if (wasActive) {
        suppressedClick = true
        requestAnimationFrame(() => {
          suppressedClick = false
        })
      }
      if (droppedOnComposer && composerDropHandler) {
        void composerDropHandler(absolutePathOf(relativePath))
      }
    }

    const onCancel = (): void => {
      cleanup()
    }

    stopActiveDrag = cleanup
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
    window.addEventListener('pointercancel', onCancel)
  }

  function setFileDirty(relativePath: string, dirty: boolean): void {
    const has = dirtyFiles.value.has(relativePath)
    if (has === dirty) return
    const next = new Set(dirtyFiles.value)
    if (dirty) {
      next.add(relativePath)
      keepFileOpen(relativePath)
    } else next.delete(relativePath)
    dirtyFiles.value = next
  }

  function orderOpenFilesWithPins(list: string[], pins: Set<string>): string[] {
    return [...list].sort((a, b) => {
      const pa = pins.has(a) ? 0 : 1
      const pb = pins.has(b) ? 0 : 1
      return pa - pb
    })
  }

  function togglePinTab(relativePath: string): void {
    if (!openFiles.value.includes(relativePath)) return
    keepFileOpen(relativePath)
    const nextPins = new Set(pinnedFiles.value)
    if (nextPins.has(relativePath)) nextPins.delete(relativePath)
    else nextPins.add(relativePath)
    pinnedFiles.value = nextPins
    openFiles.value = orderOpenFilesWithPins(openFiles.value, nextPins)
  }

  function reorderOpenFiles(fromPath: string, toPath: string): void {
    if (fromPath === toPath) return
    const list = [...openFiles.value]
    const fromIdx = list.indexOf(fromPath)
    const toIdx = list.indexOf(toPath)
    if (fromIdx === -1 || toIdx === -1) return
    const [moved] = list.splice(fromIdx, 1)
    if (!moved) return
    list.splice(toIdx, 0, moved)
    openFiles.value = orderOpenFilesWithPins(list, pinnedFiles.value)
  }

  async function applyClosedFiles(nextList: string[]): Promise<void> {
    const kept = new Set(nextList)
    const nextDirty = new Set([...dirtyFiles.value].filter((p) => kept.has(p)))
    const nextPins = new Set([...pinnedFiles.value].filter((p) => kept.has(p)))
    openFiles.value = nextList
    dirtyFiles.value = nextDirty
    pinnedFiles.value = nextPins
    if (nextList.length === 0) {
      activeFilePath.value = null
      fileData.value = null
      fileError.value = null
      editorLayout.value = 'hidden'
      return
    }
    if (!activeFilePath.value || !kept.has(activeFilePath.value)) {
      activeFilePath.value = nextList[0] ?? null
      if (activeFilePath.value) await reloadActiveFile(false)
    }
  }

  async function closeOtherFiles(keepPath: string): Promise<void> {
    const nextList = openFiles.value.filter(
      (p) => p === keepPath || pinnedFiles.value.has(p),
    )
    await applyClosedFiles(nextList)
  }

  async function closeFilesToRight(targetPath: string): Promise<void> {
    const idx = openFiles.value.indexOf(targetPath)
    if (idx === -1) return
    const nextList = openFiles.value.filter(
      (p, i) => i <= idx || pinnedFiles.value.has(p),
    )
    await applyClosedFiles(nextList)
  }

  async function closeFilesToLeft(targetPath: string): Promise<void> {
    const idx = openFiles.value.indexOf(targetPath)
    if (idx === -1) return
    const nextList = openFiles.value.filter(
      (p, i) => i >= idx || pinnedFiles.value.has(p),
    )
    await applyClosedFiles(nextList)
  }

  async function closeSavedFiles(): Promise<void> {
    const nextList = openFiles.value.filter(
      (p) => dirtyFiles.value.has(p) || pinnedFiles.value.has(p),
    )
    await applyClosedFiles(nextList)
  }

  async function closeAllFiles(): Promise<void> {
    const hasUnpinned = openFiles.value.some((p) => !pinnedFiles.value.has(p))
    const nextList = hasUnpinned
      ? openFiles.value.filter((p) => pinnedFiles.value.has(p))
      : []
    await applyClosedFiles(nextList)
  }

  function absolutePathOf(relativePath: string): string {
    const root = activeRoot.value
    if (!root) return relativePath
    const sep = root.includes('\\') ? '\\' : '/'
    const cleanRoot = root.replace(/[\\/]+$/, '')
    const cleanRel = relativePath.replace(/^[\\/]+/, '').replace(/\//g, sep)
    return `${cleanRoot}${sep}${cleanRel}`
  }

  async function revealPath(relativePath: string): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    if (id === null || !root || !relativePath) return
    await revealWorkspaceFile({ projectId: id, rootPath: root, relativePath })
  }

  async function openExternalPath(relativePath: string): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    if (id === null || !root || !relativePath) return
    await openWorkspaceFileExternal({ projectId: id, rootPath: root, relativePath })
  }

  async function reloadActiveFile(silent: boolean): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    const rel = activeFilePath.value
    if (id === null || !root || !rel) return
    if (!silent) {
      fileLoading.value = true
      fileError.value = null
    }
    try {
      fileData.value = await readWorkspaceFile({
        projectId: id,
        rootPath: root,
        relativePath: rel,
      })
      fileError.value = null
    } catch (error) {
      if (!silent) {
        // Sem isso o cabeçalho segue mostrando status e diff do arquivo aberto antes.
        fileData.value = null
        fileError.value = String(error)
      }
    } finally {
      if (!silent) fileLoading.value = false
    }
  }

  async function saveActiveFile(content: string): Promise<boolean> {
    const id = projectId.value
    const root = activeRoot.value
    const rel = activeFilePath.value
    if (id === null || !root || !rel) return false
    keepFileOpen(rel)
    fileSaving.value = true
    fileError.value = null
    try {
      await writeWorkspaceFile({
        projectId: id,
        rootPath: root,
        relativePath: rel,
        content,
      })
      await Promise.all([reloadActiveFile(true), refreshGitStatus()])
      return true
    } catch (error) {
      fileError.value = String(error)
      return false
    } finally {
      fileSaving.value = false
    }
  }

  function closeFile(): void {
    activeFilePath.value = null
    openFiles.value = []
    pinnedFiles.value = new Set()
    dirtyFiles.value = new Set()
    editorLayout.value = 'hidden'
    fileData.value = null
    fileError.value = null
  }

  async function openExternalActiveFile(): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    const rel = activeFilePath.value
    if (id === null || !root || !rel) return
    await openWorkspaceFileExternal({ projectId: id, rootPath: root, relativePath: rel })
  }

  async function revealActiveFile(): Promise<void> {
    const id = projectId.value
    const root = activeRoot.value
    const rel = activeFilePath.value
    if (id === null || !root || !rel) return
    await revealWorkspaceFile({ projectId: id, rootPath: root, relativePath: rel })
  }

  watch(projectId, () => {
    scopeSelection.value = { kind: 'auto' }
  })

  watch(activeRoot, () => {
    childrenByDir.value = {}
    expandedDirs.value = new Set()
    dirError.value = null
    closeFile()
    if (available.value) {
      void refreshGitStatus()
      if (visible.value) void loadDir('')
    } else {
      gitEntries.value = []
      branch.value = null
      isGitRepo.value = false
    }
  }, { immediate: true })

  watch(showHidden, () => {
    childrenByDir.value = {}
    if (visible.value) void refreshAll()
  })

  watch(visible, (isVisible) => {
    if (pollTimer !== null) {
      clearInterval(pollTimer)
      pollTimer = null
    }
    if (isVisible) {
      void refreshAll()
      pollTimer = setInterval(() => {
        void refreshAll()
      }, POLL_INTERVAL_MS)
    }
  }, { immediate: true })

  async function startListeners(): Promise<void> {
    try {
      unlistenTree = await listen('workspace:tree-changed', () => scheduleRefresh())
      unlistenEvents = await listen('vokia:event', () => scheduleRefresh())
    } catch {
      // Sem runtime Tauri (ex.: prévia no navegador).
    }
  }

  void startListeners()

  onScopeDispose(() => {
    stopActiveDrag?.()
    if (refreshTimer !== null) clearTimeout(refreshTimer)
    if (pollTimer !== null) clearInterval(pollTimer)
    unlistenTree?.()
    unlistenEvents?.()
  })

  return {
    open,
    pinned,
    width,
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
    hasThreadWorktree,
    usingWorktree,
    activeRoot,
    contextLabel,
    branch,
    isGitRepo,
    childrenByDir,
    expandedDirs,
    loadingDirs,
    dirError,
    gitEntries,
    gitStatusByPath,
    changedFolders,
    changedCount,
    activeFilePath,
    draggingFilePath,
    dragPointer,
    dragOverComposer,
    setDraggingFile,
    startFileDrag,
    consumeSuppressedClick,
    registerComposerDropHandler,
    openFiles,
    pinnedFiles,
    previewFilePath,
    keepFileOpen,
    editorLayout,
    editorWidthPct,
    dirtyFiles,
    fileData,
    fileLoading,
    fileSaving,
    fileError,
    setPinned,
    setWidth,
    toggleOpen,
    closePopup,
    selectProjectScope,
    selectWorktreeScope,
    toggleWorktreeScope,
    loadDir,
    toggleDir,
    refreshAll,
    openFile,
    selectOpenFile,
    openFromTree,
    closeOpenFile,
    togglePinTab,
    reorderOpenFiles,
    closeOtherFiles,
    closeFilesToRight,
    closeFilesToLeft,
    closeSavedFiles,
    closeAllFiles,
    absolutePathOf,
    revealPath,
    openExternalPath,
    setEditorLayout,
    setEditorWidthPct,
    setFileDirty,
    saveActiveFile,
    closeFile,
    openExternalActiveFile,
    revealActiveFile,
  }
})
