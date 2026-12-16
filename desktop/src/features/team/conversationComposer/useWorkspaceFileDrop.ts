import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listenFileDropEvents } from '../../attachments/attachmentsApi'
import { useProjects } from '../../projects/useProjects'
import { fileBasename, fileIconSpec } from '../../workspaceTree/filePresentation'
import { ARTIFACT_DROP_PREFIX } from '../../workspaceTree/store/useFileDrag'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import type { ComposerAttachments } from '../composer/composerTypes'

const VOKIA_FILE_MIME = 'application/x-vokia-file'
const OS_FILES_TYPE = 'Files'

interface FileDropInput {
  attachments: ComposerAttachments
  disabled: () => boolean
  insertText: (text: string) => void
}

function toPosix(path: string): string {
  return path.replace(/\\/g, '/')
}

// Arquivo do projeto vira menção `[nome](file://caminho)`; arquivo de fora do app vira anexo.
export function useWorkspaceFileDrop({ attachments, disabled, insertText }: FileDropInput) {
  const workspaceTree = useWorkspaceTree()
  const projects = useProjects()
  const dragOverFile = ref(false)
  const isDragOver = computed(() => !disabled() && (dragOverFile.value || workspaceTree.dragOverComposer))
  const showDropTarget = computed(() => !disabled() && (dragOverFile.value || workspaceTree.draggingFilePath !== null))
  const draggingPath = computed(() => workspaceTree.draggingFilePath)
  const draggingLabel = computed(() => (draggingPath.value ? fileBasename(draggingPath.value) : null))
  const draggingIcon = computed(() => (draggingPath.value ? fileIconSpec(draggingPath.value) : null))

  function relativeToProject(absolutePath: string): string {
    const path = toPosix(absolutePath)
    const root = projects.selected?.path ? toPosix(projects.selected.path).replace(/\/$/, '') : ''
    return root && path.startsWith(`${root}/`) ? path.slice(root.length + 1) : path
  }

  function insertFileMention(absolutePath: string, relativePath?: string): void {
    const relative = (relativePath && toPosix(relativePath)) || relativeToProject(absolutePath)
    insertText(`[${fileBasename(relative)}](file://${relative})`)
  }

  function isFileDrag(event: DragEvent): boolean {
    const types = event.dataTransfer?.types
    return Boolean(types && (types.includes(VOKIA_FILE_MIME) || types.includes(OS_FILES_TYPE)))
  }

  function onDragOver(event: DragEvent): void {
    if (!isFileDrag(event) || disabled()) return
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy'
    dragOverFile.value = true
  }

  function onDragLeave(event: DragEvent): void {
    const current = event.currentTarget as HTMLElement | null
    const related = event.relatedTarget as Node | null
    if (current && related && current.contains(related)) return
    dragOverFile.value = false
  }

  function projectFileOf(payload: string): { absolutePath: string; relativePath?: string } | null {
    try {
      const parsed = JSON.parse(payload) as { absolutePath?: string; relativePath?: string }
      return parsed.absolutePath ? { absolutePath: parsed.absolutePath, relativePath: parsed.relativePath } : null
    } catch {
      return null
    }
  }

  async function onDrop(event: DragEvent): Promise<void> {
    dragOverFile.value = false
    workspaceTree.setDraggingFile(null)
    if (disabled() || !event.dataTransfer) return
    const projectFile = projectFileOf(event.dataTransfer.getData(VOKIA_FILE_MIME))
    if (projectFile) {
      insertFileMention(projectFile.absolutePath, projectFile.relativePath)
      return
    }
    if (event.dataTransfer.files.length > 0) await attachments.addFiles([...event.dataTransfer.files])
  }

  let unregisterDropHandler: (() => void) | null = null
  let stopNativeDrops: (() => void) | undefined
  let unmounted = false

  onMounted(() => {
    unregisterDropHandler = workspaceTree.registerComposerDropHandler(async (payload) => {
      if (disabled()) return
      if (payload.startsWith(ARTIFACT_DROP_PREFIX)) {
        const rest = payload.slice(ARTIFACT_DROP_PREFIX.length)
        const sep = rest.indexOf('|')
        const id = sep >= 0 ? rest.slice(0, sep) : rest
        const title = sep >= 0 ? rest.slice(sep + 1) : id
        insertText(`[${title}](artifact://${id})`)
        return
      }
      insertFileMention(payload)
    })
    void listenFileDropEvents({
      onHover(over) {
        if (!disabled()) dragOverFile.value = over
      },
      onDrop(paths) {
        dragOverFile.value = false
        if (!disabled() && paths.length > 0) void attachments.addPaths(paths)
      },
    })
      .then((stop) => {
        // O listener nativo pode chegar depois de o campo já ter saído da tela.
        if (unmounted) stop()
        else stopNativeDrops = stop
      })
      .catch(() => {})
  })
  onUnmounted(() => {
    unmounted = true
    stopNativeDrops?.()
    unregisterDropHandler?.()
  })

  return { isDragOver, showDropTarget, draggingLabel, draggingIcon, onDragOver, onDragLeave, onDrop }
}
