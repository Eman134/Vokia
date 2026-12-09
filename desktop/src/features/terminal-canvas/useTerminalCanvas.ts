import { ref } from 'vue'
import { defineStore } from 'pinia'
import { useNavigation } from '../../shell/useNavigation'

export interface CanvasPoint {
  x: number
  y: number
}

export interface TerminalRect extends CanvasPoint {
  w?: number
  h?: number
  customSize?: boolean
}

const STORAGE_PREFIX = 'vokia.liveCanvas.v1:'

interface PersistedCanvasLayout {
  tasks: Record<string, CanvasPoint>
  terminals: Record<string, TerminalRect>
}

export const useTerminalCanvas = defineStore('terminalCanvas', () => {
  const expandedTaskIds = ref<string[]>([])
  const taskPositions = ref<Record<string, CanvasPoint>>({})
  const terminalRects = ref<Record<string, TerminalRect>>({})
  const showConnections = ref(true)
  const pendingFocusTaskId = ref<string | null>(null)
  const activeProjectId = ref<number | null>(null)

  function storageKey(projectId: number): string {
    return `${STORAGE_PREFIX}${projectId}`
  }

  function loadForProject(projectId: number | null): void {
    if (activeProjectId.value === projectId) return
    activeProjectId.value = projectId
    expandedTaskIds.value = []
    if (projectId === null) {
      taskPositions.value = {}
      terminalRects.value = {}
      return
    }
    try {
      const raw = localStorage.getItem(storageKey(projectId))
      if (!raw) {
        taskPositions.value = {}
        terminalRects.value = {}
        return
      }
      const parsed = JSON.parse(raw) as Partial<PersistedCanvasLayout>
      taskPositions.value = parsed.tasks ?? {}
      terminalRects.value = parsed.terminals ?? {}
    } catch {
      taskPositions.value = {}
      terminalRects.value = {}
    }
  }

  function persist(): void {
    const projectId = activeProjectId.value
    if (projectId === null) return
    try {
      const payload: PersistedCanvasLayout = {
        tasks: taskPositions.value,
        terminals: terminalRects.value,
      }
      localStorage.setItem(storageKey(projectId), JSON.stringify(payload))
    } catch {
      // Quota de armazenamento cheia ou bloqueada.
    }
  }

  function isExpanded(taskId: string): boolean {
    return expandedTaskIds.value.includes(taskId)
  }

  function toggleTask(taskId: string): void {
    if (isExpanded(taskId)) {
      expandedTaskIds.value = expandedTaskIds.value.filter((id) => id !== taskId)
    } else {
      expandedTaskIds.value = [...expandedTaskIds.value, taskId]
    }
  }

  function expandTask(taskId: string): void {
    if (!isExpanded(taskId)) {
      expandedTaskIds.value = [...expandedTaskIds.value, taskId]
    }
  }

  function collapseAll(): void {
    expandedTaskIds.value = []
  }

  function setTaskPosition(taskId: string, point: CanvasPoint): void {
    taskPositions.value = { ...taskPositions.value, [taskId]: point }
    persist()
  }

  function setTerminalRect(key: string, rect: TerminalRect): void {
    terminalRects.value = { ...terminalRects.value, [key]: rect }
    persist()
  }

  function resetLayout(): void {
    taskPositions.value = {}
    terminalRects.value = {}
    persist()
  }

  function toggleConnections(): void {
    showConnections.value = !showConnections.value
  }

  function openTaskInCanvas(taskId: string): void {
    expandTask(taskId)
    pendingFocusTaskId.value = taskId
    useNavigation().goTo('live-canvas')
  }

  function consumePendingFocus(): string | null {
    const next = pendingFocusTaskId.value
    pendingFocusTaskId.value = null
    return next
  }

  return {
    expandedTaskIds,
    taskPositions,
    terminalRects,
    showConnections,
    pendingFocusTaskId,
    loadForProject,
    isExpanded,
    toggleTask,
    expandTask,
    collapseAll,
    setTaskPosition,
    setTerminalRect,
    resetLayout,
    toggleConnections,
    openTaskInCanvas,
    consumePendingFocus,
  }
})
