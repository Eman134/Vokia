import { onBeforeUnmount, watch, type Ref } from 'vue'

// Rola só a própria lista: scrollIntoView arrastaria também os ancestrais da barra.
export function useRevealStep(list: Ref<HTMLElement | undefined>, index: () => number): void {
  function reveal(): void {
    const container = list.value
    const item = container?.children[index()]
    if (!container || !item) return
    const view = container.getBoundingClientRect()
    const box = item.getBoundingClientRect()
    if (box.left < view.left) container.scrollLeft -= view.left - box.left
    else if (box.right > view.right) container.scrollLeft += box.right - view.right
  }

  const observer = new ResizeObserver(reveal)

  watch(list, (element) => {
    observer.disconnect()
    if (element) observer.observe(element)
  })
  watch(index, reveal, { flush: 'post' })
  onBeforeUnmount(() => observer.disconnect())
}
