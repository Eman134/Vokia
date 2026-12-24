import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { fileBasename } from '../../workspaceTree/filePresentation'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import { useBacklog } from '../useBacklog'

const VOKIA_FILE_MIME = 'application/x-vokia-file'

// Arquivo arrastado da árvore do workspace vira um pedido novo que cita o caminho.
export function useBoardFileDrop() {
  const { t } = useI18n()
  const backlog = useBacklog()
  const workspaceTree = useWorkspaceTree()
  const over = ref(false)

  function onDragOver(event: DragEvent): void {
    if (!event.dataTransfer?.types.includes(VOKIA_FILE_MIME)) return
    event.preventDefault()
    event.dataTransfer.dropEffect = 'copy'
    over.value = true
  }

  function onDragLeave(event: DragEvent): void {
    const current = event.currentTarget as HTMLElement | null
    const related = event.relatedTarget as Node | null
    if (current && related && current.contains(related)) return
    over.value = false
  }

  function relativePathOf(raw: string): string | null {
    try {
      return (JSON.parse(raw) as { relativePath?: string }).relativePath ?? null
    } catch {
      // Payload de outra origem que não segue o formato da árvore: não cria pedido.
      return null
    }
  }

  function onDrop(event: DragEvent): void {
    over.value = false
    workspaceTree.setDraggingFile(null)
    const raw = event.dataTransfer?.getData(VOKIA_FILE_MIME)
    // Arquivo vindo do sistema segue para a barra, que o anexa ao pedido.
    if (!raw) return
    event.preventDefault()
    const path = relativePathOf(raw)
    if (!path) return
    backlog.startRequest({ title: fileBasename(path), description: t('backlog.relatedFileDescription', { path }) })
  }

  return { over, onDragOver, onDragLeave, onDrop }
}
