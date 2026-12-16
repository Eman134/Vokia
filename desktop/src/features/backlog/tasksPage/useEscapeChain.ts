import { onMounted, onUnmounted } from 'vue'

export interface EscapeLayer {
  isOpen: () => boolean
  close: () => void
}

// Cadeia de responsabilidade do Escape: fecha só a camada aberta mais de cima, na ordem dada.
export function useEscapeChain(layers: readonly EscapeLayer[]): void {
  function onKeydown(event: KeyboardEvent): void {
    if (event.key !== 'Escape') return
    layers.find((layer) => layer.isOpen())?.close()
  }
  onMounted(() => window.addEventListener('keydown', onKeydown))
  onUnmounted(() => window.removeEventListener('keydown', onKeydown))
}
