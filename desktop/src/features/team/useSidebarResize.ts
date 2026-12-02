import { onUnmounted, ref, type Ref } from 'vue'

export const MIN_SIDEBAR_WIDTH = 160
export const MAX_SIDEBAR_WIDTH = 520
const MIN_CONVERSATION_WIDTH = 280
const FALLBACK_DEFAULT_WIDTH = 256
const KEYBOARD_STEP = 16
const STORAGE_KEY = 'vokia:team-sidebar-width'

function readStoredWidth(): number | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (raw === null) return null
    const parsed = Number(raw)
    if (!Number.isFinite(parsed)) return null
    return Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, Math.round(parsed)))
  } catch {
    return null
  }
}

function writeStoredWidth(value: number | null): void {
  try {
    if (value === null) {
      window.localStorage.removeItem(STORAGE_KEY)
    } else {
      window.localStorage.setItem(STORAGE_KEY, String(value))
    }
  } catch {
    // Ignora falha de acesso/quota ao localStorage: a largura segue em memória.
  }
}

export function useSidebarResize(asideRef: Ref<HTMLElement | null>) {
  const width = ref<number | null>(readStoredWidth())
  const isResizing = ref(false)

  let startX = 0
  let startWidth = 0
  let savedCursor = ''
  let savedUserSelect = ''

  function maxAllowedWidth(): number {
    const parentWidth = asideRef.value?.parentElement?.clientWidth ?? 0
    if (parentWidth <= 0) return MAX_SIDEBAR_WIDTH
    return Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, parentWidth - MIN_CONVERSATION_WIDTH))
  }

  function clampWidth(value: number): number {
    return Math.min(maxAllowedWidth(), Math.max(MIN_SIDEBAR_WIDTH, Math.round(value)))
  }

  function onPointerMove(event: PointerEvent): void {
    width.value = clampWidth(startWidth + (event.clientX - startX))
  }

  function stopResize(): void {
    if (!isResizing.value) return
    isResizing.value = false
    window.removeEventListener('pointermove', onPointerMove)
    window.removeEventListener('pointerup', stopResize)
    window.removeEventListener('pointercancel', stopResize)
    document.body.style.cursor = savedCursor
    document.body.style.userSelect = savedUserSelect
    writeStoredWidth(width.value)
  }

  function startResize(event: PointerEvent): void {
    if (event.button !== 0 || !asideRef.value) return
    event.preventDefault()

    startX = event.clientX
    startWidth = asideRef.value.getBoundingClientRect().width
    width.value = clampWidth(startWidth)
    isResizing.value = true

    savedCursor = document.body.style.cursor
    savedUserSelect = document.body.style.userSelect
    document.body.style.cursor = 'col-resize'
    document.body.style.userSelect = 'none'

    window.addEventListener('pointermove', onPointerMove)
    window.addEventListener('pointerup', stopResize)
    window.addEventListener('pointercancel', stopResize)
  }

  function resetWidth(): void {
    width.value = null
    writeStoredWidth(null)
  }

  function onResizeKeyDown(event: KeyboardEvent): void {
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.preventDefault()
      const current = width.value ?? asideRef.value?.getBoundingClientRect().width ?? FALLBACK_DEFAULT_WIDTH
      const delta = (event.shiftKey ? KEYBOARD_STEP * 2 : KEYBOARD_STEP) * (event.key === 'ArrowLeft' ? -1 : 1)
      width.value = clampWidth(current + delta)
      writeStoredWidth(width.value)
      return
    }
    if (event.key === 'Home') {
      event.preventDefault()
      resetWidth()
    }
  }

  onUnmounted(stopResize)

  return {
    width,
    isResizing,
    startResize,
    resetWidth,
    onResizeKeyDown,
  }
}
