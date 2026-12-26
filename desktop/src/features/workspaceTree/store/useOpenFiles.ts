import { computed, ref } from 'vue'
import type { ActiveFile } from './useActiveFile'
import type { EditorLayout } from './useEditorLayout'
import { draftKey, isDraftDirty, type FileDraft, type FileDrafts } from './fileDrafts'
import { moveTab, orderWithPins, tabsKeptAfter, type CloseScope } from './openFileTabs'
import { DIFF_TAB_KEY, TERMINAL_TAB_KEY, panelTabKind } from './panelTabs'

export interface OpenTabsSnapshot {
  tabs: string[]
  pinned: string[]
  active: string | null
  roots: Record<string, string>
}

function without<T>(record: Readonly<Record<string, T>>, key: string): Record<string, T> {
  const { [key]: _removed, ...rest } = record
  return rest
}

// Abas do panel. A aba de prévia (itálica) é trocada pela próxima aberta até ser fixada ou editada.
export function useOpenFiles(active: ActiveFile, layout: EditorLayout, currentRoot: () => string) {
  const openFiles = ref<string[]>([])
  const pinnedFiles = ref<Set<string>>(new Set())
  const previewFilePath = ref<string | null>(null)
  // Raiz (projeto ou worktree) de onde cada aba de arquivo veio; trocar de thread não muda o que ela mostra.
  const tabRoots = ref<Record<string, string>>({})
  const drafts = ref<FileDrafts>({})
  const pendingClose = ref<string | null>(null)

  const rootOf = (path: string): string => tabRoots.value[path] ?? currentRoot()
  const draftOf = (path: string): FileDraft | undefined => drafts.value[draftKey(rootOf(path), path)]
  const dirtyFiles = computed(() => new Set(openFiles.value.filter((path) => isDraftDirty(draftOf(path)))))

  function keepFileOpen(path: string): void {
    if (previewFilePath.value === path) previewFilePath.value = null
  }

  function setDraft(path: string, draft: FileDraft | null): void {
    const key = draftKey(rootOf(path), path)
    if (!draft) {
      drafts.value = without(drafts.value, key)
      return
    }
    drafts.value = { ...drafts.value, [key]: draft }
    if (isDraftDirty(draft)) keepFileOpen(path)
  }

  // Diff e terminal são ferramentas: entram ao lado do arquivo em prévia, sem tomar o lugar dele.
  function replaceablePreview(next: string): string | null {
    if (next === DIFF_TAB_KEY || next === TERMINAL_TAB_KEY) return null
    const preview = previewFilePath.value
    return preview && preview !== next && !pinnedFiles.value.has(preview) && !dirtyFiles.value.has(preview) ? preview : null
  }

  function bindRoot(path: string): void {
    if (panelTabKind(path) !== 'file' || dirtyFiles.value.has(path)) return
    tabRoots.value = { ...tabRoots.value, [path]: currentRoot() }
  }

  async function show(path: string): Promise<void> {
    active.activeFilePath.value = path
    await active.reload(false)
  }

  async function focus(path: string): Promise<void> {
    layout.reveal()
    await show(path)
  }

  // Entra como aba fixa na barra, sem tirar o foco nem abrir o panel.
  function addTab(path: string): void {
    if (!openFiles.value.includes(path)) openFiles.value = [...openFiles.value, path]
  }

  async function openFile(path: string): Promise<void> {
    bindRoot(path)
    if (!openFiles.value.includes(path)) {
      const preview = replaceablePreview(path)
      openFiles.value = preview ? openFiles.value.map((tab) => (tab === preview ? path : tab)) : [...openFiles.value, path]
      previewFilePath.value = path
    }
    await focus(path)
  }

  async function selectOpenFile(path: string): Promise<void> {
    if (!openFiles.value.includes(path)) return openFile(path)
    const preview = replaceablePreview(path)
    if (preview) {
      openFiles.value = openFiles.value.filter((tab) => tab !== preview)
      previewFilePath.value = null
    }
    await focus(path)
  }

  function hideEditor(): void {
    active.clear()
    layout.editorLayout.value = 'hidden'
  }

  async function discardFile(path: string): Promise<void> {
    const index = openFiles.value.indexOf(path)
    if (index === -1) return
    pendingClose.value = null
    keepFileOpen(path)
    setDraft(path, null)
    const remaining = openFiles.value.filter((tab) => tab !== path)
    openFiles.value = remaining
    tabRoots.value = without(tabRoots.value, path)
    if (active.activeFilePath.value !== path) return
    const fallback = remaining[index] ?? remaining[index - 1] ?? null
    if (!fallback) return hideEditor()
    await show(fallback)
  }

  // Com alteração não salva, a aba fica até o descarte ser confirmado.
  async function closeOpenFile(path: string): Promise<void> {
    if (!dirtyFiles.value.has(path)) return discardFile(path)
    await focus(path)
    pendingClose.value = path
  }

  function cancelClose(): void {
    pendingClose.value = null
  }

  async function keepOnly(kept: string[]): Promise<void> {
    const keep = new Set([...kept, ...dirtyFiles.value])
    const next = openFiles.value.filter((path) => keep.has(path))
    openFiles.value = next
    pinnedFiles.value = new Set([...pinnedFiles.value].filter((path) => keep.has(path)))
    if (next.length === 0) return hideEditor()
    const current = active.activeFilePath.value
    if (!current || !keep.has(current)) await show(next[0]!)
  }

  function closeFiles(scope: CloseScope, target = ''): Promise<void> {
    if ((scope === 'right' || scope === 'left') && !openFiles.value.includes(target)) return Promise.resolve()
    return keepOnly(tabsKeptAfter(scope, { tabs: openFiles.value, target, pins: pinnedFiles.value, dirty: dirtyFiles.value }))
  }

  function togglePinTab(path: string): void {
    if (!openFiles.value.includes(path)) return
    keepFileOpen(path)
    const pins = new Set(pinnedFiles.value)
    if (pins.has(path)) pins.delete(path)
    else pins.add(path)
    pinnedFiles.value = pins
    openFiles.value = orderWithPins(openFiles.value, pins)
  }

  function reorderOpenFiles(fromPath: string, toPath: string): void {
    const moved = moveTab(openFiles.value, fromPath, toPath)
    if (moved) openFiles.value = orderWithPins(moved, pinnedFiles.value)
  }

  function setEditorLayout(next: typeof layout.editorLayout.value): void {
    const showsTabs = next === 'split' || next === 'full'
    if (showsTabs && openFiles.value.length === 0) return
    if (showsTabs && !active.activeFilePath.value) void show(openFiles.value[0]!)
    layout.editorLayout.value = next
  }

  // Troca o conjunto inteiro de abas (outro projeto); os rascunhos ficam, presos à própria raiz.
  function restore(snapshot: OpenTabsSnapshot, visible: boolean): void {
    pendingClose.value = null
    previewFilePath.value = null
    tabRoots.value = { ...snapshot.roots }
    openFiles.value = [...snapshot.tabs]
    pinnedFiles.value = new Set(snapshot.pinned)
    if (snapshot.tabs.length === 0) return hideEditor()
    layout.editorLayout.value = visible ? 'split' : 'collapsed'
    void show(snapshot.active ?? snapshot.tabs[0]!)
  }

  return {
    openFiles,
    pinnedFiles,
    dirtyFiles,
    previewFilePath,
    tabRoots,
    pendingClose,
    rootOf,
    draftOf,
    setDraft,
    keepFileOpen,
    addTab,
    openFile,
    selectOpenFile,
    closeOpenFile,
    discardFile,
    cancelClose,
    closeFiles,
    togglePinTab,
    reorderOpenFiles,
    setEditorLayout,
    restore,
  }
}
