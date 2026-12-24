import { onBeforeUnmount, ref, watch, type Ref } from 'vue'

export const useElementWidth = (element: Ref<HTMLElement | null>): Ref<number> => useElementSide(element, 'width')
export const useElementHeight = (element: Ref<HTMLElement | null>): Ref<number> => useElementSide(element, 'height')

// Medida atual de um elemento, acompanhando redimensionamentos; 0 enquanto ele não existe.
function useElementSide(element: Ref<HTMLElement | null>, side: 'width' | 'height'): Ref<number> {
  const size = ref(0)
  let frame = 0
  // Quem consome costuma mudar o layout: aplicar no quadro seguinte evita o laço do ResizeObserver.
  const observer = new ResizeObserver(([entry]) => {
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(() => (size.value = entry?.contentRect[side] ?? 0))
  })
  watch(element, (next) => {
    observer.disconnect()
    size.value = 0
    if (next) observer.observe(next)
  })
  onBeforeUnmount(() => {
    cancelAnimationFrame(frame)
    observer.disconnect()
  })
  return size
}
