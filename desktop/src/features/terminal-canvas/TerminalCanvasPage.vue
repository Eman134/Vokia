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
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import CanvasTaskCard, { type CanvasTaskAgent } from './CanvasTaskCard.vue'
import {
  DEFAULT_TASK_H,
  DEFAULT_TASK_W,
  findNonCollidingPosition,
  isCanvasVisibleTask,
  matchesCanvasSearch,
  resolveTaskPositions,
  resolveTerminalRects,
  type CanvasRect,
} from './canvasLayout'
import SimulatedTerminalCard from './SimulatedTerminalCard.vue'
import { useTerminalCanvas } from './useTerminalCanvas'

const SEARCH_ICON = 'M7 2.5a4.5 4.5 0 100 9 4.5 4.5 0 000-9zM10.5 10.5L14 14'
const CLEAR_ICON = 'M4.5 4.5l7 7M11.5 4.5l-7 7'
const MIN_CANVAS_W = 3400
const MIN_CANVAS_H = 2400
const MIN_SCALE = 0.45
const MAX_SCALE = 1.4
const OVERVIEW_THRESHOLD = 0.65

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
const canvas = useTerminalCanvas()

const viewportRef = ref<HTMLElement | null>(null)
const searchQuery = ref('')
const camX = ref(24)
const camY = ref(16)
const camScale = ref(0.92)
const panning = ref(false)

let panStart: { x: number; y: number; cx: number; cy: number } | null = null

const isOverview = computed(() => camScale.value < OVERVIEW_THRESHOLD)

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
    return {
      id,
      name: roster.nameOf(id),
      role: roleLabelOf(id),
      modelLabel: modelLabelOf(id),
      status,
      stateLabel,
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
    maxX = Math.max(maxX, entry.position.x + DEFAULT_TASK_W + 600)
    maxY = Math.max(maxY, entry.position.y + DEFAULT_TASK_H + 600)
  }
  for (const term of expandedTerminals.value) {
    maxX = Math.max(maxX, term.rect.x + term.rect.w + 600)
    maxY = Math.max(maxY, term.rect.y + term.rect.h + 600)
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
  camX.value = 24
  camY.value = 16
  camScale.value = 0.92
}

function adjustZoom(delta: number): void {
  camScale.value = Math.min(MAX_SCALE, Math.max(MIN_SCALE, +(camScale.value + delta).toFixed(2)))
}

function onViewportPointerDown(event: PointerEvent): void {
  const target = event.target as HTMLElement | null
  if (target?.closest('[data-canvas-task-id], [data-canvas-terminal-key], [data-canvas-chrome]')) return
  panning.value = true
  panStart = { x: event.clientX, y: event.clientY, cx: camX.value, cy: camY.value }
  viewportRef.value?.setPointerCapture(event.pointerId)
}

function onViewportPointerMove(event: PointerEvent): void {
  if (!panning.value || !panStart) return
  camX.value = panStart.cx + (event.clientX - panStart.x)
  camY.value = panStart.cy + (event.clientY - panStart.y)
}

function onViewportPointerUp(): void {
  panning.value = false
  panStart = null
}

function onViewportWheel(event: WheelEvent): void {
  const target = event.target as HTMLElement | null
  if (target?.closest('.overflow-y-auto') && !event.ctrlKey) return
  event.preventDefault()
  adjustZoom(event.deltaY < 0 ? 0.08 : -0.08)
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

function startTaskDrag(taskId: string, startPos: { x: number; y: number }, event: PointerEvent): void {
  if ((event.target as HTMLElement | null)?.closest('button')) return
  const originX = event.clientX
  const originY = event.clientY
  let lastPos = startPos

  function onMove(moveEv: PointerEvent): void {
    const nextX = Math.round(startPos.x + (moveEv.clientX - originX) / camScale.value)
    const nextY = Math.round(startPos.y + (moveEv.clientY - originY) / camScale.value)
    lastPos = { x: nextX, y: nextY }
    canvas.setTaskPosition(taskId, lastPos)
  }
  function onUp(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    const safePos = findNonCollidingPosition(
      lastPos,
      { w: DEFAULT_TASK_W, h: DEFAULT_TASK_H },
      occupiedRectsExcept(taskId),
    )
    canvas.setTaskPosition(taskId, safePos)
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function startTerminalDrag(
  key: string,
  startRect: { x: number; y: number; w: number; h: number },
  event: PointerEvent,
): void {
  if ((event.target as HTMLElement | null)?.closest('button')) return
  const originX = event.clientX
  const originY = event.clientY
  let lastRect = startRect

  function onMove(moveEv: PointerEvent): void {
    lastRect = {
      ...startRect,
      x: Math.round(startRect.x + (moveEv.clientX - originX) / camScale.value),
      y: Math.round(startRect.y + (moveEv.clientY - originY) / camScale.value),
    }
    canvas.setTerminalRect(key, lastRect)
  }
  function onUp(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    const safePos = findNonCollidingPosition(
      { x: lastRect.x, y: lastRect.y },
      { w: lastRect.w, h: lastRect.h },
      occupiedRectsExcept(undefined, key),
    )
    canvas.setTerminalRect(key, { ...lastRect, x: safePos.x, y: safePos.y })
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function startTerminalResize(
  key: string,
  startRect: { x: number; y: number; w: number; h: number },
  event: PointerEvent,
): void {
  const originX = event.clientX
  const originY = event.clientY

  function onMove(moveEv: PointerEvent): void {
    canvas.setTerminalRect(key, {
      ...startRect,
      w: Math.max(320, Math.round(startRect.w + (moveEv.clientX - originX) / camScale.value)),
      h: Math.max(220, Math.round(startRect.h + (moveEv.clientY - originY) / camScale.value)),
    })
  }
  function onUp(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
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
})

onUnmounted(() => {
  panStart = null
})
</script>

<template>
  <main
    ref="viewportRef"
    class="relative min-h-0 min-w-0 flex-1 overflow-hidden bg-paper"
    :class="panning ? 'cursor-grabbing' : 'cursor-grab'"
    data-testid="live-canvas-page"
    @pointerdown="onViewportPointerDown"
    @pointermove="onViewportPointerMove"
    @pointerup="onViewportPointerUp"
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
      class="absolute top-5.5 right-6 z-15 flex flex-wrap items-center justify-end gap-2"
    >
      <label
        class="flex h-9 w-72 items-center gap-2 rounded-md border border-line bg-surface px-2.5 shadow-paper focus-within:border-ink-pen"
      >
        <UiIcon :path="SEARCH_ICON" :size="14" class="shrink-0 text-muted" />
        <input
          v-model="searchQuery"
          type="search"
          data-testid="live-canvas-search"
          class="min-w-0 flex-1 bg-transparent text-small text-ink placeholder:text-faint focus:outline-none"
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
      class="flex h-full items-center justify-center p-8"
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
      <svg class="pointer-events-none absolute inset-0 size-full overflow-visible" aria-hidden="true">
        <path
          v-for="edge in edges"
          :key="edge.key"
          :d="edge.path"
          fill="none"
          :stroke="edge.live ? 'var(--color-ink-pen)' : 'var(--color-graphite)'"
          :stroke-width="edge.live ? 1.6 : 1.4"
          stroke-dasharray="4 4"
          :opacity="edge.live ? 0.9 : 0.7"
        />
      </svg>

      <span
        v-for="edge in edges"
        :key="`note-${edge.key}`"
        class="pointer-events-none absolute z-4 -translate-x-1/2 -translate-y-1/2 rounded-sm bg-paper/90 px-1 font-hand text-annotation whitespace-nowrap text-muted"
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
        @toggle-expand="canvas.toggleTask(entry.item.id)"
        @drag-start="startTaskDrag(entry.item.id, entry.position, $event)"
        @open-detail="backlog.open(entry.item.id)"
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
        @drag-start="startTerminalDrag(term.key, term.rect, $event)"
        @resize-start="startTerminalResize(term.key, term.rect, $event)"
      />
    </div>

    <div
      data-canvas-chrome
      class="absolute bottom-5 left-5.5 z-15 flex items-center gap-0.5 rounded-sm border border-line bg-surface p-0.5 shadow-paper"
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
