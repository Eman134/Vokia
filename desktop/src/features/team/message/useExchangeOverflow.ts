import { nextTick, onMounted, onUnmounted, ref, watch, type Ref } from 'vue'

// Folga em px para arredondamento de layout não ligar o botão "expandir" à toa.
const OVERFLOW_TOLERANCE_PX = 2

export function useExchangeOverflow(text: Ref<string>) {
  const expanded = ref(false)
  const body = ref<HTMLElement | null>(null)
  const overflowing = ref(false)
  let observer: ResizeObserver | null = null

  function measure(): void {
    if (expanded.value) return
    const el = body.value
    overflowing.value = el ? el.scrollHeight > el.clientHeight + OVERFLOW_TOLERANCE_PX : false
  }

  function observe(el: HTMLElement): void {
    if (typeof ResizeObserver === 'undefined') return
    observer ??= new ResizeObserver(measure)
    observer.observe(el)
  }

  onMounted(() => {
    if (!body.value) return
    void nextTick(measure)
    observe(body.value)
  })
  onUnmounted(() => {
    observer?.disconnect()
    observer = null
  })
  watch(text, (value) => {
    if (value) void nextTick(measure)
  })
  watch(body, (el, previous) => {
    if (previous) observer?.unobserve(previous)
    if (!el) return
    observe(el)
    void nextTick(measure)
  })

  return { expanded, body, overflowing }
}
