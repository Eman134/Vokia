import { onBeforeUnmount, ref, watch, type Ref } from 'vue'

const EDGE_GAP_PX = 16
const ANCHOR_GAP_PX = 8

// Popover teleportado para o body: nenhum contêiner rolável (corpo de modal) o recorta.
export function useAnchoredPopover(
  anchor: Ref<HTMLElement | null>,
  popover: Ref<HTMLElement | null>,
  align: () => 'left' | 'right',
) {
  const style = ref<Record<string, string>>({})
  const observer = new ResizeObserver(() => requestAnimationFrame(place))

  function place(): void {
    if (!anchor.value || !popover.value) return
    const target = anchor.value.getBoundingClientRect()
    const { offsetWidth: width, scrollHeight: height } = popover.value
    const below = target.bottom + ANCHOR_GAP_PX
    const above = target.top - ANCHOR_GAP_PX - height
    const lowest = window.innerHeight - EDGE_GAP_PX - height
    const top = below <= lowest ? below : above >= EDGE_GAP_PX ? above : Math.max(EDGE_GAP_PX, lowest)
    const wanted = align() === 'right' ? target.right - width : target.left
    const left = Math.max(EDGE_GAP_PX, Math.min(wanted, window.innerWidth - EDGE_GAP_PX - width))
    style.value = { top: `${top}px`, left: `${left}px`, maxHeight: `${window.innerHeight - 2 * EDGE_GAP_PX}px` }
  }

  function detach(): void {
    observer.disconnect()
    window.removeEventListener('resize', place)
    window.removeEventListener('scroll', place, true)
  }

  watch(
    popover,
    (node) => {
      detach()
      if (!node) return
      observer.observe(node)
      window.addEventListener('resize', place)
      window.addEventListener('scroll', place, true)
      place()
    },
    { flush: 'post' },
  )
  onBeforeUnmount(detach)

  return { style }
}
