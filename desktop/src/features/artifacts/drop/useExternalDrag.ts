import { onMounted, onUnmounted, ref } from 'vue'
import { carriesContent } from './droppedContent'

interface ExternalDragInput {
  accepts: (event: DragEvent) => boolean
  onDrop: (transfer: DataTransfer) => void
}

// Só o que vem de fora do app: um arrasto iniciado aqui dentro dispara dragstart no próprio documento.
export function useExternalDrag({ accepts: wanted, onDrop }: ExternalDragInput) {
  const dragging = ref(false)
  let internal = false

  const startInternal = (): void => void (internal = true)
  const endInternal = (): void => void (internal = false)

  function accepts(event: DragEvent): boolean {
    return !internal && carriesContent(event) && wanted(event)
  }

  function takeOver(event: DragEvent): void {
    event.preventDefault()
    event.stopPropagation()
  }

  function over(event: DragEvent): void {
    if (!accepts(event)) return
    takeOver(event)
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy'
    dragging.value = true
  }

  function leave(event: DragEvent): void {
    if (event.relatedTarget === null) dragging.value = false
  }

  function drop(event: DragEvent): void {
    const accepted = accepts(event)
    dragging.value = false
    if (!accepted || !event.dataTransfer) return
    takeOver(event)
    onDrop(event.dataTransfer)
  }

  // Na captura, a página recebe o conteúdo antes da barra e dos compositores, que o tratariam como anexo.
  const handlers = { dragstart: startInternal, dragend: endInternal, dragenter: over, dragover: over, dragleave: leave, drop }

  onMounted(() => {
    for (const [type, handler] of Object.entries(handlers)) window.addEventListener(type, handler as EventListener, true)
  })
  onUnmounted(() => {
    for (const [type, handler] of Object.entries(handlers)) window.removeEventListener(type, handler as EventListener, true)
  })

  return { dragging }
}
