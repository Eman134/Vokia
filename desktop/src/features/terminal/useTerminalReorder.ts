import { computed, onUnmounted, ref } from 'vue'
import type { PtySessionInfo } from './ptyApi'

export const PANE_ID_ATTR = 'data-pty-pane-id'
const DRAG_THRESHOLD_PX = 6
const PREVIEW_MAX_WIDTH = 340
const PREVIEW_OFFSET_X = 20
const PREVIEW_OFFSET_Y = 15

interface PendingDrag {
  session: PtySessionInfo
  startX: number
  startY: number
  rect: DOMRect
}

interface SlotSnapshot {
  id: string
  rect: DOMRect
}

function containsPoint(rect: DOMRect, x: number, y: number): boolean {
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

function slotIndexAt(
  gridRect: DOMRect | null,
  slots: readonly SlotSnapshot[],
  x: number,
  y: number,
): number | null {
  if (!gridRect || slots.length === 0 || !containsPoint(gridRect, x, y)) return null
  const direct = slots.findIndex((slot) => containsPoint(slot.rect, x, y))
  if (direct >= 0) return direct
  let best = 0
  let bestDist = Infinity
  for (let i = 0; i < slots.length; i++) {
    const { left, top, width, height } = slots[i].rect
    const dist = Math.hypot(x - (left + width / 2), y - (top + height / 2))
    if (dist < bestDist) {
      bestDist = dist
      best = i
    }
  }
  return best
}

function setBodyDragCursor(active: boolean): void {
  document.body.style.cursor = active ? 'grabbing' : ''
  document.body.style.userSelect = active ? 'none' : ''
}

// Arrastar com ponteiro (não HTML5 DnD) para ter preview flutuante e vaga fantasma no WebView2.
export function useTerminalReorder(
  getAttachedSessions: () => readonly PtySessionInfo[],
  onReorder: (fromId: string, toId: string) => void,
) {
  const draggingId = ref<string | null>(null)
  const overIndex = ref<number | null>(null)
  const pointer = ref({ x: 0, y: 0 })
  const previewSize = ref({ width: PREVIEW_MAX_WIDTH, offsetX: PREVIEW_OFFSET_X, offsetY: PREVIEW_OFFSET_Y })

  let pending: PendingDrag | null = null
  let gridRect: DOMRect | null = null
  let slots: SlotSnapshot[] = []

  const draggingSession = computed(() =>
    draggingId.value ? (getAttachedSessions().find((s) => s.id === draggingId.value) ?? null) : null,
  )

  const showGhost = computed(() => draggingSession.value !== null && overIndex.value !== null)

  function listen(active: boolean): void {
    const method = (active ? window.addEventListener : window.removeEventListener).bind(window)
    method('pointermove', onPointerMove as EventListener)
    method('pointerup', onPointerUp)
    method('pointercancel', cancel)
    method('keydown', onKeyDown as EventListener)
  }

  function cancel(): void {
    pending = null
    gridRect = null
    slots = []
    draggingId.value = null
    overIndex.value = null
    setBodyDragCursor(false)
    listen(false)
  }

  function snapshotGrid(paneEl: HTMLElement): void {
    const grid = paneEl.parentElement
    gridRect = grid?.getBoundingClientRect() ?? null
    const attached = getAttachedSessions()
    const elements = new Map<string, HTMLElement>()
    if (grid) {
      for (const el of grid.querySelectorAll<HTMLElement>(`[${PANE_ID_ATTR}]`)) {
        const id = el.getAttribute(PANE_ID_ATTR)
        if (id) elements.set(id, el)
      }
    }
    slots = attached.flatMap((session) => {
      const el = elements.get(session.id)
      return el ? [{ id: session.id, rect: el.getBoundingClientRect() }] : []
    })
  }

  function lift(event: PointerEvent, from: PendingDrag): void {
    const width = Math.min(from.rect.width, PREVIEW_MAX_WIDTH)
    previewSize.value = {
      width,
      offsetX: Math.min(Math.max(event.clientX - from.rect.left, 12), width - 12),
      offsetY: Math.min(Math.max(event.clientY - from.rect.top, 8), 28),
    }
    draggingId.value = from.session.id
    pointer.value = { x: event.clientX, y: event.clientY }
    overIndex.value = slotIndexAt(gridRect, slots, event.clientX, event.clientY)
    setBodyDragCursor(true)
  }

  function onPointerMove(event: PointerEvent): void {
    if (pending && draggingId.value === null) {
      if (Math.hypot(event.clientX - pending.startX, event.clientY - pending.startY) < DRAG_THRESHOLD_PX) return
      lift(event, pending)
      return
    }
    if (draggingId.value === null) return
    pointer.value = { x: event.clientX, y: event.clientY }
    overIndex.value = slotIndexAt(gridRect, slots, event.clientX, event.clientY)
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault()
      cancel()
    }
  }

  function onPointerUp(): void {
    const fromId = draggingId.value
    const targetId = overIndex.value !== null ? (slots[overIndex.value]?.id ?? null) : null
    cancel()
    if (fromId && targetId && fromId !== targetId) {
      onReorder(fromId, targetId)
    }
  }

  function startDrag(event: PointerEvent, session: PtySessionInfo): void {
    if (event.button !== 0) return
    const paneEl = (event.currentTarget as HTMLElement | null)?.closest<HTMLElement>(`[${PANE_ID_ATTR}]`)
    if (!paneEl) return
    event.preventDefault()
    snapshotGrid(paneEl)
    pending = {
      session,
      startX: event.clientX,
      startY: event.clientY,
      rect: paneEl.getBoundingClientRect(),
    }
    listen(true)
  }

  function isHiddenByGhost(sessionId: string): boolean {
    return showGhost.value && draggingId.value === sessionId
  }

  function previewSlotFor(sessionId: string): number {
    const attached = getAttachedSessions()
    if (!showGhost.value || draggingId.value === null || overIndex.value === null) {
      return attached.findIndex((s) => s.id === sessionId)
    }
    if (sessionId === draggingId.value) return overIndex.value
    const others = attached.filter((s) => s.id !== draggingId.value)
    const idx = others.findIndex((s) => s.id === sessionId)
    if (idx < 0) return -1
    return idx < overIndex.value ? idx : idx + 1
  }

  onUnmounted(cancel)

  return {
    draggingId,
    draggingSession,
    overIndex,
    showGhost,
    pointer,
    previewSize,
    startDrag,
    cancel,
    isHiddenByGhost,
    previewSlotFor,
  }
}

export type TerminalReorder = ReturnType<typeof useTerminalReorder>
