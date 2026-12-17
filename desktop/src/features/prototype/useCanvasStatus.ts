import { onBeforeUnmount, ref } from 'vue'

const STATUS_VISIBLE_MS = 3500

export interface CanvasStatus {
  text: string
  error: boolean
}

// O feed da conversa não aparece nesta tela: o retorno das ações fica no próprio canvas.
export function useCanvasStatus() {
  const status = ref<CanvasStatus | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null

  function showStatus(text: string, error = false): void {
    status.value = { text, error }
    if (timer !== null) clearTimeout(timer)
    timer = setTimeout(() => (status.value = null), STATUS_VISIBLE_MS)
  }

  function showError(error: unknown): void {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }

  onBeforeUnmount(() => {
    if (timer !== null) clearTimeout(timer)
  })

  return { status, showStatus, showError }
}
