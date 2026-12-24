import { computed } from 'vue'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import { useSidePanel } from '../../sidePanel/useSidePanel'
import { usePtyTerminals } from '../../terminal/usePtyTerminals'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import { useFlow } from '../useFlow'

// Com o protótipo no panel a barra vai para cima dele, e a conversa ao lado fica só com o próprio compositor.
export function useBarPlacement() {
  const editor = usePrototypeEditor()
  const sidePanel = useSidePanel()
  const terminals = usePtyTerminals()
  const tree = useWorkspaceTree()
  const flow = useFlow()

  const overPrototype = computed(
    () =>
      editor.active &&
      editor.inPanel &&
      sidePanel.columnShown &&
      !flow.active &&
      (!terminals.workspaceOpen || tree.editorLayout === 'full'),
  )

  return { overPrototype }
}
