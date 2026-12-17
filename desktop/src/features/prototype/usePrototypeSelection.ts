import { ref, type ComputedRef, type Ref } from 'vue'
import type { HtmlElementSelection } from './prototypeHtmlBridge'

export type EditMode = 'agent' | 'comment'

const STAGE_MIN_OFFSET = 20
const EDIT_BOX_GAP_PX = 12
const CANVAS_LAYER = 'canvas'

// Botão direito escolhe o alvo e abre o menu; "Alterar" e "Comentar" abrem a caixa junto ao elemento.
export function usePrototypeSelection(stage: Ref<HTMLElement | undefined>, zoom: ComputedRef<number>) {
  const frameId = ref<string | null>(null)
  const layerId = ref<string | null>(null)
  const element = ref<HtmlElementSelection | null>(null)
  const editBoxPos = ref<{ x: number; y: number } | null>(null)
  const editMode = ref<EditMode | null>(null)
  const menu = ref<{ x: number; y: number } | null>(null)

  function stagePoint(clientX: number, clientY: number): { x: number; y: number } | null {
    const rect = stage.value?.getBoundingClientRect()
    if (!rect) return null
    return {
      x: Math.max(STAGE_MIN_OFFSET, (clientX - rect.left) / zoom.value),
      y: Math.max(STAGE_MIN_OFFSET, (clientY - rect.top) / zoom.value),
    }
  }

  function openMenu(clientX: number, clientY: number): void {
    menu.value = { x: clientX, y: clientY }
    editMode.value = null
  }

  function selectElement({ selection, iframeRect }: { selection: HtmlElementSelection; iframeRect: DOMRect }, withMenu = true): void {
    element.value = selection
    frameId.value = selection.frameId
    layerId.value = selection.selector || selection.tag
    const scale = zoom.value
    const bottom = iframeRect.top + (selection.rect.top + selection.rect.height) * scale
    editBoxPos.value = stagePoint(iframeRect.left + selection.rect.left * scale, bottom + EDIT_BOX_GAP_PX * scale)
    if (withMenu) openMenu(iframeRect.left + selection.pointer.x * scale, iframeRect.top + selection.pointer.y * scale)
  }

  function selectCanvas(event: MouseEvent): void {
    event.preventDefault()
    frameId.value = null
    element.value = null
    layerId.value = CANVAS_LAYER
    editBoxPos.value = stagePoint(event.clientX, event.clientY)
    openMenu(event.clientX, event.clientY)
  }

  function clear(): void {
    layerId.value = null
    frameId.value = null
    element.value = null
    editBoxPos.value = null
    editMode.value = null
    menu.value = null
  }

  function startEdit(mode: EditMode): void {
    menu.value = null
    editMode.value = mode
  }

  function closeMenu(): void {
    menu.value = null
    if (!editMode.value) clear()
  }

  return { frameId, layerId, element, editBoxPos, editMode, menu, selectElement, selectCanvas, clear, startEdit, closeMenu }
}
