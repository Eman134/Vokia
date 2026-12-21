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
}

export interface PlacedAssembly {
  author: string | null
  rect: StageRect
}

export interface PlacedPin {
  comment: PrototypeComment
  rect: StageRect
}

export interface FlowLink {
  key: string
  from: StageRect
  to: StageRect
}

const REFRESH_DEBOUNCE_MS = 250
const GO_TO_RE = /data-go-to\s*=\s*["']([^"']+)["']/g
const FRAME_BOX_SELECTOR = '[data-proto-frame]'

interface OverlaySources {
  stage: Ref<HTMLElement | undefined>
  zoom: ComputedRef<number>
  proto: ComputedRef<PrototypeDocument>
  documentId: ComputedRef<string>
}

function linksOf(proto: PrototypeDocument): { from: string; to: string }[] {
  const ids = new Set(proto.frames.map((frame) => frame.id))
  return proto.frames.flatMap((frame) => {
    const targets = new Set(Array.from((frame.html ?? '').matchAll(GO_TO_RE), (match) => match[1]!))
    return [...targets].filter((target) => target !== frame.id && target !== 'frame-design' && ids.has(target)).map((to) => ({ from: frame.id, to }))
  })
}

// Mede frames e elementos dentro dos iframes em coordenadas do palco (sem zoom), para desenhar por cima deles.
export function usePrototypeOverlays({ stage, zoom, proto, documentId }: OverlaySources) {
  const live = usePrototypeLive()
  const cursors = ref<PlacedCursor[]>([])
  const pins = ref<PlacedPin[]>([])
  const links = ref<FlowLink[]>([])
  const assembly = ref<PlacedAssembly | null>(null)
  let timer: ReturnType<typeof setTimeout> | null = null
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

  async function elementRect(frameId: string, selector: string | null): Promise<StageRect | null> {
    const box = boxOf(frameId)
    const frame = frameRect(frameId)
    if (!box || !frame || !selector) return frame
    const found = await requestFrame<{ rect: StageRect & { left: number; top: number } }>(box.querySelector('iframe'), 'locate', { selector })
    if (!found) return frame
    return { x: frame.x + found.rect.left, y: frame.y + found.rect.top, width: found.rect.width, height: found.rect.height }
  }

  // Posição do cursor durante a montagem animada: a peça medida no iframe, em coordenadas do palco.
  function moveAssemblyCursor(frameId: string, author: string | null, rect: { left: number; top: number; width: number; height: number } | null): void {
    const frame = frameRect(frameId)
    assembly.value = rect && frame ? { author, rect: { x: frame.x + rect.left, y: frame.y + rect.top, width: rect.width, height: rect.height } } : null
  }

  async function placeCursors(): Promise<void> {
    const placed = await Promise.all(
      live.cursorsOf(documentId.value).map(async (cursor) => {
        const frameId = cursor.frameId ?? proto.value.frames[0]?.id
        const rect = frameId ? await elementRect(frameId, cursor.focus) : null
        return rect ? { cursor, rect } : null
      }),
    )
    cursors.value = placed.filter((entry): entry is PlacedCursor => entry !== null)
  }

  async function placePins(): Promise<void> {
    const open = proto.value.comments.filter((comment) => !comment.resolved)
    const placed = await Promise.all(open.map(async (comment) => {
      const rect = await elementRect(comment.frameId, comment.selector || null)
      return rect ? { comment, rect } : null
    }))
    pins.value = placed.filter((entry): entry is PlacedPin => entry !== null)
  }

  function placeLinks(): void {
    links.value = linksOf(proto.value).flatMap(({ from, to }) => {
      const a = frameRect(from)
      const b = frameRect(to)
      return a && b ? [{ key: `${from}->${to}`, from: a, to: b }] : []
    })
  }

  function refresh(): void {
    if (timer !== null) clearTimeout(timer)
    timer = setTimeout(() => {
      timer = null
      placeLinks()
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
    resizeObserver.disconnect()
    if (timer !== null) clearTimeout(timer)
  })

  return { cursors, pins, links, assembly, moveAssemblyCursor, frameRect, refresh }
}
