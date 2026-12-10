import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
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
const DEFAULT_WIDTH = 276
const MIN_WIDTH = 220
const MAX_WIDTH = 480
const POLL_INTERVAL_MS = 3000
const REFRESH_DEBOUNCE_MS = 350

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
  const preferProjectRoot = ref(false)

  const childrenByDir = ref<Record<string, WorkspaceDirEntry[]>>({})
  const expandedDirs = ref<Set<string>>(new Set())
  const loadingDirs = ref<Set<string>>(new Set())
  const dirError = ref<string | null>(null)

  const isGitRepo = ref(false)
  const branch = ref<string | null>(null)
  const gitEntries = ref<{ path: string; status: WorkspaceGitFileStatus }[]>([])

  const activeFilePath = ref<string | null>(null)
  const fileData = ref<WorkspaceFileContent | null>(null)
  const fileLoading = ref(false)
  const fileSaving = ref(false)
  const fileError = ref<string | null>(null)

  let refreshTimer: ReturnType<typeof setTimeout> | null = null
  let pollTimer: ReturnType<typeof setInterval> | null = null
  let unlistenTree: UnlistenFn | null = null
  let unlistenEvents: UnlistenFn | null = null

  const projectId = computed(() => projects.selected?.id ?? null)
  const projectRoot = computed(() => projects.selected?.path?.trim() ?? '')

  const threadWorktree = computed(() => {
    if (feed.screen.kind !== 'thread') return null
    const itemId = feed.screen.subItemId ?? feed.screen.itemId
    const item = backlog.items.find((entry) => entry.id === itemId)
    const wt = item?.worktreePath?.trim()
    if (!wt) return null
    return {
      path: wt,
      label: item?.publicId ?? item?.title ?? wt,
    }
  })

  const hasThreadWorktree = computed(() => threadWorktree.value !== null)
  const usingWorktree = computed(() => hasThreadWorktree.value && !preferProjectRoot.value)
  const activeRoot = computed(() =>
    usingWorktree.value && threadWorktree.value ? threadWorktree.value.path : projectRoot.value,
  )
  const contextLabel = computed(() => {
    if (usingWorktree.value && threadWorktree.value) return threadWorktree.value.label
    return projects.selected?.name ?? ''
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

  function toggleWorktreeScope(): void {
    if (!hasThreadWorktree.value) return
    preferProjectRoot.value = !preferProjectRoot.value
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

  async function openFile(relativePath: string): Promise<void> {
    activeFilePath.value = relativePath
    await reloadActiveFile(false)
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
      if (!silent) fileError.value = String(error)
    } finally {
      if (!silent) fileLoading.value = false
    }
  }

  async function saveActiveFile(content: string): Promise<boolean> {
    const id = projectId.value
    const root = activeRoot.value
    const rel = activeFilePath.value
    if (id === null || !root || !rel) return false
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
    preferProjectRoot,
    available,
    visible,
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
    fileData,
    fileLoading,
    fileSaving,
    fileError,
    setPinned,
    setWidth,
    toggleOpen,
    closePopup,
    toggleWorktreeScope,
    loadDir,
    toggleDir,
    refreshAll,
    openFile,
    saveActiveFile,
    closeFile,
    openExternalActiveFile,
    revealActiveFile,
  }
})
