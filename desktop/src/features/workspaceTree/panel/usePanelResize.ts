import { onBeforeUnmount } from 'vue'
import { useWorkspaceTree } from '../useWorkspaceTree'

// A alça fica na borda esquerda: arrastar para a esquerda alarga o painel.
export function usePanelResize() {
  const tree = useWorkspaceTree()
  let stop: (() => void) | null = null

  function startResize(event: PointerEvent): void {
    if (!tree.pinned) return
    event.preventDefault()
    const startX = event.clientX
    // No modo automático não há largura guardada: parte da que está na tela.
    const startWidth = (event.currentTarget as HTMLElement).parentElement!.offsetWidth
    const onMove = (move: PointerEvent) => tree.setWidth(startWidth + startX - move.clientX)
    stop = () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      stop = null
    }
    const onUp = () => stop?.()
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
  }

  onBeforeUnmount(() => stop?.())
  return { startResize }
}
