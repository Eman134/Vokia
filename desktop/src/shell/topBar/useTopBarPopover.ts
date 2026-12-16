import { ref } from 'vue'
import { usePopoverMenu } from '../../ui/usePopoverMenu'

// Cada menu da barra cuida do próprio estado; abrir outro conta como clique fora e fecha o anterior.
export function useTopBarPopover() {
  const root = ref<HTMLElement>()
  const trigger = ref<HTMLElement>()
  const popover = usePopoverMenu(root, trigger)

  function closeAfter(action: () => void): void {
    popover.open.value = false
    action()
  }

  return { root, trigger, ...popover, closeAfter }
}
