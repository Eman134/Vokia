import { onUnmounted, ref } from 'vue'

// Ao sair do nó o ponteiro cruza a borda antes de chegar à bolinha: a saída espera um pouco para não desmontá-la.
const HOVER_LINGER_MS = 300

export function useHoverLinger() {
  const hovered = ref<string | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null

  function cancel(): void {
    if (timer === null) return
    clearTimeout(timer)
    timer = null
  }

  function enter(id: string): void {
    cancel()
    hovered.value = id
  }

  function leave(id: string): void {
    cancel()
    timer = setTimeout(() => {
      timer = null
      if (hovered.value === id) hovered.value = null
    }, HOVER_LINGER_MS)
  }

  onUnmounted(cancel)

  return { hovered, enter, leave }
}
