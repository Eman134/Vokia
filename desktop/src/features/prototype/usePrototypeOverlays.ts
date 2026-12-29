import { onBeforeUnmount, onMounted, ref, watch, type ComputedRef, type Ref } from 'vue'
import { requestFrame } from './frameChannel'
import type { PrototypeComment, PrototypeDocument } from './prototypeTypes'
import { usePrototypeLive, type AgentCursor } from './usePrototypeLive'

export interface StageRect {
  x: number
  y: number
  width: number
  height: number
}

export interface PlacedCursor {
  cursor: AgentCursor
  rect: StageRect
  frameRect: StageRect
}

export interface PlacedAssembly {
  frameId: string
  author: string | null
  rect: StageRect
  frameRect: StageRect
}

export interface PlacedPin {
  comment: PrototypeComment
  rect: StageRect
}

const REFRESH_DEBOUNCE_MS = 250
const FRAME_BOX_SELECTOR = '[data-proto-frame]'

// Retorna apenas a interseção visível dentro do frame; null quando totalmente fora da viewport.
export function clipRectToFrame(rect: StageRect, frame: StageRect): StageRect | null {
  const left = Math.max(rect.x, frame.x)
  const top = Math.max(rect.y, frame.y)
  const right = Math.min(rect.x + rect.width, frame.x + frame.width)
  const bottom = Math.min(rect.y + rect.height, frame.y + frame.height)
  const width = right - left
  const height = bottom - top
  if (width <= 0 || height <= 0) return null
  return { x: left, y: top, width, height }
}

interface OverlaySources {
  stage: Ref<HTMLElement | undefined>
  zoom: ComputedRef<number>
  proto: ComputedRef<PrototypeDocument>
  documentId: ComputedRef<string>
}

// Mede frames e elementos dentro dos iframes em coordenadas do palco (sem zoom), para desenhar por cima deles.
export function usePrototypeOverlays({ stage, zoom, proto, documentId }: OverlaySources) {
  const live = usePrototypeLive()
  const cursors = ref<PlacedCursor[]>([])
  const pins = ref<PlacedPin[]>([])
  const assemblies = ref<PlacedAssembly[]>([])
  let timer: ReturnType<typeof setTimeout> | null = null
  let cursorSeq = 0
  let pinSeq = 0
  // Painel de comparação, frames novos e redimensionamentos mudam onde cada frame está dentro do palco.
  const resizeObserver = new ResizeObserver(() => refresh())

  function boxOf(frameId: string): HTMLElement | null {
    return stage.value?.querySelector<HTMLElement>(`[data-frame-id="${CSS.escape(frameId)}"] ${FRAME_BOX_SELECTOR}`) ?? null
  }

  function toStage(rect: DOMRect | { left: number; top: number; width: number; height: number }): StageRect | null {
    const origin = stage.value?.getBoundingClientRect()
    if (!origin) return null
    const scale = zoom.value
    return { x: (rect.left - origin.left) / scale, y: (rect.top - origin.top) / scale, width: rect.width / scale, height: rect.height / scale }
  }

  function frameRect(frameId: string): StageRect | null {
    const box = boxOf(frameId)
    return box ? toStage(box.getBoundingClientRect()) : null
  }

  async function elementRect(frameId: string, selector: string | null): Promise<{ rect: StageRect; frameRect: StageRect } | null> {
    const box = boxOf(frameId)
    const frame = frameRect(frameId)
    if (!box || !frame) return null
    if (!selector) return { rect: frame, frameRect: frame }
    const found = await requestFrame<{ rect: StageRect & { left: number; top: number } }>(box.querySelector('iframe'), 'locate', { selector })
    if (!found) return null
    const raw: StageRect = {
      x: frame.x + found.rect.left,
      y: frame.y + found.rect.top,
      width: found.rect.width,
      height: found.rect.height,
    }
    const clipped = clipRectToFrame(raw, frame)
    return clipped ? { rect: clipped, frameRect: frame } : null
  }

  // Posição do cursor durante a montagem animada: cada frame mantém seu próprio pointer em paralelo.
  function moveAssemblyCursor(frameId: string, author: string | null, rect: { left: number; top: number; width: number; height: number } | null): void {
    const frame = frameRect(frameId)
    const rest = assemblies.value.filter((entry) => entry.frameId !== frameId)
    if (rect && frame) {
      const clipped = clipRectToFrame(
        { x: frame.x + rect.left, y: frame.y + rect.top, width: rect.width, height: rect.height },
        frame,
      )
      assemblies.value = clipped ? [...rest, { frameId, author, rect: clipped, frameRect: frame }] : rest
    } else {
      assemblies.value = rest
    }
  }

  async function placeCursors(): Promise<void> {
    const seq = ++cursorSeq
    const placed = await Promise.all(
      live.cursorsOf(documentId.value).map(async (cursor) => {
        const frameId = cursor.frameId ?? proto.value.frames[0]?.id
        const result = frameId ? await elementRect(frameId, cursor.focus) : null
        return result ? { cursor, rect: result.rect, frameRect: result.frameRect } : null
      }),
    )
    if (seq !== cursorSeq) return
    cursors.value = placed.filter((entry): entry is PlacedCursor => entry !== null)
  }

  async function placePins(): Promise<void> {
    const seq = ++pinSeq
    const open = proto.value.comments.filter((comment) => !comment.resolved)
    const placed = await Promise.all(open.map(async (comment) => {
      const result = await elementRect(comment.frameId, comment.selector || null)
      return result ? { comment, rect: result.rect } : null
    }))
    if (seq !== pinSeq) return
    pins.value = placed.filter((entry): entry is PlacedPin => entry !== null)
  }

  function refresh(): void {
    if (timer !== null) clearTimeout(timer)
    timer = setTimeout(() => {
      timer = null
      void placeCursors()
      void placePins()
    }, REFRESH_DEBOUNCE_MS)
  }

  watch(() => live.cursorsOf(documentId.value), refresh, { deep: true })
  watch(proto, refresh)
  watch(stage, (next, previous) => {
    if (previous) resizeObserver.unobserve(previous)
    if (next) resizeObserver.observe(next)
  })
  onMounted(refresh)
  onBeforeUnmount(() => {
    cursorSeq += 1
    pinSeq += 1
    resizeObserver.disconnect()
    if (timer !== null) clearTimeout(timer)
  })

  return { cursors, pins, assemblies, moveAssemblyCursor, frameRect, refresh }
}
