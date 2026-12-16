import { onUnmounted, ref } from 'vue'

const HINT_MS = 4000

// Aviso curto que some sozinho; um aviso novo reinicia a contagem.
export function useTransientHint() {
  const hint = ref<string | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null

  function stopTimer(): void {
    if (timer !== null) clearTimeout(timer)
    timer = null
  }

  function show(text: string): void {
    hint.value = text
    stopTimer()
    timer = setTimeout(() => {
      hint.value = null
      timer = null
    }, HINT_MS)
  }

  onUnmounted(stopTimer)

  return { hint, show }
}
