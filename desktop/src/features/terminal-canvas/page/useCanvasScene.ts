import { computed, type Ref } from 'vue'
import type { BacklogItem } from '../../backlog/backlogTypes'
import { useBacklog } from '../../backlog/useBacklog'
import type { CanvasTaskAgent } from '../CanvasTaskCard.vue'
import {
  DEFAULT_TASK_H,
  DEFAULT_TASK_W,
  isCanvasVisibleTask,
  matchesCanvasSearch,
  resolveTaskPositions,
  resolveTerminalRects,
  type CanvasPoint,
  type CanvasRect,
} from '../canvasLayout'
import { useTerminalCanvas } from '../useTerminalCanvas'

const MIN_CANVAS_W = 3600
const MIN_CANVAS_H = 2600
// Folga além do último cartão para ainda haver onde arrastar.
const CANVAS_MARGIN_PX = 700

export interface CanvasTaskEntry {
  item: BacklogItem
  agents: CanvasTaskAgent[]
  hasPermission: boolean
  expanded: boolean
  position: CanvasPoint
}

export interface CanvasTerminal {
  key: string
  taskId: string
  taskDisplayId: string
  taskPos: CanvasPoint
  agent: CanvasTaskAgent
  rect: CanvasRect
}

export function taskRect(position: CanvasPoint): CanvasRect {
  return { x: position.x, y: position.y, w: DEFAULT_TASK_W, h: DEFAULT_TASK_H }
}

// O que está no canvas: tarefas visíveis que casam com a busca e os terminais das tarefas expandidas.
export function useCanvasScene(searchQuery: Ref<string>, agentsForTask: (item: BacklogItem) => CanvasTaskAgent[]) {
  const backlog = useBacklog()
  const canvas = useTerminalCanvas()

  const taskEntries = computed<CanvasTaskEntry[]>(() => {
    const candidates = backlog.items
      .filter(isCanvasVisibleTask)
      .map((item) => {
        const agents = agentsForTask(item)
        return { item, agents, hasPermission: agents.some((agent) => agent.status === 'waiting'), expanded: canvas.isExpanded(item.id) }
      })
      .filter((entry) => matchesCanvasSearch(entry.item, entry.agents.map((agent) => agent.name), searchQuery.value))
    const positions = resolveTaskPositions(candidates.map((entry) => entry.item.id), canvas.taskPositions)
    return candidates.map((entry) => ({ ...entry, position: positions[entry.item.id]! }))
  })

  const terminals = computed<CanvasTerminal[]>(() => {
    const taskPositions = Object.fromEntries(taskEntries.value.map((entry) => [entry.item.id, entry.position]))
    const placements = taskEntries.value
      .filter((entry) => entry.expanded)
      .flatMap((entry) =>
        entry.agents.map((agent, agentIndex) => ({
          key: `${entry.item.id}:${agent.id}`,
          taskId: entry.item.id,
          taskDisplayId: entry.item.publicId ?? entry.item.id,
          taskPos: entry.position,
          agent,
          agentIndex,
          agentCount: entry.agents.length,
        })),
      )
    const rects = resolveTerminalRects(taskPositions, placements, canvas.terminalRects)
    return placements.map(({ key, taskId, taskDisplayId, taskPos, agent }) => ({ key, taskId, taskDisplayId, taskPos, agent, rect: rects[key]! }))
  })

  const allRects = computed<CanvasRect[]>(() => [...taskEntries.value.map((entry) => taskRect(entry.position)), ...terminals.value.map((term) => term.rect)])

  const canvasSize = computed(() => ({
    w: Math.max(MIN_CANVAS_W, ...allRects.value.map((rect) => rect.x + rect.w + CANVAS_MARGIN_PX)),
    h: Math.max(MIN_CANVAS_H, ...allRects.value.map((rect) => rect.y + rect.h + CANVAS_MARGIN_PX)),
  }))

  function occupiedRectsExcept(exclude: { taskId?: string; terminalKey?: string }): CanvasRect[] {
    return [
      ...taskEntries.value.filter((entry) => entry.item.id !== exclude.taskId).map((entry) => taskRect(entry.position)),
      ...terminals.value.filter((term) => term.key !== exclude.terminalKey).map((term) => term.rect),
    ]
  }

  return { taskEntries, terminals, allRects, canvasSize, occupiedRectsExcept }
}
