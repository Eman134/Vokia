import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { UnlistenFn } from '@tauri-apps/api/event'
import {
  decodeBase64Bytes,
  listenPtyExit,
  listenPtyOutput,
  ptyKill,
  ptyList,
  ptyResize,
  ptySpawn,
  ptyWrite,
  type PtySessionInfo,
  type PtySpawnRequest,
} from './ptyApi'
import { openTerminalWindow } from './terminalWindow'

export type TerminalSplitMode = 'auto' | 'columns'

const DOCK_DEFAULT_FRACTION = 0.52
const DOCK_MIN_FRACTION = 0.2
const DOCK_MAX_FRACTION = 0.85

type OutputListener = (chunk: Uint8Array) => void

export const usePtyTerminals = defineStore('ptyTerminals', () => {
  const sessions = ref<PtySessionInfo[]>([])
  const workspaceOpen = ref(false)
  const dockMode = ref(false)
  const dockFraction = ref(DOCK_DEFAULT_FRACTION)
  const layoutMode = ref<TerminalSplitMode>('auto')
  const zoomedId = ref<string | null>(null)
  const detachedIds = ref<string[]>([])
  const liveTitles = ref<Record<string, string>>({})
  const focusedId = ref<string | null>(null)
  const paletteOpen = ref(false)
  const spawning = ref(false)
  const error = ref<string | null>(null)

  const outputListeners = new Map<string, Set<OutputListener>>()
  const pendingChunks = new Map<string, Uint8Array[]>()
  let stopOutput: UnlistenFn | null = null
  let stopExit: UnlistenFn | null = null
  let started = false

  const activeCount = computed(() => sessions.value.filter((s) => s.alive).length)
  const totalCount = computed(() => sessions.value.length)
  const attachedSessions = computed(() => sessions.value.filter((s) => !detachedIds.value.includes(s.id)))
  const docked = computed(() => workspaceOpen.value && dockMode.value)
  const dockHeight = computed(() => `${(dockFraction.value * 100).toFixed(2)}vh`)

  async function start(): Promise<void> {
    if (started) return
    started = true
    stopOutput = await listenPtyOutput((event) => {
      const bytes = decodeBase64Bytes(event.dataBase64)
      const listeners = outputListeners.get(event.id)
      if (listeners && listeners.size > 0) {
        for (const listener of listeners) {
          listener(bytes)
        }
      } else {
        const queue = pendingChunks.get(event.id) ?? []
        queue.push(bytes)
        if (queue.length > 200) queue.shift()
        pendingChunks.set(event.id, queue)
      }
    })
    stopExit = await listenPtyExit((event) => {
      const target = sessions.value.find((s) => s.id === event.id)
      if (target) {
        target.alive = false
        target.exitCode = event.exitCode
      }
    })
    await syncFromBackend()
  }

  function stop(): void {
    stopOutput?.()
    stopExit?.()
    stopOutput = null
    stopExit = null
    started = false
  }

  async function syncFromBackend(): Promise<void> {
    try {
      const list = await ptyList(true)
      sessions.value = list
      if (list.length > 0 && !focusedId.value) {
        focusedId.value = list[list.length - 1].id
      }
    } catch {
      // Backend ainda pode estar inicializando.
    }
  }

  function subscribeOutput(id: string, listener: OutputListener): () => void {
    const set = outputListeners.get(id) ?? new Set<OutputListener>()
    set.add(listener)
    outputListeners.set(id, set)

    const queued = pendingChunks.get(id)
    if (queued && queued.length > 0) {
      for (const chunk of queued) {
        listener(chunk)
      }
      pendingChunks.delete(id)
    }

    return () => {
      const current = outputListeners.get(id)
      if (!current) return
      current.delete(listener)
      if (current.size === 0) outputListeners.delete(id)
    }
  }

  async function spawn(request: PtySpawnRequest): Promise<PtySessionInfo | null> {
    spawning.value = true
    error.value = null
    try {
      const info = await ptySpawn(request)
      sessions.value = [...sessions.value, info]
      focusedId.value = info.id
      zoomedId.value = null
      workspaceOpen.value = true
      paletteOpen.value = false
      return info
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
      return null
    } finally {
      spawning.value = false
    }
  }

  async function write(id: string, data: string): Promise<void> {
    try {
      await ptyWrite(id, data)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function resize(id: string, cols: number, rows: number): Promise<void> {
    if (cols < 20 || rows < 5) return
    try {
      await ptyResize(id, cols, rows)
    } catch {
      // Sessão pode ter sido encerrada durante o resize.
    }
  }

  async function kill(id: string): Promise<void> {
    try {
      await ptyKill(id)
    } catch {
      // Se já foi removido no backend, apenas remove localmente.
    }
    sessions.value = sessions.value.filter((s) => s.id !== id)
    pendingChunks.delete(id)
    outputListeners.delete(id)
    const { [id]: _removed, ...remainingTitles } = liveTitles.value
    liveTitles.value = remainingTitles
    if (zoomedId.value === id) zoomedId.value = null
    if (focusedId.value === id) {
      focusedId.value = sessions.value[sessions.value.length - 1]?.id ?? null
    }
    if (sessions.value.length === 0) {
      workspaceOpen.value = false
    }
  }

  function toggleWorkspace(): void {
    if (sessions.value.length === 0) {
      paletteOpen.value = !paletteOpen.value
      return
    }
    workspaceOpen.value = !workspaceOpen.value
  }

  function openPalette(): void {
    paletteOpen.value = true
  }

  function closePalette(): void {
    paletteOpen.value = false
  }

  function displayTitle(session: PtySessionInfo): string {
    return liveTitles.value[session.id] || session.title
  }

  function setLiveTitle(id: string, title: string): void {
    liveTitles.value = { ...liveTitles.value, [id]: title.trim() }
  }

  function isDetached(id: string): boolean {
    return detachedIds.value.includes(id)
  }

  function forgetDetached(id: string): void {
    detachedIds.value = detachedIds.value.filter((detached) => detached !== id)
  }

  async function reattach(id: string): Promise<void> {
    forgetDetached(id)
    await syncFromBackend()
    if (sessions.value.length === 0) workspaceOpen.value = false
  }

  function detach(session: PtySessionInfo): void {
    if (isDetached(session.id)) return
    detachedIds.value = [...detachedIds.value, session.id]
    if (zoomedId.value === session.id) zoomedId.value = null
    if (focusedId.value === session.id) {
      focusedId.value = attachedSessions.value[attachedSessions.value.length - 1]?.id ?? null
    }
    openTerminalWindow(session.id, displayTitle(session), {
      onClosed: () => void reattach(session.id),
      onError: (message) => {
        forgetDetached(session.id)
        error.value = message
      },
    })
  }

  function toggleZoom(id: string): void {
    zoomedId.value = zoomedId.value === id ? null : id
  }

  function toggleDock(): void {
    dockMode.value = !dockMode.value
  }

  function setDockFraction(next: number): void {
    dockFraction.value = Math.min(DOCK_MAX_FRACTION, Math.max(DOCK_MIN_FRACTION, next))
  }

  function setLayoutMode(next: TerminalSplitMode): void {
    layoutMode.value = next
  }

  function focusPane(id: string): void {
    focusedId.value = id
  }

  function dismissError(): void {
    error.value = null
  }

  return {
    sessions,
    workspaceOpen,
    dockMode,
    dockFraction,
    docked,
    dockHeight,
    layoutMode,
    zoomedId,
    focusedId,
    attachedSessions,
    displayTitle,
    setLiveTitle,
    paletteOpen,
    spawning,
    error,
    activeCount,
    totalCount,
    start,
    stop,
    syncFromBackend,
    subscribeOutput,
    spawn,
    write,
    resize,
    kill,
    toggleWorkspace,
    openPalette,
    closePalette,
    toggleZoom,
    isDetached,
    detach,
    toggleDock,
    setDockFraction,
    setLayoutMode,
    focusPane,
    dismissError,
  }
})
