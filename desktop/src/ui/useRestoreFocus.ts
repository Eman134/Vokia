import { onBeforeUnmount, watch } from 'vue'

export function useRestoreFocus(active: () => boolean = () => true): void {
  let previousFocus: HTMLElement | null = null

  function restore(): void {
    if (!previousFocus) return
    const target = previousFocus
    previousFocus = null
    if (target.isConnected) target.focus()
  }

  watch(
    active,
    (isOpen) => {
      if (isOpen) {
        previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
      } else {
        restore()
      }
    },
    { immediate: true, flush: 'sync' },
  )

  onBeforeUnmount(restore)
}
