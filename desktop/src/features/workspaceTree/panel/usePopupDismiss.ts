import { onMounted, onUnmounted, type Ref } from 'vue'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { TREE_MENU_SELECTOR } from './treePanelShared'

// Solto e sem arquivo aberto, o painel é um popup: fecha no clique fora e no Escape.
export function usePopupDismiss(panel: Ref<HTMLElement | undefined>) {
  const tree = useWorkspaceTree()
  const behavesAsPopup = () => tree.visible && !tree.pinned && tree.activeFilePath === null

  function onPointerDown(event: PointerEvent): void {
    const target = event.target as Element | null
    const inside = panel.value?.contains(target) || target?.closest(TREE_MENU_SELECTOR)
    if (behavesAsPopup() && target && !inside) tree.closePopup()
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && behavesAsPopup()) tree.closePopup()
  }

  onMounted(() => {
    document.addEventListener('pointerdown', onPointerDown)
    document.addEventListener('keydown', onKeydown)
  })
  onUnmounted(() => {
    document.removeEventListener('pointerdown', onPointerDown)
    document.removeEventListener('keydown', onKeydown)
  })
}
