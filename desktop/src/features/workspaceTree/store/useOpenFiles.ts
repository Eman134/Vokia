import { ref } from 'vue'
import type { ActiveFile } from './useActiveFile'
import type { EditorLayout } from './useEditorLayout'
import { moveTab, orderWithPins, tabsKeptAfter, type CloseScope } from './openFileTabs'

function without(set: ReadonlySet<string>, path: string): Set<string> {
  const next = new Set(set)
  next.delete(path)
  return next
}

// Abas do editor. A aba de prévia (itálica) é trocada pelo próximo arquivo aberto até ser fixada, editada ou salva.
export function useOpenFiles(active: ActiveFile, layout: EditorLayout) {
  const openFiles = ref<string[]>([])
  const pinnedFiles = ref<Set<string>>(new Set())
  const dirtyFiles = ref<Set<string>>(new Set())
  const previewFilePath = ref<string | null>(null)

  function keepFileOpen(path: string): void {
    if (previewFilePath.value === path) previewFilePath.value = null
  }

  function replaceablePreview(next: string): string | null {
    const preview = previewFilePath.value
    return preview && preview !== next && !pinnedFiles.value.has(preview) && !dirtyFiles.value.has(preview) ? preview : null
  }

  async function focus(path: string): Promise<void> {
    active.activeFilePath.value = path
    layout.reveal()
    await active.reload(false)
  }

  async function openFile(path: string): Promise<void> {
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

  async function closeOpenFile(path: string): Promise<void> {
    const index = openFiles.value.indexOf(path)
    if (index === -1) return
    keepFileOpen(path)
    const remaining = openFiles.value.filter((tab) => tab !== path)
    openFiles.value = remaining
    dirtyFiles.value = without(dirtyFiles.value, path)
    if (active.activeFilePath.value !== path) return
    const fallback = remaining[index] ?? remaining[index - 1] ?? null
    if (!fallback) return hideEditor()
    active.activeFilePath.value = fallback
    await active.reload(false)
  }

  async function keepOnly(kept: string[]): Promise<void> {
    const keep = new Set(kept)
    openFiles.value = kept
    dirtyFiles.value = new Set([...dirtyFiles.value].filter((path) => keep.has(path)))
    pinnedFiles.value = new Set([...pinnedFiles.value].filter((path) => keep.has(path)))
    if (kept.length === 0) return hideEditor()
    const current = active.activeFilePath.value
    if (current && keep.has(current)) return
    active.activeFilePath.value = kept[0] ?? null
    if (active.activeFilePath.value) await active.reload(false)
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

  function setFileDirty(path: string, dirty: boolean): void {
    if (dirtyFiles.value.has(path) === dirty) return
    if (dirty) keepFileOpen(path)
    const next = new Set(dirtyFiles.value)
    if (dirty) next.add(path)
    else next.delete(path)
    dirtyFiles.value = next
  }

  function setEditorLayout(next: typeof layout.editorLayout.value): void {
    if ((next === 'split' || next === 'full') && openFiles.value.length === 0) return
    if ((next === 'split' || next === 'full') && !active.activeFilePath.value) {
      active.activeFilePath.value = openFiles.value[0] ?? null
      if (active.activeFilePath.value) void active.reload(false)
    }
    layout.editorLayout.value = next
  }

  function closeAll(): void {
    openFiles.value = []
    pinnedFiles.value = new Set()
    dirtyFiles.value = new Set()
    hideEditor()
  }

  return {
    openFiles,
    pinnedFiles,
    dirtyFiles,
    previewFilePath,
    keepFileOpen,
    openFile,
    selectOpenFile,
    closeOpenFile,
    closeFiles,
    togglePinTab,
    reorderOpenFiles,
    setFileDirty,
    setEditorLayout,
    closeAll,
  }
}
