import { onUnmounted, ref, watch } from 'vue'

const HOVER_LINGER_MS = 1400

// Cursor sobre a pílula, com uma folga antes de recolher.
export function useBarHover(pill: () => HTMLElement | null) {
  const hovered = ref(false)
  let lingerTimer: ReturnType<typeof setTimeout> | undefined

  function onPointerEnter(): void {
    clearTimeout(lingerTimer)
    hovered.value = true
  }

  function onPointerLeave(): void {
    clearTimeout(lingerTimer)
    lingerTimer = setTimeout(() => {
      hovered.value = false
    }, HOVER_LINGER_MS)
  }

  function reconcileHover(): void {
    if (!pill()?.matches(':hover')) onPointerLeave()
  }

  // O pointerleave se perde quando a pílula muda sob o cursor parado; sem reconciliar, hovered fica true e a barra não recolhe.
  watch(hovered, (isHovered, _previous, onCleanup) => {
    if (!isHovered) return
    document.addEventListener('pointermove', reconcileHover)
    onCleanup(() => document.removeEventListener('pointermove', reconcileHover))
  })

  onUnmounted(() => clearTimeout(lingerTimer))

  return { hovered, onPointerEnter, onPointerLeave }
}
