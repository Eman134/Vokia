import { ref, type ComputedRef } from 'vue'
import { readStoredBoolean, readStoredNumber, writeStored } from './storedPreference'

const PINNED_KEY = 'vokia.workspaceTree.pinned'
const WIDTH_KEY = 'vokia.workspaceTree.width'
const DEFAULT_WIDTH = 276
const MIN_WIDTH = 220
const MAX_WIDTH = 480

// Fixado, o painel fica ao lado do conteúdo; solto, ele abre como popup e fecha ao perder o foco.
export function usePanelLayout(available: ComputedRef<boolean>) {
  const pinned = ref(readStoredBoolean(PINNED_KEY))
  const open = ref(pinned.value)
  const width = ref(readStoredNumber(WIDTH_KEY, DEFAULT_WIDTH, MIN_WIDTH, MAX_WIDTH))

  function setPinned(next: boolean): void {
    pinned.value = next
    if (next) open.value = true
    writeStored(PINNED_KEY, String(next))
  }

  function setWidth(next: number): void {
    width.value = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(next)))
    writeStored(WIDTH_KEY, String(width.value))
  }

  function toggleOpen(): void {
    if (!available.value) return
    if (!pinned.value) {
      open.value = !open.value
      return
    }
    setPinned(false)
    open.value = false
  }

  function closePopup(): void {
    if (!pinned.value) open.value = false
  }

  return { pinned, open, width, setPinned, setWidth, toggleOpen, closePopup }
}
