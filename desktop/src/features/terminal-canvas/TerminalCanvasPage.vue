<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { DOT_GRID_CLASSES } from '../../ui/dotGrid'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useRoles } from '../agents/useRoles'
import { isUnassigned, type BacklogItem } from '../backlog/backlogTypes'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { STATE_LABELS } from '../team/agentStateStyle'
import type { Agent } from '../team/events'
import { stopAgentTurn } from '../team/teamApi'
import { detectStalledCommand, formatStalledDuration } from '../team/stalledTask'
import { useConsole } from '../console/useConsole'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import CanvasTaskCard, { type CanvasTaskAgent } from './CanvasTaskCard.vue'
import {
  computeFitCamera,
  DEFAULT_TASK_H,
  DEFAULT_TASK_W,
  findNonCollidingPosition,
  isCanvasVisibleTask,
  matchesCanvasSearch,
  MIN_TERM_H,
  MIN_TERM_W,
  resolveTaskPositions,
  resolveTerminalRects,
  type CanvasRect,
} from './canvasLayout'
import SimulatedTerminalCard from './SimulatedTerminalCard.vue'
import { useTerminalCanvas } from './useTerminalCanvas'

const SEARCH_ICON = 'M7 2.5a4.5 4.5 0 100 9 4.5 4.5 0 000-9zM10.5 10.5L14 14'
const CLEAR_ICON = 'M4.5 4.5l7 7M11.5 4.5l-7 7'
const MIN_CANVAS_W = 3600
const MIN_CANVAS_H = 2600
const DEFAULT_SCALE = 1
const MIN_SCALE = 0.4
const MAX_SCALE = 1.8
const MAX_AUTO_FIT_SCALE = 1.15
const OVERVIEW_THRESHOLD = 0.56
const DRAG_THRESHOLD_PX = 3
const SELECTABLE_TARGET_SELECTOR = 'input, textarea, select, [data-terminal-selectable]'

interface CanvasEdge {
  key: string
  path: string
  note: string
  noteX: number
  noteY: number
  live: boolean
}

const { t } = useI18n()
const projects = useProjects()
const backlog = useBacklog()
const roster = useRoster()
const roles = useRoles()
const feed = useFeed()
const consoleStore = useConsole()
const canvas = useTerminalCanvas()
const now = ref(Date.now())
const stoppingAgents = ref<Set<Agent>>(new Set())
let stalledClock: ReturnType<typeof setInterval> | undefined

async function stopCanvasAgent(taskId: string, agentId: Agent): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined || stoppingAgents.value.has(agentId)) return
  const next = new Set(stoppingAgents.value)
  next.add(agentId)
  stoppingAgents.value = next
  try {
    await stopAgentTurn(projectId, agentId, taskId)
  } finally {
    const after = new Set(stoppingAgents.value)
    after.delete(agentId)
    stoppingAgents.value = after
  }
}

const viewportRef = ref<HTMLElement | null>(null)
const searchQuery = ref('')
const camX = ref(24)
const camY = ref(16)
const camScale = ref(DEFAULT_SCALE)
const panning = ref(false)
const activeDrag = ref<'task' | 'terminal' | 'resize' | null>(null)

const isInteracting = computed(() => panning.value || activeDrag.value !== null)

let panStart: { x: number; y: number; cx: number; cy: number; pointerId: number } | null = null
let cancelActiveDrag: (() => void) | null = null

const isOverview = computed(() => camScale.value < OVERVIEW_THRESHOLD)

function clearBrowserSelection(): void {
  window.getSelection()?.removeAllRanges()
}

function isSelectableTarget(target: EventTarget | null): boolean {
  const el =
    target instanceof Element
      ? target
      : target instanceof Node
        ? target.parentElement
        : null
  return Boolean(el?.closest(SELECTABLE_TARGET_SELECTOR))
}

const activeCanvasTasks = computed<BacklogItem[]>(() =>
  backlog.items.filter(isCanvasVisibleTask),
)

const roleNameMap = computed(() => {
  const map = new Map<string, string>()
  for (const role of roles.roles) {
    map.set(role.id, role.name)
  }
  return map
})

function roleLabelOf(agentId: Agent): string {
  const profile = roster.profileOf(agentId)
  if (!profile) return ''
  if (profile.title && profile.title.trim() !== '') return profile.title.trim()
  return roleNameMap.value.get(profile.role) ?? profile.role
}

function modelLabelOf(agentId: Agent): string {
  const profile = roster.profileOf(agentId)
  if (!profile) return agentId
  const cli = profile.cli?.trim()
  const model = profile.model?.trim()
  if (cli && model) return `${cli} · ${model}`
  return model || cli || agentId
}

function agentsForTask(item: BacklogItem): CanvasTaskAgent[] {
  const ids = new Set<Agent>()
  if (!isUnassigned(item)) {
    ids.add(item.who)
  }
  for (const entry of feed.feed) {
    if (entry.type === 'message' && entry.itemId === item.id) {
      if (entry.from !== 'user') ids.add(entry.from)
      if (entry.to !== 'user') ids.add(entry.to)
    }
  }
  if (ids.size === 0) {
    const leader = roster.agents[0]
    if (leader) ids.add(leader.id)
  }

  return [...ids].map((id) => {
    const waiting = feed.projectPermissions.some((perm) => perm.agent === id)
    const working = feed.activeAgents.some((profile) => profile.id === id)
    const status: 'working' | 'waiting' | 'idle' = waiting ? 'waiting' : working ? 'working' : 'idle'
    const stateLabel = waiting
      ? t('liveCanvas.badge.needsYou')
      : working
        ? STATE_LABELS[feed.stateOf(id)]
        : t('liveCanvas.badge.idle')
    const stalled = detectStalledCommand({
      working,
      entries: consoleStore.entriesOf(id),
      activity: feed.liveActivityOf(id, item.id),
      now: now.value,
      since: feed.sinceOf(id),
    })
    return {
      id,
      name: roster.nameOf(id),
      role: roleLabelOf(id),
      modelLabel: modelLabelOf(id),
      status,
      stateLabel,
      stalledLabel: stalled
        ? t('liveCanvas.terminal.stalled', { time: formatStalledDuration(stalled.elapsedMs) })
        : undefined,
      stalledTooltip: stalled
        ? t('liveCanvas.terminal.stalledTitle', {
            time: formatStalledDuration(stalled.elapsedMs),
            command: stalled.commandLabel,
          })
        : undefined,
    }
  })
}

const taskEntries = computed(() => {
  const candidates = activeCanvasTasks.value
    .map((item) => {
      const agents = agentsForTask(item)
      return {
        item,
        agents,
        hasPermission: agents.some((a) => a.status === 'waiting'),
        expanded: canvas.isExpanded(item.id),
      }
    })
    .filter((entry) =>
      matchesCanvasSearch(
        entry.item,
        entry.agents.map((a) => a.name),
        searchQuery.value,
      ),
    )

  const positions = resolveTaskPositions(
    candidates.map((entry) => entry.item.id),
    canvas.taskPositions,
  )

  return candidates.map((entry) => ({
    ...entry,
    position: positions[entry.item.id],
  }))
})

const expandedTerminals = computed(() => {
  const taskPositions: Record<string, { x: number; y: number }> = {}
  const placements: {
    key: string
    taskId: string
    taskDisplayId: string
    taskPos: { x: number; y: number }
    agent: CanvasTaskAgent
    agentIndex: number
    agentCount: number
  }[] = []

  for (const entry of taskEntries.value) {
    taskPositions[entry.item.id] = entry.position
    if (!entry.expanded) continue
    entry.agents.forEach((agent, agentIndex) => {
      placements.push({
        key: `${entry.item.id}:${agent.id}`,
        taskId: entry.item.id,
        taskDisplayId: entry.item.publicId ?? entry.item.id,
        taskPos: entry.position,
        agent,
        agentIndex,
        agentCount: entry.agents.length,
      })
    })
  }

  const resolvedRects = resolveTerminalRects(taskPositions, placements, canvas.terminalRects)

  return placements.map((item) => ({
    key: item.key,
    taskId: item.taskId,
    taskDisplayId: item.taskDisplayId,
    taskPos: item.taskPos,
    agent: item.agent,
    rect: resolvedRects[item.key],
  }))
})

const canvasSize = computed(() => {
  let maxX = MIN_CANVAS_W
  let maxY = MIN_CANVAS_H
  for (const entry of taskEntries.value) {
    maxX = Math.max(maxX, entry.position.x + DEFAULT_TASK_W + 700)
    maxY = Math.max(maxY, entry.position.y + DEFAULT_TASK_H + 700)
  }
  for (const term of expandedTerminals.value) {
    maxX = Math.max(maxX, term.rect.x + term.rect.w + 700)
    maxY = Math.max(maxY, term.rect.y + term.rect.h + 700)
  }
  return { w: maxX, h: maxY }
})

const edges = computed<CanvasEdge[]>(() => {
  if (!canvas.showConnections) return []
  return expandedTerminals.value.map((term) => {
    const p1 = { x: term.taskPos.x + DEFAULT_TASK_W / 2, y: term.taskPos.y + DEFAULT_TASK_H / 2 }
    const p2 = { x: term.rect.x + term.rect.w / 2, y: term.rect.y + term.rect.h / 2 }
    const cx = (p1.x + p2.x) / 2
    const cy = (p1.y + p2.y) / 2 - 18
    return {
      key: term.key,
      path: `M ${p1.x} ${p1.y} Q ${cx} ${cy} ${p2.x} ${p2.y}`,
      note: term.agent.role || term.agent.name,
      noteX: cx,
      noteY: (p1.y + p2.y) / 2 - 10,
      live: term.agent.status === 'working',
    }
  })
})

const subtitleText = computed(() => {
  const total = taskEntries.value.length
  const expandedCount = taskEntries.value.filter((entry) => entry.expanded).length
  if (expandedCount > 0) {
    return t('liveCanvas.subtitleExpanded', { total, expanded: expandedCount })
  }
  return t('liveCanvas.subtitle', { total }, total)
})

function centerOnTask(taskId: string): void {
  const entry = taskEntries.value.find((e) => e.item.id === taskId)
  if (!entry) return
  const viewport = viewportRef.value
  if (viewport && viewport.clientWidth > 0) {
    camX.value = Math.round(
      viewport.clientWidth / 2 - (entry.position.x + DEFAULT_TASK_W / 2) * camScale.value,
    )
    camY.value = Math.round(112 - entry.position.y * camScale.value)
    return
  }
  camX.value = Math.round(80 - entry.position.x * camScale.value)
  camY.value = Math.round(110 - entry.position.y * camScale.value)
}

function focusFirstSearchMatch(): void {
  const first = taskEntries.value[0]
  if (first) {
    centerOnTask(first.item.id)
  }
}

function clearSearch(): void {
  searchQuery.value = ''
}

function fitCamera(): void {
  const viewport = viewportRef.value
  const rects: CanvasRect[] = [
    ...taskEntries.value.map((entry) => ({
      x: entry.position.x,
      y: entry.position.y,
      w: DEFAULT_TASK_W,
      h: DEFAULT_TASK_H,
    })),
    ...expandedTerminals.value.map((term) => term.rect),
  ]
  if (!viewport || rects.length === 0) {
    camX.value = 24
    camY.value = 16
    camScale.value = DEFAULT_SCALE
    return
  }
  const fitted = computeFitCamera(rects, {
    viewportW: viewport.clientWidth,
    viewportH: viewport.clientHeight,
    minScale: MIN_SCALE,
    maxAutoScale: MAX_AUTO_FIT_SCALE,
  })
  camX.value = fitted.x
  camY.value = fitted.y
  camScale.value = fitted.scale
}

function zoomAt(delta: number, anchorClientX?: number, anchorClientY?: number): void {
  const clamped = Math.min(MAX_SCALE, Math.max(MIN_SCALE, +(camScale.value + delta).toFixed(2)))
  const viewport = viewportRef.value
  if (!viewport || clamped === camScale.value) {
    camScale.value = clamped
    return
  }
  const rect = viewport.getBoundingClientRect()
  const px = anchorClientX !== undefined ? anchorClientX - rect.left : rect.width / 2
  const py = anchorClientY !== undefined ? anchorClientY - rect.top : rect.height / 2
  const worldX = (px - camX.value) / camScale.value
  const worldY = (py - camY.value) / camScale.value
  camScale.value = clamped
  camX.value = Math.round(px - worldX * clamped)
  camY.value = Math.round(py - worldY * clamped)
}

function adjustZoom(delta: number): void {
  zoomAt(delta)
}

function onViewportMouseDown(event: MouseEvent): void {
  if (event.button !== 0 && event.button !== 1) return
  if (isSelectableTarget(event.target)) return
  if (
    document.activeElement instanceof HTMLElement &&
    document.activeElement.matches('input, textarea, select') &&
    !(event.target as HTMLElement | null)?.closest('button')
  ) {
    document.activeElement.blur()
  }
  event.preventDefault()
}

function onViewportSelectStart(event: Event): void {
  if (isInteracting.value || !isSelectableTarget(event.target)) {
    event.preventDefault()
  }
}

function onViewportPointerDown(event: PointerEvent): void {
  if (event.button !== 0 && event.button !== 1) return
  const target = event.target as HTMLElement | null
  if (
    event.button === 0 &&
    target?.closest('[data-canvas-task-id], [data-canvas-terminal-key], [data-canvas-chrome]')
  ) {
    return
  }
  if (event.button === 1 && target?.closest('input, textarea, select, button')) return
  event.preventDefault()
  clearBrowserSelection()
  panning.value = true
  panStart = {
    x: event.clientX,
    y: event.clientY,
    cx: camX.value,
    cy: camY.value,
    pointerId: event.pointerId,
  }
  try {
    viewportRef.value?.setPointerCapture(event.pointerId)
  } catch {
    // Alguns ambientes sintéticos não suportam pointer capture.
  }
}

function onViewportPointerMove(event: PointerEvent): void {
  if (!panning.value || !panStart) return
  camX.value = panStart.cx + (event.clientX - panStart.x)
  camY.value = panStart.cy + (event.clientY - panStart.y)
}

function onViewportPointerUp(): void {
  if (panStart !== null) {
    try {
      if (viewportRef.value?.hasPointerCapture(panStart.pointerId)) {
        viewportRef.value.releasePointerCapture(panStart.pointerId)
      }
    } catch {
      // Ignora se a captura já foi liberada pelo navegador.
    }
  }
  panning.value = false
  panStart = null
}

function onViewportWheel(event: WheelEvent): void {
  const target = event.target as HTMLElement | null
  if (target?.closest('.overflow-y-auto') && !event.ctrlKey) return
  event.preventDefault()
  zoomAt(event.deltaY < 0 ? 0.08 : -0.08, event.clientX, event.clientY)
}

function occupiedRectsExcept(excludeTaskId?: string, excludeTermKey?: string): CanvasRect[] {
  const occupied: CanvasRect[] = []
  for (const entry of taskEntries.value) {
    if (entry.item.id === excludeTaskId) continue
    occupied.push({
      x: entry.position.x,
      y: entry.position.y,
      w: DEFAULT_TASK_W,
      h: DEFAULT_TASK_H,
    })
  }
  for (const term of expandedTerminals.value) {
    if (term.key === excludeTermKey) continue
    occupied.push(term.rect)
  }
  return occupied
}

function beginWindowDrag(
  kind: 'task' | 'terminal' | 'resize',
  event: PointerEvent,
  handlers: {
    onMove: (moveEv: PointerEvent) => void
    onEnd: (moved: boolean) => void
  },
): void {
  if (event.button !== 0) return
  event.preventDefault()
  clearBrowserSelection()
  cancelActiveDrag?.()

  const originX = event.clientX
  const originY = event.clientY
  let moved = false
  activeDrag.value = kind

  function cleanup(): void {
    window.removeEventListener('pointermove', handleMove)
    window.removeEventListener('pointerup', handleUp)
    window.removeEventListener('pointercancel', handleUp)
    window.removeEventListener('blur', handleUp)
    if (cancelActiveDrag === cleanup) {
      cancelActiveDrag = null
    }
    activeDrag.value = null
  }

  function handleMove(moveEv: PointerEvent): void {
    if (!moved && Math.hypot(moveEv.clientX - originX, moveEv.clientY - originY) < DRAG_THRESHOLD_PX) {
      return
    }
    moved = true
    handlers.onMove(moveEv)
  }

  function handleUp(): void {
    cleanup()
    handlers.onEnd(moved)
  }

  cancelActiveDrag = cleanup
  window.addEventListener('pointermove', handleMove)
  window.addEventListener('pointerup', handleUp)
  window.addEventListener('pointercancel', handleUp)
  window.addEventListener('blur', handleUp)
}

function startTaskDrag(taskId: string, startPos: { x: number; y: number }, event: PointerEvent): void {
  if ((event.target as HTMLElement | null)?.closest('button, a, input, textarea, select')) return
  const originX = event.clientX
  const originY = event.clientY
  let lastPos = startPos

  beginWindowDrag('task', event, {
    onMove(moveEv) {
      const nextX = Math.round(startPos.x + (moveEv.clientX - originX) / camScale.value)
      const nextY = Math.round(startPos.y + (moveEv.clientY - originY) / camScale.value)
      lastPos = { x: nextX, y: nextY }
      canvas.setTaskPosition(taskId, lastPos)
    },
    onEnd(moved) {
      if (!moved) return
      const safePos = findNonCollidingPosition(
        lastPos,
        { w: DEFAULT_TASK_W, h: DEFAULT_TASK_H },
        occupiedRectsExcept(taskId),
      )
      canvas.setTaskPosition(taskId, safePos)
    },
  })
}

function startTerminalDrag(
  key: string,
  startRect: { x: number; y: number; w: number; h: number },
  event: PointerEvent,
): void {
  if ((event.target as HTMLElement | null)?.closest('button, a, input, textarea, select')) return
  const originX = event.clientX
  const originY = event.clientY
  const savedCustomSize = canvas.terminalRects[key]?.customSize
  let lastRect = { ...startRect, customSize: savedCustomSize }

  beginWindowDrag('terminal', event, {
    onMove(moveEv) {
      lastRect = {
        ...startRect,
        customSize: savedCustomSize,
        x: Math.round(startRect.x + (moveEv.clientX - originX) / camScale.value),
        y: Math.round(startRect.y + (moveEv.clientY - originY) / camScale.value),
      }
      canvas.setTerminalRect(key, lastRect)
    },
    onEnd(moved) {
      if (!moved) return
      const safePos = findNonCollidingPosition(
        { x: lastRect.x, y: lastRect.y },
        { w: lastRect.w, h: lastRect.h },
        occupiedRectsExcept(undefined, key),
      )
      canvas.setTerminalRect(key, { ...lastRect, x: safePos.x, y: safePos.y })
    },
  })
}

function startTerminalResize(
  key: string,
  startRect: { x: number; y: number; w: number; h: number },
  event: PointerEvent,
): void {
  const originX = event.clientX
  const originY = event.clientY

  beginWindowDrag('resize', event, {
    onMove(moveEv) {
      canvas.setTerminalRect(key, {
        ...startRect,
        customSize: true,
        w: Math.max(MIN_TERM_W, Math.round(startRect.w + (moveEv.clientX - originX) / camScale.value)),
        h: Math.max(MIN_TERM_H, Math.round(startRect.h + (moveEv.clientY - originY) / camScale.value)),
      })
    },
    onEnd() {},
  })
}

watch(
  () => projects.selected?.id ?? null,
  (projectId) => {
    canvas.loadForProject(projectId)
    if (projectId !== null) {
      void backlog.load(projectId)
    }
  },
  { immediate: true },
)

watch(
  () => [canvas.pendingFocusTaskId, taskEntries.value.length],
  () => {
    const targetId = canvas.consumePendingFocus()
    if (targetId) {
      centerOnTask(targetId)
    }
  },
  { immediate: true },
)

onMounted(() => {
  if (roles.roles.length === 0) void roles.load()
  if (roster.agents.length === 0) void roster.load()
  stalledClock = setInterval(() => {
    now.value = Date.now()
  }, 5000)
})

onUnmounted(() => {
  if (stalledClock !== undefined) clearInterval(stalledClock)
  onViewportPointerUp()
  cancelActiveDrag?.()
})
</script>

<template>
  <main
    ref="viewportRef"
    class="relative min-h-0 min-w-0 flex-1 overflow-hidden bg-paper select-none"
    :class="[
      panning ? 'cursor-grabbing' : 'cursor-grab',
      isInteracting ? 'canvas-interacting' : '',
    ]"
    data-testid="live-canvas-page"
    @mousedown="onViewportMouseDown"
    @selectstart="onViewportSelectStart"
    @pointerdown="onViewportPointerDown"
    @pointermove="onViewportPointerMove"
    @pointerup="onViewportPointerUp"
    @pointercancel="onViewportPointerUp"
    @lostpointercapture="onViewportPointerUp"
    @wheel="onViewportWheel"
  >
    <div :class="DOT_GRID_CLASSES" aria-hidden="true" />

    <header class="pointer-events-none absolute top-5.5 left-6.5 z-15 select-none">
      <div class="w-fit max-w-full">
        <h1 class="text-section font-semibold tracking-tight text-ink">
          {{ t('liveCanvas.title') }}
        </h1>
        <UiHandLine class="h-1.5 w-full text-graphite" />
      </div>
      <p class="mt-1 text-small text-muted">{{ subtitleText }}</p>
    </header>

    <div
      data-canvas-chrome
      role="toolbar"
      :aria-label="t('liveCanvas.toolbarAria')"
      class="absolute top-5.5 right-6 z-15 flex flex-wrap items-center justify-end gap-2 select-none"
    >
      <label
        class="flex h-9 w-72 items-center gap-2 rounded-md border border-line bg-surface px-2.5 shadow-paper focus-within:border-ink-pen"
      >
        <UiIcon :path="SEARCH_ICON" :size="14" class="shrink-0 text-muted" />
        <input
          v-model="searchQuery"
          type="search"
          data-testid="live-canvas-search"
          class="min-w-0 flex-1 select-text bg-transparent text-small text-ink placeholder:text-faint focus:outline-none"
          :placeholder="t('liveCanvas.search.placeholder')"
          :aria-label="t('liveCanvas.search.aria')"
          @keydown.enter.prevent="focusFirstSearchMatch"
          @keydown.escape.stop="clearSearch"
        />
        <button
          v-if="searchQuery.trim().length > 0"
          type="button"
          class="grid size-5 shrink-0 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :aria-label="t('liveCanvas.search.clear')"
          @click="clearSearch"
        >
          <UiIcon :path="CLEAR_ICON" :size="12" />
        </button>
      </label>

      <div class="flex items-center gap-1 rounded-md border border-line bg-surface p-1 shadow-paper">
        <button
          type="button"
          :class="[
            'h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium transition-colors',
            INK_FOCUS_CLASSES,
            canvas.showConnections ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="canvas.toggleConnections()"
        >
          {{ t('liveCanvas.toolbar.connections') }}
        </button>
        <span class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
        <button
          type="button"
          :class="`h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="canvas.collapseAll()"
        >
          {{ t('liveCanvas.toolbar.collapseAll') }}
        </button>
        <button
          type="button"
          :class="`h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="canvas.resetLayout(); fitCamera()"
        >
          {{ t('liveCanvas.toolbar.organize') }}
        </button>
      </div>
    </div>

    <div
      v-if="taskEntries.length === 0"
      class="relative z-1 flex h-full select-none items-center justify-center p-8"
    >
      <UiEmpty
        :title="searchQuery.trim() ? t('liveCanvas.search.emptyTitle') : t('liveCanvas.emptyTitle')"
        :text="searchQuery.trim() ? t('liveCanvas.search.emptyText', { query: searchQuery.trim() }) : t('liveCanvas.emptyText')"
      />
    </div>

    <div
      v-else
      class="absolute top-0 left-0 origin-top-left"
      :style="{
        width: `${canvasSize.w}px`,
        height: `${canvasSize.h}px`,
        transform: `translate(${camX}px, ${camY}px) scale(${camScale})`,
      }"
    >
      <svg class="pointer-events-none absolute inset-0 size-full overflow-visible select-none" aria-hidden="true">
        <path
          v-for="edge in edges"
          :key="edge.key"
          :d="edge.path"
          fill="none"
          :stroke="edge.live ? 'var(--color-ink-pen)' : 'var(--color-graphite)'"
          :stroke-width="edge.live ? 2 : 1.6"
          stroke-dasharray="5 5"
          :opacity="edge.live ? 0.92 : 0.72"
        />
      </svg>

      <span
        v-for="edge in edges"
        :key="`note-${edge.key}`"
        class="pointer-events-none absolute z-4 -translate-x-1/2 -translate-y-1/2 select-none rounded-sm border border-line/70 bg-paper/95 px-2 py-0.5 font-hand text-annotation whitespace-nowrap text-muted shadow-seg"
        :style="{ left: `${edge.noteX}px`, top: `${edge.noteY}px` }"
      >
        {{ edge.note }}
      </span>

      <CanvasTaskCard
        v-for="entry in taskEntries"
        :key="entry.item.id"
        :item="entry.item"
        :agents="entry.agents"
        :expanded="entry.expanded"
        :has-permission="entry.hasPermission"
        :position="entry.position"
        :stopping-agents="stoppingAgents"
        @toggle-expand="canvas.toggleTask(entry.item.id)"
        @drag-start="startTaskDrag(entry.item.id, entry.position, $event)"
        @open-detail="backlog.open(entry.item.id)"
        @stop-agent="(agentId) => void stopCanvasAgent(entry.item.id, agentId)"
      />

      <SimulatedTerminalCard
        v-for="term in expandedTerminals"
        :key="term.key"
        :task-id="term.taskId"
        :task-display-id="term.taskDisplayId"
        :agent="term.agent.id"
        :agent-name="term.agent.name"
        :agent-role="term.agent.role"
        :model-label="term.agent.modelLabel"
        :rect="term.rect"
        :overview="isOverview"
        :interacting="isInteracting"
        @drag-start="startTerminalDrag(term.key, term.rect, $event)"
        @resize-start="startTerminalResize(term.key, term.rect, $event)"
      />
    </div>

    <div
      data-canvas-chrome
      class="absolute bottom-5 left-5.5 z-15 flex select-none items-center gap-0.5 rounded-sm border border-line bg-surface p-0.5 shadow-paper"
    >
      <button
        type="button"
        :class="`h-7 cursor-pointer rounded-sm px-2 text-small text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        :aria-label="t('liveCanvas.zoom.out')"
        @click="adjustZoom(-0.1)"
      >
        −
      </button>
      <span class="min-w-11 text-center font-mono text-tiny text-muted">
        {{ Math.round(camScale * 100) }}%
      </span>
      <button
        type="button"
        :class="`h-7 cursor-pointer rounded-sm px-2 text-small text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        :aria-label="t('liveCanvas.zoom.in')"
        @click="adjustZoom(0.1)"
      >
        +
      </button>
      <button
        type="button"
        :class="`h-7 cursor-pointer rounded-sm px-2 text-small text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        @click="fitCamera"
      >
        {{ t('liveCanvas.zoom.fit') }}
      </button>
    </div>
  </main>
</template>

<style scoped>
.canvas-interacting,
.canvas-interacting * {
  user-select: none !important;
  -webkit-user-select: none !important;
}
</style>
