import { computed, onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'

// Mesma folga de 1rem do max-w-[calc(100vw-2rem)] dos popovers.
const EDGE_GAP_PX = 16

// Popover `absolute` ancorado num ícone não enxerga a borda da janela: desloca na horizontal só o que passar dela.
// Margem em vez de translate, porque as classes de centralização do Tailwind já usam a propriedade translate.
export function useViewportClamp(el: Ref<HTMLElement | undefined>) {
  const shift = ref(0)
  let frame = 0
  const observer = new ResizeObserver(schedule)

  function measure(): void {
    frame = 0
    if (!el.value) return
    const rect = el.value.getBoundingClientRect()
    const naturalLeft = rect.left - shift.value
    const naturalRight = rect.right - shift.value
    const overflowRight = Math.min(0, window.innerWidth - EDGE_GAP_PX - naturalRight)
    shift.value = Math.max(overflowRight, EDGE_GAP_PX - naturalLeft)
  }

  function schedule(): void {
    if (!frame) frame = requestAnimationFrame(measure)
  }

  // O popover costuma ficar atrás de um v-if: mede cada vez que o elemento aparece e zera quando some.
  watch(
    el,
    (node) => {
      observer.disconnect()
      if (!node) {
        shift.value = 0
        return
      }
      observer.observe(node)
      schedule()
    },
    { flush: 'post' },
  )
  onMounted(() => {
    window.addEventListener('resize', schedule)
    schedule()
  })
  onBeforeUnmount(() => {
    window.removeEventListener('resize', schedule)
    observer.disconnect()
    if (frame) cancelAnimationFrame(frame)
  })

  return { shift, style: computed(() => ({ marginLeft: `${shift.value}px` })) }
}
