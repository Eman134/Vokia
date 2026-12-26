import { ref, type Ref } from 'vue'
import { useDismiss } from './useDismiss'

// Fecha no clique fora de `root` e no Escape, devolvendo o foco ao botão que abriu.
export function usePopoverMenu(root: Ref<HTMLElement | undefined>, trigger: Ref<HTMLElement | undefined>) {
  const open = ref(false)

  function close(): void {
    open.value = false
    trigger.value?.focus()
  }

  useDismiss({
    active: () => open.value,
    roots: () => [root.value],
    onOutside: () => (open.value = false),
    onEscape: close,
  })

  return { open, close, toggle: () => (open.value = !open.value) }
}
