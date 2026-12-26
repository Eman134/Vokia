import { onUnmounted, ref, watch } from 'vue'

const HOVER_LINGER_MS = 1400
const UNMOUNT_GRACE_MS = 350

// Estado compartilhado entre instâncias da ActionBar: ao trocar de thread (ex.: conversa livre ↔ card
// ou sala vazia ↔ sala com mensagens), a pílula desmonta e remonta já expandida, sem pulsar fechando/abrindo.
const hovered = ref(false)
const activePills = new Set<() => HTMLElement | null>()
let lingerTimer: ReturnType<typeof setTimeout> | undefined
let unmountTimer: ReturnType<typeof setTimeout> | undefined
let listening = false

function clearLinger(): void {
  clearTimeout(lingerTimer)
  lingerTimer = undefined
}

function isAnyPillHovered(): boolean {
  for (const getPill of activePills) {
    if (getPill()?.matches(':hover')) return true
  }
  return false
}

function scheduleLeave(): void {
  if (lingerTimer !== undefined) return
  lingerTimer = setTimeout(() => {
    lingerTimer = undefined
    if (isAnyPillHovered()) return
    hovered.value = false
  }, HOVER_LINGER_MS)
}

function reconcileHover(): void {
  if (activePills.size === 0) return
  if (isAnyPillHovered()) clearLinger()
  else scheduleLeave()
}

function syncDocumentListener(isHovered: boolean): void {
  if (isHovered && !listening) {
    document.addEventListener('pointermove', reconcileHover)
    listening = true
  } else if (!isHovered && listening) {
    document.removeEventListener('pointermove', reconcileHover)
    listening = false
  }
}

watch(hovered, syncDocumentListener)

// Mantém a pílula expandida durante navegações disparadas pela própria barra (ex.: troca de thread).
export function holdBarExpanded(): void {
  clearLinger()
  hovered.value = true
  scheduleLeave()
}

// Cursor sobre a pílula, com uma folga antes de recolher.
export function useBarHover(pill: () => HTMLElement | null) {
  clearTimeout(unmountTimer)
  unmountTimer = undefined
  activePills.add(pill)

  function onPointerEnter(): void {
    clearLinger()
    hovered.value = true
  }

  function onPointerLeave(): void {
    clearLinger()
    scheduleLeave()
  }

  onUnmounted(() => {
    activePills.delete(pill)
    if (activePills.size > 0) return
    clearTimeout(unmountTimer)
    unmountTimer = setTimeout(() => {
      unmountTimer = undefined
      if (activePills.size > 0) return
      clearLinger()
      hovered.value = false
    }, UNMOUNT_GRACE_MS)
  })

  return { hovered, onPointerEnter, onPointerLeave }
}
