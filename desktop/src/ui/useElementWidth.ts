import { onBeforeUnmount, ref, watch, type Ref } from 'vue'

// Largura atual de um elemento, acompanhando redimensionamentos; 0 enquanto ele não existe.
export function useElementWidth(element: Ref<HTMLElement | null>): Ref<number> {
  const width = ref(0)
  let frame = 0
  // Quem consome costuma mudar o layout: aplicar no quadro seguinte evita o laço do ResizeObserver.
  const observer = new ResizeObserver(([entry]) => {
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(() => (width.value = entry?.contentRect.width ?? 0))
  })
  watch(element, (next) => {
    observer.disconnect()
    width.value = 0
    if (next) observer.observe(next)
  })
  onBeforeUnmount(() => {
    cancelAnimationFrame(frame)
    observer.disconnect()
  })
  return width
}
