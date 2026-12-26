import { computed, onBeforeUnmount, onMounted, ref, watch, type ComputedRef, type CSSProperties, type Ref } from 'vue'

const EDGE_GAP_PX = 16
const ANCHOR_GAP_PX = 8

export type AnchoredAlign = 'left' | 'right' | 'center'
export type AnchoredPlacement = 'up' | 'down'

export interface UseAnchoredPopoverOptions {
  anchor: () => HTMLElement | null | undefined
  panel: Ref<HTMLElement | undefined>
  active: () => boolean
  placement?: () => AnchoredPlacement
  align?: () => AnchoredAlign
  gap?: number
  estimatedWidth?: number
}

export function useAnchoredPopover(
  anchor: Ref<HTMLElement | null>,
  popover: Ref<HTMLElement | null>,
  align: () => 'left' | 'right',
): { style: Ref<Record<string, string>> }
export function useAnchoredPopover(options: UseAnchoredPopoverOptions): {
  style: ComputedRef<CSSProperties>
  shifted: ComputedRef<boolean>
  schedule: () => void
}
// Popover teleportado para o body: nenhum contêiner rolável (corpo de modal) ou `@container` o recorta.
export function useAnchoredPopover(
  anchorOrOptions: Ref<HTMLElement | null> | UseAnchoredPopoverOptions,
  popover?: Ref<HTMLElement | null>,
  align?: () => 'left' | 'right',
): { style: Ref<Record<string, string>> } | { style: ComputedRef<CSSProperties>; shifted: ComputedRef<boolean>; schedule: () => void } {
  if (popover && align) {
    return useLegacyAnchoredPopover(anchorOrOptions as Ref<HTMLElement | null>, popover, align)
  }
  return useOptionsAnchoredPopover(anchorOrOptions as UseAnchoredPopoverOptions)
}

function useLegacyAnchoredPopover(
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

function useOptionsAnchoredPopover(options: UseAnchoredPopoverOptions) {
  const gap = options.gap ?? ANCHOR_GAP_PX
  const pos = ref<{ left: number; top?: number; bottom?: number; shifted: boolean } | null>(null)
  let frame = 0
  const observer = new ResizeObserver(schedule)

  function measure(): void {
    frame = 0
    const anchor = options.anchor()
    if (!options.active() || !anchor) {
      pos.value = null
      return
    }
    const anchorRect = anchor.getBoundingClientRect()
    const width = options.panel.value?.offsetWidth || options.estimatedWidth || 320
    const align = options.align?.() ?? 'left'
    const placement = options.placement?.() ?? 'up'

    let desiredLeft = anchorRect.left
    if (align === 'right') desiredLeft = anchorRect.right - width
    else if (align === 'center') desiredLeft = anchorRect.left + anchorRect.width / 2 - width / 2

    const maxLeft = Math.max(EDGE_GAP_PX, window.innerWidth - EDGE_GAP_PX - width)
    const left = Math.min(Math.max(EDGE_GAP_PX, desiredLeft), maxLeft)
    const shifted = left < desiredLeft

    if (placement === 'down') {
      pos.value = { left, top: Math.max(EDGE_GAP_PX, anchorRect.bottom + gap), shifted }
    } else {
      pos.value = { left, bottom: Math.max(EDGE_GAP_PX, window.innerHeight - anchorRect.top + gap), shifted }
    }
  }

  function schedule(): void {
    if (!frame) frame = requestAnimationFrame(measure)
  }

  watch(
    [options.active, options.anchor, options.panel],
    ([isActive, anchor, panelEl]) => {
      observer.disconnect()
      if (!isActive) {
        pos.value = null
        return
      }
      if (anchor) observer.observe(anchor)
      if (panelEl) observer.observe(panelEl)
      schedule()
    },
    { flush: 'post', immediate: true },
  )

  onMounted(() => {
    window.addEventListener('resize', schedule)
    window.addEventListener('scroll', schedule, true)
  })
  onBeforeUnmount(() => {
    observer.disconnect()
    if (frame) cancelAnimationFrame(frame)
    window.removeEventListener('resize', schedule)
    window.removeEventListener('scroll', schedule, true)
  })

  const style = computed<CSSProperties>(() => {
    if (!pos.value) return { visibility: 'hidden' }
    return {
      left: `${pos.value.left}px`,
      ...(pos.value.top !== undefined ? { top: `${pos.value.top}px` } : {}),
      ...(pos.value.bottom !== undefined ? { bottom: `${pos.value.bottom}px` } : {}),
    }
  })

  const shifted = computed(() => pos.value?.shifted ?? false)

  return { style, shifted, schedule }
}
