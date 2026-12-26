import { ref } from 'vue'
import { readStoredBoolean, readStoredNumber, removeStored, writeStored } from './storedPreference'

const OPEN_KEY = 'vokia.workspaceTree.open'
// Chave da época em que o painel tinha os modos fixado e solto; quem o fixava continua com ele aberto.
const LEGACY_PINNED_KEY = 'vokia.workspaceTree.pinned'
const MANUAL_WIDTH_KEY = 'vokia.workspaceTree.manualWidth'
const MIN_WIDTH = 220
const AUTO_MAX_WIDTH = 320
const MANUAL_MAX_WIDTH = 480

// Sem largura manual, a coluna acompanha o maior nome visível e recorta o que passar do limite.
export const AUTO_WIDTH_STYLE = {
  width: 'max-content',
  minWidth: `${MIN_WIDTH}px`,
  maxWidth: `min(${AUTO_MAX_WIDTH}px, 45vw)`,
}

export function usePanelLayout() {
  const open = ref(readStoredBoolean(OPEN_KEY) || readStoredBoolean(LEGACY_PINNED_KEY))
  const width = ref(readStoredNumber(MANUAL_WIDTH_KEY, null, MIN_WIDTH, MANUAL_MAX_WIDTH))

  function setOpen(next: boolean): void {
    open.value = next
    writeStored(OPEN_KEY, String(next))
    removeStored(LEGACY_PINNED_KEY)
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
    setOpen(!open.value)
  }

  return { open, width, setOpen, setWidth, resetWidth, toggleOpen }
}
