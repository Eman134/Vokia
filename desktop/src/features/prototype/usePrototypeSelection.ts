import { computed, ref, type ComputedRef, type Ref } from 'vue'
import { t } from '../../i18n'
import type { FrameSelectEvent, HtmlElementSelection, PrototypeArea } from './prototypeHtmlBridge'

export type EditMode = 'agent' | 'comment'

const STAGE_MIN_OFFSET = 20
const EDIT_BOX_GAP_PX = 12
const CANVAS_LAYER = 'canvas'

const sameElement = (a: HtmlElementSelection, b: { frameId: string; path: string }) => a.frameId === b.frameId && a.path === b.path

// Direito seleciona e abre o menu; na ferramenta Selecionar o esquerdo só seleciona. Shift/Ctrl soma, inclusive entre frames.
// Uma área marcada é o próprio alvo: não seleciona os elementos que estão nela.
// "Alterar" e "Comentar" abrem a caixa junto ao último elemento escolhido.
export function usePrototypeSelection(stage: Ref<HTMLElement | undefined>, zoom: ComputedRef<number>) {
  const elements = ref<HtmlElementSelection[]>([])
  const area = ref<PrototypeArea | null>(null)
  const canvasTarget = ref(false)
  const editBoxPos = ref<{ x: number; y: number } | null>(null)
  const editMode = ref<EditMode | null>(null)
  const menu = ref<{ x: number; y: number } | null>(null)

  const element = computed(() => elements.value.at(-1) ?? null)
  const frameId = computed(() => element.value?.frameId ?? area.value?.frames[0]?.frameId ?? null)
  const frameIds = computed(() => new Set(elements.value.map((item) => item.frameId)))
  const layerId = computed(() => {
    if (canvasTarget.value) return CANVAS_LAYER
    const last = element.value
    if (!last) return area.value ? t('prototype.areaLabel') : null
    return elements.value.length > 1 ? t('prototype.selectedCount', { count: elements.value.length }) : last.selector || last.tag
  })

  // Um comentário fica preso a um elemento: na área, ao primeiro que está nela ou ao bloco em volta.
  const commentAnchors = computed(() => {
    if (elements.value.length > 0) return elements.value
    return (area.value?.frames ?? []).flatMap(({ covered, container }) => covered[0] ?? container ?? [])
  })

  function stagePoint(clientX: number, clientY: number): { x: number; y: number } | null {
    const rect = stage.value?.getBoundingClientRect()
    if (!rect) return null
    return {
      x: Math.max(STAGE_MIN_OFFSET, (clientX - rect.left) / zoom.value),
      y: Math.max(STAGE_MIN_OFFSET, (clientY - rect.top) / zoom.value),
    }
  }

  function addElement(selection: HtmlElementSelection, additive: boolean): void {
    const rest = additive ? elements.value.filter((item) => !sameElement(item, selection)) : []
    elements.value = [...rest, selection]
  }

  function selectElement({ selection, iframeRect, additive, menu: withMenu, keep }: FrameSelectEvent): void {
    canvasTarget.value = false
    if (!keep && !additive) area.value = null
    if (!keep) addElement(selection, additive)
    const scale = zoom.value
    const bottom = iframeRect.top + (selection.rect.top + selection.rect.height) * scale
    editBoxPos.value = stagePoint(iframeRect.left + selection.rect.left * scale, bottom + EDIT_BOX_GAP_PX * scale)
    editMode.value = null
    menu.value = withMenu ? { x: iframeRect.left + selection.pointer.x * scale, y: iframeRect.top + selection.pointer.y * scale } : null
  }

  function deselect(target: { frameId: string; path: string }): void {
    elements.value = elements.value.filter((item) => !sameElement(item, target))
  }

  function selectArea(next: PrototypeArea, release: { clientX: number; clientY: number }): void {
    canvasTarget.value = false
    area.value = next
    elements.value = []
    editBoxPos.value = { x: Math.max(STAGE_MIN_OFFSET, next.stage.x), y: next.stage.y + next.stage.height + EDIT_BOX_GAP_PX }
    editMode.value = null
    menu.value = { x: release.clientX, y: release.clientY }
  }

  function selectCanvas(event: MouseEvent): void {
    event.preventDefault()
    elements.value = []
    area.value = null
    canvasTarget.value = true
    editBoxPos.value = stagePoint(event.clientX, event.clientY)
    editMode.value = null
    menu.value = { x: event.clientX, y: event.clientY }
  }

  function clear(): void {
    elements.value = []
    area.value = null
    canvasTarget.value = false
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
  }

  return {
    elements,
    area,
    element,
    frameId,
    frameIds,
    commentAnchors,
    layerId,
    editBoxPos,
    editMode,
    menu,
    selectElement,
    deselect,
    selectArea,
    selectCanvas,
    clear,
    startEdit,
    closeMenu,
  }
}
