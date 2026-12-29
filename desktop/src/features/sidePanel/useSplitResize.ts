import { ref, type Ref } from 'vue'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'

const AUTO_FULL_LEFT_MIN_PX = 240
const AUTO_FULL_EDITOR_PCT = 78
const UNEXPAND_DRAG_MIN_PX = 80
const PREVIEW_MIN_RIGHT_PX = 120

export type ResizePreview = { mode: 'expand' } | { mode: 'collapse'; rightPx: number } | null

// Arrastar a borda do panel muda a largura; levar até o fim expande, e trazer de volta divide de novo.
export function useSplitResize(container: Ref<HTMLElement | null>) {
  const tree = useWorkspaceTree()
  const resizing = ref(false)
  const preview = ref<ResizePreview>(null)

  function start(event: PointerEvent): void {
    const handle = event.currentTarget as HTMLElement | null
    const layout = tree.editorLayout
    const rect = container.value?.getBoundingClientRect()
    if (event.button !== 0 || !handle || !rect || rect.width <= 0) return
    event.preventDefault()
    handle.setPointerCapture(event.pointerId)
    resizing.value = true
    preview.value = null

    const isFull = layout === 'full'
    const canExpand = !isFull && tree.openFiles.length > 0
    const startX = event.clientX
    const initialPct = tree.editorWidthPct
    let lastX = startX
    let finished = false
    const remaining = () => Math.max(0, lastX - rect.left)
    const panelPct = () => ((rect.right - lastX) / rect.width) * 100
    const reachesFull = () => remaining() < AUTO_FULL_LEFT_MIN_PX || panelPct() >= AUTO_FULL_EDITOR_PCT
    const leavesFull = () => lastX - startX >= UNEXPAND_DRAG_MIN_PX && remaining() >= UNEXPAND_DRAG_MIN_PX

    function finish(apply: boolean): void {
      if (finished) return
      finished = true
      handle!.removeEventListener('pointermove', onMove)
      handle!.removeEventListener('pointerup', onUp)
      handle!.removeEventListener('pointercancel', onCancel)
      window.removeEventListener('blur', onCancel)
      if (handle!.hasPointerCapture(event.pointerId)) handle!.releasePointerCapture(event.pointerId)
      resizing.value = false
      preview.value = null
      if (!apply) return
      if (canExpand && reachesFull()) {
        tree.setEditorWidthPct(initialPct)
        tree.setEditorLayout('full')
      } else if (isFull && leavesFull()) {
        tree.setEditorLayout('split')
        tree.setEditorWidthPct(panelPct())
      }
    }

    function onMove(move: PointerEvent): void {
      if ((move.buttons & 1) === 0) return finish(true)
      lastX = move.clientX
      if (!isFull) {
        tree.setEditorWidthPct(panelPct())
        preview.value = canExpand && reachesFull() ? { mode: 'expand' } : null
      } else {
        preview.value = leavesFull() ? { mode: 'collapse', rightPx: Math.max(PREVIEW_MIN_RIGHT_PX, rect!.right - lastX) } : null
      }
    }

    const onUp = () => finish(true)
    const onCancel = () => finish(false)
    handle.addEventListener('pointermove', onMove)
    handle.addEventListener('pointerup', onUp)
    handle.addEventListener('pointercancel', onCancel)
    window.addEventListener('blur', onCancel)
  }

  return { resizing, preview, start }
}
