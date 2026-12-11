import { nextTick, watch, type Ref } from 'vue'

/** Mantém a opção ativa visível dentro do contêiner rolável de menus de autocomplete. */
export function useMenuActiveScroll(
  containerRef: Ref<HTMLElement | null>,
  activeIndex: () => number,
  itemCount: () => number,
): void {
  watch(
    () => [activeIndex(), itemCount()] as const,
    ([index]) => {
      void nextTick(() => {
        const container = containerRef.value
        if (!container) return
        if (index === 0) {
          container.scrollTop = 0
          return
        }
        container.querySelector<HTMLElement>('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
      })
    },
    { immediate: true },
  )
}
