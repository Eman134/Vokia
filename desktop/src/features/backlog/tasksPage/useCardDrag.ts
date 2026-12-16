import { computed, onUnmounted, ref } from 'vue'
import type { BacklogColumn, BacklogItem } from '../backlogTypes'
import { useBacklog } from '../useBacklog'
import { canDropOnColumn, type DropTarget } from './boardDrop'

const DRAG_THRESHOLD_PX = 6
const INTERACTIVE_SELECTOR = 'button, input, select, textarea, a, [role="checkbox"]'
const DEFAULT_CARD_SIZE = { width: 260, height: 80, offsetX: 40, offsetY: 20 }

interface PendingDrag {
  item: BacklogItem
  startX: number
  startY: number
  rect: DOMRect
}

function containsPoint(rect: DOMRect, x: number, y: number): boolean {
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

// As colunas marcam `data-drop-column` e os cards `data-card-id`; o índice é a primeira vaga acima do meio de um card.
function hitTestDropTarget(x: number, y: number, draggingId: string | null): DropTarget | null {
  const column = [...document.querySelectorAll<HTMLElement>('[data-drop-column]')].find((el) =>
    containsPoint(el.getBoundingClientRect(), x, y),
  )
  const name = column?.dataset.dropColumn as BacklogColumn | undefined
  if (!column || !name) return null
  const cards = [...column.querySelectorAll<HTMLElement>('[data-card-id]')].filter((el) => el.dataset.cardId !== draggingId)
  const index = cards.findIndex((card) => {
    const rect = card.getBoundingClientRect()
    return y < rect.top + rect.height / 2
  })
  return { column: name, index: index === -1 ? cards.length : index }
}

function setBodyDragCursor(active: boolean): void {
  document.body.style.cursor = active ? 'grabbing' : ''
  document.body.style.userSelect = active ? 'none' : ''
}

// Arrastar com ponteiro (não HTML5 DnD) para ter o card flutuante e a vaga fantasma sob controle.
export function useCardDrag(onDrop: (item: BacklogItem, target: DropTarget) => void) {
  const backlog = useBacklog()
  const draggingId = ref<string | null>(null)
  const overColumn = ref<BacklogColumn | null>(null)
  const overIndex = ref<number | null>(null)
  const pointer = ref({ x: 0, y: 0 })
  const cardSize = ref({ ...DEFAULT_CARD_SIZE })
  let pending: PendingDrag | null = null
  let suppressNextClick = false

  const draggingItem = computed(() =>
    draggingId.value ? (backlog.items.find((item) => item.id === draggingId.value) ?? null) : null,
  )

  function listen(active: boolean): void {
    const method = (active ? window.addEventListener : window.removeEventListener).bind(window)
    method('pointermove', onPointerMove as EventListener)
    method('pointerup', onPointerUp)
    method('pointercancel', onPointerUp)
  }

  function cancel(): void {
    pending = null
    draggingId.value = null
    overColumn.value = null
    overIndex.value = null
    setBodyDragCursor(false)
    listen(false)
  }

  function start(event: PointerEvent, item: BacklogItem): void {
    if (event.button !== 0 || item.error) return
    if ((event.target as HTMLElement | null)?.closest(INTERACTIVE_SELECTOR)) return
    const card = event.currentTarget as HTMLElement | null
    if (!card) return
    pending = { item, startX: event.clientX, startY: event.clientY, rect: card.getBoundingClientRect() }
    listen(true)
  }

  function lift(event: PointerEvent, from: PendingDrag): void {
    draggingId.value = from.item.id
    cardSize.value = {
      width: from.rect.width,
      height: from.rect.height,
      offsetX: event.clientX - from.rect.left,
      offsetY: event.clientY - from.rect.top,
    }
    suppressNextClick = true
    setBodyDragCursor(true)
  }

  function onPointerMove(event: PointerEvent): void {
    if (pending && draggingId.value === null) {
      if (Math.hypot(event.clientX - pending.startX, event.clientY - pending.startY) < DRAG_THRESHOLD_PX) return
      lift(event, pending)
    }
    if (draggingId.value === null) return
    pointer.value = { x: event.clientX, y: event.clientY }
    const hit = hitTestDropTarget(event.clientX, event.clientY, draggingId.value)
    overColumn.value = hit?.column ?? null
    overIndex.value = hit?.index ?? null
  }

  function onPointerUp(): void {
    const item = draggingItem.value
    const column = overColumn.value
    const index = overIndex.value
    cancel()
    // O click que segue o pointerup de um arrasto não pode abrir o card.
    if (suppressNextClick) requestAnimationFrame(() => (suppressNextClick = false))
    if (item && column) onDrop(item, { column, index })
  }

  function columnAccepts(column: BacklogColumn): boolean {
    return draggingItem.value !== null && canDropOnColumn(draggingItem.value, column).allowed
  }

  function isHovering(column: BacklogColumn): boolean {
    return overColumn.value === column
  }

  function showsGhostAt(column: BacklogColumn, slot: number): boolean {
    return overColumn.value === column && overIndex.value === slot && columnAccepts(column)
  }

  // Na coluna sob o ponteiro o card arrastado sai da lista para a vaga fantasma ocupar o lugar.
  function cardsFor(column: BacklogColumn, cards: BacklogItem[]): BacklogItem[] {
    if (overColumn.value !== column || draggingId.value === null) return cards
    return cards.filter((card) => card.id !== draggingId.value)
  }

  onUnmounted(cancel)

  return {
    draggingId,
    draggingItem,
    pointer,
    cardSize,
    start,
    cancel,
    isActive: () => draggingId.value !== null,
    consumesClick: () => suppressNextClick,
    columnAccepts,
    isHovering,
    showsGhostAt,
    cardsFor,
  }
}

export type CardDrag = ReturnType<typeof useCardDrag>
