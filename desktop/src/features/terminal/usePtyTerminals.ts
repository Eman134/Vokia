import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { UnlistenFn } from '@tauri-apps/api/event'
import {
  listenPtyExit,
  listenPtySessionUpdated,
  ptyKill,
  ptyLoadWorkspace,
  ptyReorderSessions,
  ptyResize,
  ptyRestoreWorkspace,
  ptyResume,
  ptySaveWorkspaceState,
  ptySetKeepAwake,
  ptySetSessionTitle,
  ptySpawn,
  ptyWrite,
  SHELL_PROVIDER_ID,
  type PtySessionInfo,
  type PtySpawnRequest,
  type PtyWorkspaceStateUpdate,
  type SavedPtySession,
} from './ptyApi'
import { openTerminalWindow } from './terminalWindow'
import type { PaletteAnchorRect } from './palettePosition'

export type TerminalSplitMode = 'auto' | 'columns'

export const usePtyTerminals = defineStore('ptyTerminals', () => {
  const sessions = ref<PtySessionInfo[]>([])
  const pendingSessions = ref<SavedPtySession[]>([])
  const workspaceOpen = ref(false)
  const dockMode = ref(false)
  const layoutMode = ref<TerminalSplitMode>('auto')
  const zoomedId = ref<string | null>(null)
  const detachedIds = ref<string[]>([])
  const liveTitles = ref<Record<string, string>>({})
  const focusedId = ref<string | null>(null)
  const paletteOpen = ref(false)
  const paletteAnchor = ref<PaletteAnchorRect | null>(null)
  const spawning = ref(false)
  const restoring = ref(false)
  const error = ref<string | null>(null)

  let stopExit: UnlistenFn | null = null
  let stopSessionUpdated: UnlistenFn | null = null
  let started = false
  let hydrated = false
  let appReady = false
  let desiredOpenOnReady = false
  let restorePromise: Promise<void> | null = null
  // Um terminal pedido de dentro do panel nasce nele; de qualquer outro lugar, em tela cheia.
  let spawnInPanel = false

  const activeCount = computed(() => sessions.value.filter((s) => s.alive).length)
  const totalCount = computed(() => sessions.value.length + pendingSessions.value.length)
  const attachedSessions = computed(() => sessions.value.filter((s) => !detachedIds.value.includes(s.id)))

  function persistState(patch: PtyWorkspaceStateUpdate): void {
    if (!hydrated) return
    void ptySaveWorkspaceState(patch).catch(() => {
      // Falha pontual de gravação não interrompe o uso local.
    })
  }

  function mergeLiveTitles(items: readonly { id: string; liveTitle?: string }[]): void {
    const next = { ...liveTitles.value }
    let changed = false
    for (const item of items) {
      const clean = item.liveTitle?.trim()
      if (clean && next[item.id] !== clean) {
        next[item.id] = clean
        changed = true
      }
    }
    if (changed) {
      liveTitles.value = next
    }
  }

  async function maybeAutoOpenWorkspace(): Promise<void> {
    if (!appReady || !hydrated || !desiredOpenOnReady) return
    desiredOpenOnReady = false
    if (totalCount.value === 0) return
    await openWorkspace()
  }

  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      const unsubExit = await listenPtyExit((event) => {
        const target = sessions.value.find((s) => s.id === event.id)
        if (target) {
          target.alive = false
          target.exitCode = event.exitCode
        }
      })
      if (!started) {
        unsubExit()
        stop()
        return
      }
      stopExit = unsubExit

      const unsubUpdated = await listenPtySessionUpdated((updated) => {
        const idx = sessions.value.findIndex((s) => s.id === updated.id)
        if (idx >= 0) {
          const next = [...sessions.value]
          next[idx] = updated
          sessions.value = next
        } else {
          sessions.value = [...sessions.value, updated]
        }
        mergeLiveTitles([updated])
      })
      if (!started) {
        unsubUpdated()
        stop()
        return
      }
      stopSessionUpdated = unsubUpdated

      await syncFromBackend()
      await maybeAutoOpenWorkspace()
    } catch (error) {
      stop()
      throw error
    }
  }

  function stop(): void {
    stopExit?.()
    stopSessionUpdated?.()
    stopExit = null
    stopSessionUpdated = null
    started = false
    hydrated = false
    appReady = false
  }

  async function setAppReady(ready: boolean): Promise<void> {
    appReady = ready
    if (ready) {
      await maybeAutoOpenWorkspace()
    }
  }

  async function syncFromBackend(): Promise<void> {
    try {
      const snapshot = await ptyLoadWorkspace()
      sessions.value = snapshot.sessions
      pendingSessions.value = snapshot.pendingSessions
      mergeLiveTitles(snapshot.sessions)
      mergeLiveTitles(snapshot.pendingSessions)

      dockMode.value = snapshot.state.dockMode
      layoutMode.value = snapshot.state.layoutMode === 'columns' ? 'columns' : 'auto'

      const allIds = new Set([
        ...snapshot.sessions.map((s) => s.id),
        ...snapshot.pendingSessions.map((s) => s.id),
      ])
      if (snapshot.state.focusedId && allIds.has(snapshot.state.focusedId)) {
        focusedId.value = snapshot.state.focusedId
      } else if (snapshot.sessions.length > 0 && !focusedId.value) {
        focusedId.value = snapshot.sessions[snapshot.sessions.length - 1].id
      } else if (snapshot.pendingSessions.length > 0 && !focusedId.value) {
        focusedId.value = snapshot.pendingSessions[snapshot.pendingSessions.length - 1].id
      }
      zoomedId.value =
        snapshot.state.zoomedId && allIds.has(snapshot.state.zoomedId)
          ? snapshot.state.zoomedId
          : null

      // Com os terminais no panel não há tela cheia a reabrir.
      desiredOpenOnReady = snapshot.state.workspaceOpen && !snapshot.state.dockMode
      hydrated = true
    } catch {
      // Backend ainda pode estar inicializando.
    }
  }

  async function restorePendingSessions(): Promise<void> {
    if (pendingSessions.value.length === 0) return
    if (restorePromise) return restorePromise

    restoring.value = true
    error.value = null
    restorePromise = (async () => {
      try {
        const result = await ptyRestoreWorkspace()
        sessions.value = result.sessions
        pendingSessions.value = []
        mergeLiveTitles(result.sessions)

        const validIds = new Set(result.sessions.map((s) => s.id))
        if (!focusedId.value || !validIds.has(focusedId.value)) {
          focusedId.value = result.sessions[result.sessions.length - 1]?.id ?? null
        }
        if (zoomedId.value && !validIds.has(zoomedId.value)) {
          zoomedId.value = null
        }
        if (result.errors.length > 0) {
          error.value = result.errors.join(' · ')
        }
        if (result.sessions.length === 0) {
          workspaceOpen.value = false
          persistState({ workspaceOpen: false })
        }
      } catch (cause) {
        reportError(cause)
      } finally {
        restoring.value = false
        restorePromise = null
      }
    })()

    return restorePromise
  }

  async function spawn(request: PtySpawnRequest): Promise<PtySessionInfo | null> {
    if (pendingSessions.value.length > 0) {
      await restorePendingSessions()
    }
    spawning.value = true
    error.value = null
    try {
      const info = await ptySpawn(request)
      sessions.value = [...sessions.value, info]
      focusedId.value = info.id
      zoomedId.value = null
      paletteOpen.value = false
      if (!spawnInPanel) {
        workspaceOpen.value = true
        persistState({ workspaceOpen: true })
      }
      persistState({ focusedId: info.id, zoomedId: null })
      return info
    } catch (cause) {
      reportError(cause)
      return null
    } finally {
      spawning.value = false
    }
  }

  // Terminal desenhado por quem o pediu: não abre a tela de terminais nem aparece nela.
  async function spawnEmbedded(request: PtySpawnRequest): Promise<PtySessionInfo> {
    const info = await ptySpawn(request)
    detachedIds.value = [...detachedIds.value, info.id]
    sessions.value = [...sessions.value.filter((session) => session.id !== info.id), info]
    return info
  }

  async function resumeSession(id: string, options?: { force?: boolean }): Promise<PtySessionInfo | null> {
    error.value = null
    try {
      const updated = await ptyResume(id, options?.force ?? false)
      const idx = sessions.value.findIndex((s) => s.id === id)
      if (idx >= 0) {
        const next = [...sessions.value]
        next[idx] = updated
        sessions.value = next
      } else {
        sessions.value = [...sessions.value, updated]
      }
      pendingSessions.value = pendingSessions.value.filter((s) => s.id !== id)
      focusedId.value = updated.id
      persistState({ focusedId: updated.id })
      return updated
    } catch (cause) {
      reportError(cause)
      return null
    }
  }

  async function replaceWithSystemShell(
    session: PtySessionInfo,
    title: string,
  ): Promise<PtySessionInfo | null> {
    spawning.value = true
    error.value = null
    const oldId = session.id
    const wasZoomed = zoomedId.value === oldId
    const slotIndex = sessions.value.findIndex((s) => s.id === oldId)
    try {
      const created = await ptySpawn({
        providerId: SHELL_PROVIDER_ID,
        cwd: session.cwd || undefined,
        cols: session.cols,
        rows: session.rows,
        title,
      })
      const next = sessions.value.filter((s) => s.id !== oldId && s.id !== created.id)
      if (slotIndex >= 0 && slotIndex <= next.length) {
        next.splice(slotIndex, 0, created)
      } else {
        next.push(created)
      }
      sessions.value = next
      pendingSessions.value = pendingSessions.value.filter((s) => s.id !== oldId)
      const { [oldId]: _removed, ...remainingTitles } = liveTitles.value
      liveTitles.value = remainingTitles
      focusedId.value = created.id
      zoomedId.value = wasZoomed ? created.id : zoomedId.value === oldId ? null : zoomedId.value
      persistState({ focusedId: focusedId.value, zoomedId: zoomedId.value })
      if (hydrated) {
        void ptyReorderSessions(next.map((s) => s.id)).catch(() => {
          // Falha pontual de gravação não interrompe o uso local.
        })
      }
      void ptyKill(oldId).catch(() => {
        // Sessão anterior pode já ter sido encerrada.
      })
      return created
    } catch (cause) {
      reportError(cause)
      return null
    } finally {
      spawning.value = false
    }
  }

  // Retoma um terminal hibernado sem mexer no foco; o painel se atualiza pelo evento de sessão.
  async function wake(session: PtySessionInfo): Promise<void> {
    if (session.hibernated) replaceSession(await runReporting(() => ptyResume(session.id)))
  }

  async function setKeepAwake(id: string, keepAwake: boolean): Promise<void> {
    replaceSession(await runReporting(() => ptySetKeepAwake(id, keepAwake)))
  }

  async function runReporting<T>(action: () => Promise<T>): Promise<T | null> {
    try {
      return await action()
    } catch (cause) {
      reportError(cause)
      return null
    }
  }

  function replaceSession(updated: PtySessionInfo | null): void {
    if (updated) sessions.value = sessions.value.map((session) => (session.id === updated.id ? updated : session))
  }

  async function write(id: string, data: string): Promise<void> {
    try {
      await ptyWrite(id, data)
    } catch (cause) {
      reportError(cause)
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
    pendingSessions.value = pendingSessions.value.filter((s) => s.id !== id)
    forgetDetached(id)
    const { [id]: _removed, ...remainingTitles } = liveTitles.value
    liveTitles.value = remainingTitles
    if (zoomedId.value === id) zoomedId.value = null
    if (focusedId.value === id) {
      focusedId.value =
        sessions.value[sessions.value.length - 1]?.id ??
        pendingSessions.value[pendingSessions.value.length - 1]?.id ??
        null
    }
    if (totalCount.value === 0) {
      workspaceOpen.value = false
    }
    persistState({
      workspaceOpen: workspaceOpen.value,
      focusedId: focusedId.value,
      zoomedId: zoomedId.value,
    })
  }

  async function openWorkspace(): Promise<void> {
    workspaceOpen.value = true
    paletteOpen.value = false
    persistState({ workspaceOpen: true })
    if (pendingSessions.value.length > 0) {
      await restorePendingSessions()
    }
  }

  function closeWorkspace(): void {
    workspaceOpen.value = false
    persistState({ workspaceOpen: false })
  }

  // Leva os terminais para a aba do panel, sem encerrar nem recriar nenhum.
  async function moveToPanel(): Promise<void> {
    workspaceOpen.value = false
    dockMode.value = true
    persistState({ workspaceOpen: false, dockMode: true })
    if (pendingSessions.value.length > 0) await restorePendingSessions()
  }

  function leavePanel(): void {
    dockMode.value = false
    persistState({ dockMode: false })
  }

  async function openFullScreen(): Promise<void> {
    if (totalCount.value === 0) return openPalette()
    await openWorkspace()
  }

  function toggleWorkspace(): void {
    if (totalCount.value === 0) {
      if (paletteOpen.value) closePalette()
      else openPalette()
      return
    }
    if (workspaceOpen.value) {
      closeWorkspace()
    } else {
      void openWorkspace()
    }
  }

  function toAnchorRect(anchor?: HTMLElement | PaletteAnchorRect | null): PaletteAnchorRect | null {
    if (!anchor) return null
    if (typeof (anchor as HTMLElement).getBoundingClientRect === 'function') {
      const rect = (anchor as HTMLElement).getBoundingClientRect()
      return { top: rect.top, left: rect.left, bottom: rect.bottom, right: rect.right }
    }
    return anchor as PaletteAnchorRect
  }

  function openPalette(anchor?: HTMLElement | PaletteAnchorRect | null, options?: { inPanel: boolean }): void {
    spawnInPanel = options?.inPanel ?? false
    paletteAnchor.value = toAnchorRect(anchor)
    paletteOpen.value = true
  }

  function closePalette(): void {
    paletteOpen.value = false
    paletteAnchor.value = null
  }

  function displayTitle(session: PtySessionInfo): string {
    return liveTitles.value[session.id] || session.liveTitle || session.title
  }

  function setLiveTitle(id: string, title: string): void {
    const clean = title.trim()
    if (liveTitles.value[id] === clean) return
    liveTitles.value = { ...liveTitles.value, [id]: clean }
    void ptySetSessionTitle(id, clean).catch(() => {
      // Falha silenciosa se a sessão já foi encerrada.
    })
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
    if (totalCount.value === 0) workspaceOpen.value = false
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
    persistState({ zoomedId: zoomedId.value })
  }

  function setLayoutMode(next: TerminalSplitMode): void {
    layoutMode.value = next
    persistState({ layoutMode: next })
  }

  function focusPane(id: string): void {
    if (focusedId.value === id) return
    focusedId.value = id
    persistState({ focusedId: id })
  }

  function reorderSessions(fromId: string, toId: string): void {
    const fromIndex = sessions.value.findIndex((s) => s.id === fromId)
    const toIndex = sessions.value.findIndex((s) => s.id === toId)
    if (fromIndex < 0 || toIndex < 0 || fromIndex === toIndex) return
    const next = [...sessions.value]
    const [moved] = next.splice(fromIndex, 1)
    next.splice(toIndex, 0, moved)
    sessions.value = next
    if (hydrated) {
      void ptyReorderSessions(next.map((s) => s.id)).catch(() => {
        // Falha pontual de gravação não interrompe o uso local.
      })
    }
  }

  function reportError(cause: unknown): void {
    error.value = cause instanceof Error ? cause.message : String(cause)
  }

  function dismissError(): void {
    error.value = null
  }

  return {
    sessions,
    pendingSessions,
    workspaceOpen,
    dockMode,
    layoutMode,
    zoomedId,
    focusedId,
    attachedSessions,
    displayTitle,
    setLiveTitle,
    paletteOpen,
    paletteAnchor,
    spawning,
    restoring,
    error,
    activeCount,
    totalCount,
    start,
    stop,
    setAppReady,
    syncFromBackend,
    spawn,
    spawnEmbedded,
    resumeSession,
    replaceWithSystemShell,
    wake,
    setKeepAwake,
    write,
    resize,
    kill,
    openWorkspace,
    closeWorkspace,
    moveToPanel,
    leavePanel,
    openFullScreen,
    toggleWorkspace,
    openPalette,
    closePalette,
    toggleZoom,
    isDetached,
    detach,
    setLayoutMode,
    focusPane,
    reorderSessions,
    dismissError,
    reportError,
  }
})
