import { computed } from 'vue'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'

export function useFilesPanelToggle() {
  const workspaceTree = useWorkspaceTree()
  const available = computed(() => workspaceTree.available)
  const shown = computed(() => workspaceTree.visible)

  // Pelo botão do topo o painel abre fixado, ao lado do conteúdo.
  function toggle(): void {
    if (workspaceTree.visible) workspaceTree.toggleOpen()
    else workspaceTree.setPinned(true)
  }

  return { available, shown, toggle }
}
