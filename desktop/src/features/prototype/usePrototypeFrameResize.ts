import { computed, nextTick, onBeforeUnmount, ref, type ComputedRef } from 'vue'
import type { PrototypeDocument } from './prototypeTypes'

export type ResizeEdge = 'right' | 'bottom' | 'corner'

export interface FrameSize {
  width: number
  height: number
}

const MIN_WIDTH_PX = 240
const MIN_HEIGHT_PX = 160
const MAX_SIDE_PX = 8000

const clampSide = (value: number, min: number): number => Math.min(MAX_SIDE_PX, Math.max(min, Math.round(value)))

// Redimensiona pela borda: a tela mostra o tamanho novo (e afasta os vizinhos) durante o arrasto e só grava ao soltar.
export function usePrototypeFrameResize(
  proto: ComputedRef<PrototypeDocument>,
  zoom: ComputedRef<number>,
  onResize: (frameId: string, size: FrameSize) => Promise<void>,
) {
  const preview = ref<({ frameId: string } & FrameSize) | null>(null)
  const resizing = ref<string | null>(null)
  let stop: (() => void) | null = null

  const resized = computed<PrototypeDocument>(() => {
    const current = preview.value
    if (!current) return proto.value
    const { frameId, width, height } = current
    return { ...proto.value, frames: proto.value.frames.map((frame) => (frame.id === frameId ? { ...frame, width, height } : frame)) }
  })

  // O tamanho solto continua na tela até o documento gravado chegar; se a gravação falhar, volta ao anterior.
  async function save(frameId: string, size: FrameSize): Promise<void> {
    const saved = preview.value
    await onResize(frameId, size)
    await nextTick()
    if (preview.value === saved) preview.value = null
  }

  function start(frameId: string, edge: ResizeEdge, event: PointerEvent): void {
    const frame = resized.value.frames.find((item) => item.id === frameId)
    if (!frame || event.button !== 0) return
    event.preventDefault()
    event.stopPropagation()
    const { clientX, clientY } = event
    const { width, height } = frame
    resizing.value = frameId
    const onMove = (e: PointerEvent) => {
      preview.value = {
        frameId,
        width: edge === 'bottom' ? width : clampSide(width + (e.clientX - clientX) / zoom.value, MIN_WIDTH_PX),
        height: edge === 'right' ? height : clampSide(height + (e.clientY - clientY) / zoom.value, MIN_HEIGHT_PX),
      }
    }
    const cleanup = () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', onCancel)
      resizing.value = null
      stop = null
    }
    const onUp = () => {
      cleanup()
      const size = preview.value
      if (size && (size.width !== width || size.height !== height)) void save(frameId, { width: size.width, height: size.height })
      else preview.value = null
    }
    const onCancel = () => {
      cleanup()
      preview.value = null
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
    window.addEventListener('pointercancel', onCancel)
    stop = cleanup
  }

  onBeforeUnmount(() => stop?.())

  return { resized, resizing, start }
}
