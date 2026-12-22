import { computed, onBeforeUnmount, ref } from 'vue'
import { useRoster } from '../../team/useRoster'
import { isPinnedAgent } from '../agentSections'
import { useAgentSections } from '../useAgentSections'

export const UNCATEGORIZED_DROP_KEY = '__uncategorized__'
const SECTION_DROP_SELECTOR = '[data-section-key]'
const DRAG_START_DISTANCE_PX = 6

interface PendingDrag {
  agentId: string
  x: number
  y: number
  offsetX: number
  offsetY: number
  width: number
  height: number
}

export function sectionDropKey(id: string | null): string {
  return id ?? UNCATEGORIZED_DROP_KEY
}

// Não usa DnD HTML5: com dragDropEnabled ativo no Tauri/Windows o webview o intercepta (necessário para soltar arquivos no composer).
function sectionKeyAt(x: number, y: number): string | null {
  return document.elementFromPoint(x, y)?.closest<HTMLElement>(SECTION_DROP_SELECTOR)?.dataset.sectionKey ?? null
}

export function useAgentSectionDrag() {
  const roster = useRoster()
  const sections = useAgentSections()
  const draggingId = ref<string | null>(null)
  const overKey = ref<string | null>(null)
  const ghost = ref({ x: 0, y: 0, width: 0, height: 0 })
  let pending: PendingDrag | null = null
  let suppressNextClick = false

  const draggingAgent = computed(() => roster.agents.find((agent) => agent.id === draggingId.value) ?? null)

  function listen(active: boolean): void {
    const method = (active ? window.addEventListener : window.removeEventListener).bind(window)
    method('pointermove', onMove as EventListener)
    method('pointerup', onUp as EventListener)
    method('pointercancel', stop)
  }

  function stop(): void {
    listen(false)
    pending = null
    draggingId.value = null
    overKey.value = null
  }

  function start(agentId: string, event: PointerEvent): void {
    if (event.button !== 0 || isPinnedAgent(agentId)) return
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
    pending = {
      agentId,
      x: event.clientX,
      y: event.clientY,
      offsetX: event.clientX - rect.left,
      offsetY: event.clientY - rect.top,
      width: rect.width,
      height: rect.height,
    }
    listen(true)
  }

  function onMove(event: PointerEvent): void {
    if (!pending) return
    if (draggingId.value === null) {
      if (Math.hypot(event.clientX - pending.x, event.clientY - pending.y) < DRAG_START_DISTANCE_PX) return
      draggingId.value = pending.agentId
    }
    ghost.value = { x: event.clientX - pending.offsetX, y: event.clientY - pending.offsetY, width: pending.width, height: pending.height }
    overKey.value = sectionKeyAt(event.clientX, event.clientY)
  }

  function onUp(event: PointerEvent): void {
    const agentId = draggingId.value
    if (agentId !== null) {
      // O click que segue o pointerup de um arrasto não pode selecionar o agente.
      suppressNextClick = true
      setTimeout(() => (suppressNextClick = false), 0)
      const key = sectionKeyAt(event.clientX, event.clientY)
      if (key !== null) sections.assignAgent(agentId, key === UNCATEGORIZED_DROP_KEY ? null : key)
    }
    stop()
  }

  // A prévia aparece na seção sob o ponteiro, a não ser que o agente já esteja nela.
  function previewsIn(group: { id: string | null; agents: readonly { id: string }[] }): boolean {
    const dragged = draggingAgent.value
    if (!dragged || overKey.value !== sectionDropKey(group.id)) return false
    return !group.agents.some((agent) => agent.id === dragged.id)
  }

  onBeforeUnmount(stop)

  return { draggingId, draggingAgent, overKey, ghost, start, previewsIn, consumesClick: () => suppressNextClick }
}

export type AgentSectionDrag = ReturnType<typeof useAgentSectionDrag>
