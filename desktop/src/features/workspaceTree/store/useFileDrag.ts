import { ref } from 'vue'

const DRAG_START_DISTANCE_PX = 6
const COMPOSER_DROP_ZONE_SELECTOR = '[data-composer-drop-zone]'
export const ARTIFACT_DROP_PREFIX = 'vokia-artifact://'

type DropHandler = (payload: string) => void | Promise<void>

function isOverComposer(x: number, y: number): boolean {
  return Boolean(document.elementFromPoint(x, y)?.closest(COMPOSER_DROP_ZONE_SELECTOR))
}

// Arrastar um arquivo ou artefato do Painel até o campo de mensagem vira menção; o clique que encerra o arrasto não abre o item.
export function useFileDrag(absolutePathOf: (relativePath: string) => string) {
  const draggingFilePath = ref<string | null>(null)
  const dragPointer = ref<{ x: number; y: number } | null>(null)
  const dragOverComposer = ref(false)
  let dropHandler: DropHandler | null = null
  let suppressedClick = false
  let stopActiveDrag: (() => void) | null = null

  function setDraggingFile(relativePath: string | null): void {
    draggingFilePath.value = relativePath
  }

  function registerComposerDropHandler(handler: DropHandler): () => void {
    dropHandler = handler
    return () => {
      if (dropHandler === handler) dropHandler = null
    }
  }

  function consumeSuppressedClick(): boolean {
    const suppressed = suppressedClick
    suppressedClick = false
    return suppressed
  }

  function startPayloadDrag(label: string, dropPayload: string, event: PointerEvent): void {
    if (event.button !== 0) return
    stopActiveDrag?.()
    const start = { x: event.clientX, y: event.clientY }
    let active = false
    let previousCursor = ''

    const cleanup = (): void => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', cleanup)
      if (active) {
        document.body.style.cursor = previousCursor
        document.body.classList.remove('select-none')
      }
      draggingFilePath.value = null
      dragPointer.value = null
      dragOverComposer.value = false
      stopActiveDrag = null
    }

    const activate = (): void => {
      active = true
      previousCursor = document.body.style.cursor
      document.body.style.cursor = 'grabbing'
      document.body.classList.add('select-none')
      draggingFilePath.value = label
    }

    const onMove = (move: PointerEvent): void => {
      if (!active && Math.hypot(move.clientX - start.x, move.clientY - start.y) < DRAG_START_DISTANCE_PX) return
      if (!active) activate()
      dragPointer.value = { x: move.clientX, y: move.clientY }
      dragOverComposer.value = isOverComposer(move.clientX, move.clientY)
    }

    const onUp = (up: PointerEvent): void => {
      const wasActive = active
      const droppedOnComposer = wasActive && isOverComposer(up.clientX, up.clientY)
      cleanup()
      if (wasActive) {
        suppressedClick = true
        requestAnimationFrame(() => (suppressedClick = false))
      }
      if (droppedOnComposer && dropHandler) void dropHandler(dropPayload)
    }

    stopActiveDrag = cleanup
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
    window.addEventListener('pointercancel', cleanup)
  }

  function startFileDrag(relativePath: string, event: PointerEvent): void {
    startPayloadDrag(relativePath, absolutePathOf(relativePath), event)
  }

  function startArtifactDrag(artifactId: string, title: string, event: PointerEvent): void {
    startPayloadDrag(title, `${ARTIFACT_DROP_PREFIX}${artifactId}|${title}`, event)
  }

  function stop(): void {
    stopActiveDrag?.()
  }

  return {
    draggingFilePath,
    dragPointer,
    dragOverComposer,
    setDraggingFile,
    registerComposerDropHandler,
    consumeSuppressedClick,
    startFileDrag,
    startArtifactDrag,
    stop,
  }
}
