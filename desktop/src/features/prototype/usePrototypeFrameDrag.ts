import { computed, onBeforeUnmount, ref, watch, type ComputedRef } from 'vue'
import { framePositions, type FramePosition } from './prototypeLayout'
import type { PrototypeDocument } from './prototypeTypes'

interface DragState {
  frameId: string
  origin: FramePosition
  dx: number
  dy: number
}

// Arrasto de um frame pela linha de título: move só na tela enquanto arrasta e grava a posição ao soltar.
export function usePrototypeFrameDrag(
  proto: ComputedRef<PrototypeDocument>,
  zoom: ComputedRef<number>,
  onDrop: (frameId: string, position: FramePosition) => void,
) {
  const drag = ref<DragState | null>(null)
  // Posição solta que o backend ainda não devolveu: sem ela o frame voltaria ao lugar antigo por um instante.
  const settling = ref<{ frameId: string; position: FramePosition } | null>(null)
  let stop: (() => void) | null = null

  const saved = computed(() => framePositions(proto.value.frames))
  const positions = computed(() => {
    const current = drag.value
    const pending = settling.value
    if (!current && !pending) return saved.value
    const next = new Map(saved.value)
    if (pending) next.set(pending.frameId, pending.position)
    if (current) next.set(current.frameId, { x: current.origin.x + current.dx, y: current.origin.y + current.dy })
    return next
  })
  watch(proto, () => (settling.value = null))

  function start(frameId: string, event: PointerEvent): void {
    stop?.()
    const origin = saved.value.get(frameId)
    if (!origin || event.button !== 0) return
    event.preventDefault()
    event.stopPropagation()
    const startX = event.clientX
    const startY = event.clientY
    drag.value = { frameId, origin, dx: 0, dy: 0 }
    const onMove = (e: PointerEvent) => {
      if (drag.value) drag.value = { ...drag.value, dx: (e.clientX - startX) / zoom.value, dy: (e.clientY - startY) / zoom.value }
    }
    const onUp = () => {
      const done = drag.value
      cleanup()
      if (done && (done.dx !== 0 || done.dy !== 0)) {
        const position = { x: Math.round(done.origin.x + done.dx), y: Math.round(done.origin.y + done.dy) }
        settling.value = { frameId: done.frameId, position }
        onDrop(done.frameId, position)
      }
    }
    const cleanup = () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', cleanup)
      drag.value = null
      stop = null
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
    window.addEventListener('pointercancel', cleanup)
    stop = cleanup
  }

  onBeforeUnmount(() => stop?.())

  return { positions, dragging: computed(() => drag.value?.frameId ?? null), start }
}
