import { onBeforeUnmount, ref, watch, type Ref } from 'vue'

// Fecha no clique fora de `root` e no Escape, devolvendo o foco ao botão que abriu.
export function usePopoverMenu(root: Ref<HTMLElement | undefined>, trigger: Ref<HTMLElement | undefined>) {
  const open = ref(false)

  function onDocumentPointerDown(event: PointerEvent): void {
    if (root.value && !root.value.contains(event.target as Node | null)) open.value = false
  }

  watch(open, (isOpen) => {
    if (isOpen) document.addEventListener('pointerdown', onDocumentPointerDown)
    else document.removeEventListener('pointerdown', onDocumentPointerDown)
  })
  onBeforeUnmount(() => document.removeEventListener('pointerdown', onDocumentPointerDown))

  function close(): void {
    open.value = false
    trigger.value?.focus()
  }

  // O diálogo do card também fecha no Escape: com o menu aberto, só o menu fecha.
  function onEscape(event: KeyboardEvent): void {
    if (!open.value) return
    event.stopPropagation()
    close()
  }

  return { open, close, onEscape, toggle: () => (open.value = !open.value) }
}
