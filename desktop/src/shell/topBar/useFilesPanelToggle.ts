import { computed } from 'vue'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import { useShellLayout } from '../useShellLayout'

export function useFilesPanelToggle() {
  const shellLayout = useShellLayout()
  const workspaceTree = useWorkspaceTree()
  const available = computed(() => workspaceTree.available)
  const shown = computed(() => shellLayout.showFilesEdgeTab && workspaceTree.visible)

  // Com a aba lateral escondida o painel não é montado: o primeiro clique a mostra e fixa o painel aberto.
  function toggle(): void {
    if (!shellLayout.showFilesEdgeTab) {
      shellLayout.set('showFilesEdgeTab', true)
      workspaceTree.setPinned(true)
    } else if (workspaceTree.visible) {
      workspaceTree.toggleOpen()
    } else {
      workspaceTree.setPinned(true)
    }
  }

  return { available, shown, toggle }
}
