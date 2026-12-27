import { onScopeDispose, readonly, ref, type Ref } from 'vue'

const hasDocument = typeof document !== 'undefined'
const visible = ref(!hasDocument || document.visibilityState !== 'hidden')

function syncPageHiddenAttribute(): void {
  if (!hasDocument) return
  document.documentElement.toggleAttribute('data-page-hidden', document.visibilityState === 'hidden')
}

if (hasDocument) {
  syncPageHiddenAttribute()
  document.addEventListener('visibilitychange', () => {
    visible.value = document.visibilityState !== 'hidden'
    syncPageHiddenAttribute()
  })
}

export function installPageVisibilitySync(): void {
  syncPageHiddenAttribute()
}

// Janela à vista: falso minimizada ou só na bandeja.
export function usePageVisible(): Readonly<Ref<boolean>> {
  return readonly(visible)
}

const focused = ref(!hasDocument || document.hasFocus())

if (hasDocument) {
  // `hasFocus` segue verdadeiro com o foco num iframe da própria página, que dispara `blur` na janela.
  const syncFocus = (): void => {
    focused.value = document.hasFocus()
  }
  window.addEventListener('focus', syncFocus)
  window.addEventListener('blur', syncFocus)
}

// Janela em primeiro plano: falso quando o usuário está em outro programa.
export function usePageFocused(): Readonly<Ref<boolean>> {
  return readonly(focused)
}

// Intervalo de quem só alimenta a tela: para com a janela escondida e, na volta, roda na hora para não mostrar valor velho.
export function startVisibleInterval(tick: () => void, periodMs: number): () => void {
  let timer: ReturnType<typeof setInterval> | null = null

  function pause(): void {
    if (timer !== null) clearInterval(timer)
    timer = null
  }

  function sync(): void {
    if (document.visibilityState === 'hidden') return pause()
    if (timer !== null) return
    tick()
    timer = setInterval(tick, periodMs)
  }

  if (!hasDocument) {
    timer = setInterval(tick, periodMs)
    return pause
  }
  if (document.visibilityState !== 'hidden') timer = setInterval(tick, periodMs)
  document.addEventListener('visibilitychange', sync)
  return () => {
    document.removeEventListener('visibilitychange', sync)
    pause()
  }
}

export function useVisibleInterval(tick: () => void, periodMs: number): void {
  onScopeDispose(startVisibleInterval(tick, periodMs))
}
