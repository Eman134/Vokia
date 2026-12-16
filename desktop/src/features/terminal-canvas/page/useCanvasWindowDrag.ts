import { onUnmounted, ref, type Ref } from 'vue'
import { DEFAULT_TASK_H, DEFAULT_TASK_W, findNonCollidingPosition, MIN_TERM_H, MIN_TERM_W, type CanvasPoint, type CanvasRect } from '../canvasLayout'
import { useTerminalCanvas } from '../useTerminalCanvas'
import { clearBrowserSelection } from './useCanvasPan'

const DRAG_THRESHOLD_PX = 3
const INTERACTIVE_SELECTOR = 'button, a, input, textarea, select'

type DragKind = 'task' | 'terminal' | 'resize'

interface DragHandlers {
  onMove: (offset: CanvasPoint) => void
  onEnd: (moved: boolean) => void
}

interface DragContext {
  scale: Ref<number>
  occupiedRectsExcept: (exclude: { taskId?: string; terminalKey?: string }) => CanvasRect[]
}

const startsOnControl = (event: PointerEvent) => Boolean((event.target as HTMLElement | null)?.closest(INTERACTIVE_SELECTOR))

// Arrasto de cartões e terminais em coordenadas do canvas; ao soltar, o item desliza até um lugar livre.
export function useCanvasWindowDrag({ scale, occupiedRectsExcept }: DragContext) {
  const canvas = useTerminalCanvas()
  const activeDrag = ref<DragKind | null>(null)
  let cancelActiveDrag: (() => void) | null = null

  function begin(kind: DragKind, event: PointerEvent, handlers: DragHandlers): void {
    if (event.button !== 0) return
    event.preventDefault()
    clearBrowserSelection()
    cancelActiveDrag?.()
    const origin = { x: event.clientX, y: event.clientY }
    let moved = false
    activeDrag.value = kind

    const cleanup = (): void => {
      window.removeEventListener('pointermove', handleMove)
      window.removeEventListener('pointerup', handleUp)
      window.removeEventListener('pointercancel', handleUp)
      window.removeEventListener('blur', handleUp)
      if (cancelActiveDrag === cleanup) cancelActiveDrag = null
      activeDrag.value = null
    }
    const handleMove = (move: PointerEvent): void => {
      if (!moved && Math.hypot(move.clientX - origin.x, move.clientY - origin.y) < DRAG_THRESHOLD_PX) return
      moved = true
      handlers.onMove({ x: (move.clientX - origin.x) / scale.value, y: (move.clientY - origin.y) / scale.value })
    }
    const handleUp = (): void => {
      cleanup()
      handlers.onEnd(moved)
    }

    cancelActiveDrag = cleanup
    window.addEventListener('pointermove', handleMove)
    window.addEventListener('pointerup', handleUp)
    window.addEventListener('pointercancel', handleUp)
    window.addEventListener('blur', handleUp)
  }

  function startTaskDrag(taskId: string, start: CanvasPoint, event: PointerEvent): void {
    if (startsOnControl(event)) return
    let last = start
    begin('task', event, {
      onMove(offset) {
        last = { x: Math.round(start.x + offset.x), y: Math.round(start.y + offset.y) }
        canvas.setTaskPosition(taskId, last)
      },
      onEnd(moved) {
        if (moved) canvas.setTaskPosition(taskId, findNonCollidingPosition(last, { w: DEFAULT_TASK_W, h: DEFAULT_TASK_H }, occupiedRectsExcept({ taskId })))
      },
    })
  }

  function startTerminalDrag(key: string, start: CanvasRect, event: PointerEvent): void {
    if (startsOnControl(event)) return
    const customSize = canvas.terminalRects[key]?.customSize
    let last = { ...start, customSize }
    begin('terminal', event, {
      onMove(offset) {
        last = { ...start, customSize, x: Math.round(start.x + offset.x), y: Math.round(start.y + offset.y) }
        canvas.setTerminalRect(key, last)
      },
      onEnd(moved) {
        if (!moved) return
        const free = findNonCollidingPosition({ x: last.x, y: last.y }, { w: last.w, h: last.h }, occupiedRectsExcept({ terminalKey: key }))
        canvas.setTerminalRect(key, { ...last, x: free.x, y: free.y })
      },
    })
  }

  function startTerminalResize(key: string, start: CanvasRect, event: PointerEvent): void {
    begin('resize', event, {
      onMove(offset) {
        canvas.setTerminalRect(key, {
          ...start,
          customSize: true,
          w: Math.max(MIN_TERM_W, Math.round(start.w + offset.x)),
          h: Math.max(MIN_TERM_H, Math.round(start.h + offset.y)),
        })
      },
      onEnd() {},
    })
  }

  onUnmounted(() => cancelActiveDrag?.())

  return { activeDrag, startTaskDrag, startTerminalDrag, startTerminalResize }
}
