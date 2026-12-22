import { ref, type ComputedRef } from 'vue'
import { readStoredBoolean, readStoredNumber, removeStored, writeStored } from './storedPreference'

const PINNED_KEY = 'vokia.workspaceTree.pinned'
const MANUAL_WIDTH_KEY = 'vokia.workspaceTree.manualWidth'
const COMPACT_KEY = 'vokia.workspaceTree.compact'
const MIN_WIDTH = 220
const AUTO_MAX_WIDTH = 320
const MANUAL_MAX_WIDTH = 480

// Sem largura manual, o painel acompanha o maior nome visível e recorta o que passar do limite.
export const AUTO_WIDTH_STYLE = {
  width: 'max-content',
  minWidth: `${MIN_WIDTH}px`,
  maxWidth: `min(${AUTO_MAX_WIDTH}px, 45vw)`,
}

// Fixado, o painel fica ao lado do conteúdo; solto, ele abre como popup e fecha ao perder o foco.
// Em modo compacto, exibe apenas uma barrinha lateral (~46px) para preservar espaço ao visualizar artefatos.
export function usePanelLayout(available: ComputedRef<boolean>) {
  const pinned = ref(readStoredBoolean(PINNED_KEY))
  const open = ref(pinned.value)
  const compact = ref(readStoredBoolean(COMPACT_KEY))
  const width = ref(readStoredNumber(MANUAL_WIDTH_KEY, null, MIN_WIDTH, MANUAL_MAX_WIDTH))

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

  function setWidth(next: number): void {
    width.value = Math.max(MIN_WIDTH, Math.min(MANUAL_MAX_WIDTH, Math.round(next)))
    writeStored(MANUAL_WIDTH_KEY, String(width.value))
  }

  function resetWidth(): void {
    width.value = null
    removeStored(MANUAL_WIDTH_KEY)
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

  return { pinned, open, compact, width, setPinned, setCompact, setWidth, resetWidth, toggleOpen, collapseToEdge, closePopup }
}
