import { ref, type ComputedRef } from 'vue'
import { readStoredBoolean, readStoredNumber, writeStored } from './storedPreference'

const PINNED_KEY = 'vokia.workspaceTree.pinned'
const WIDTH_KEY = 'vokia.workspaceTree.width'
const COMPACT_KEY = 'vokia.workspaceTree.compact'
const CATEGORY_KEY = 'vokia.workspaceTree.category'
const DEFAULT_WIDTH = 276
const MIN_WIDTH = 220
const MAX_WIDTH = 480

export type PanelCategory = 'arquivos' | 'artefatos'

function readStoredCategory(): PanelCategory {
  try {
    return localStorage.getItem(CATEGORY_KEY) === 'artefatos' ? 'artefatos' : 'arquivos'
  } catch {
    return 'arquivos'
  }
}

// Fixado, o painel fica ao lado do conteúdo; solto, ele abre como popup e fecha ao perder o foco.
// Em modo compacto, exibe apenas uma barrinha lateral (~46px) para preservar espaço ao visualizar artefatos.
export function usePanelLayout(available: ComputedRef<boolean>) {
  const pinned = ref(readStoredBoolean(PINNED_KEY))
  const open = ref(pinned.value)
  const compact = ref(readStoredBoolean(COMPACT_KEY))
  const category = ref<PanelCategory>(readStoredCategory())
  const width = ref(readStoredNumber(WIDTH_KEY, DEFAULT_WIDTH, MIN_WIDTH, MAX_WIDTH))

  function setPinned(next: boolean): void {
    pinned.value = next
    if (next) open.value = true
    writeStored(PINNED_KEY, String(next))
  }

  function setCompact(next: boolean): void {
    compact.value = next
    if (next) open.value = true
    writeStored(COMPACT_KEY, String(next))
  }

  function setCategory(next: PanelCategory): void {
    category.value = next
    writeStored(CATEGORY_KEY, next)
  }

  function setWidth(next: number): void {
    width.value = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(next)))
    writeStored(WIDTH_KEY, String(width.value))
  }

  function toggleOpen(): void {
    if (!available.value) return
    if (!open.value && !pinned.value) {
      open.value = true
      return
    }
    if (compact.value) {
      setCompact(false)
      open.value = true
      return
    }
    if (!pinned.value) {
      open.value = !open.value
      return
    }
    setPinned(false)
    open.value = false
  }

  function collapseToEdge(): void {
    setCompact(false)
    setPinned(false)
    open.value = false
  }

  function closePopup(): void {
    if (!pinned.value && !compact.value) open.value = false
  }

  return { pinned, open, compact, category, width, setPinned, setCompact, setCategory, setWidth, toggleOpen, collapseToEdge, closePopup }
}
