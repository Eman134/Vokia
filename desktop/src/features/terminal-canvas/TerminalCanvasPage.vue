<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { DOT_GRID_CLASSES } from '../../ui/dotGrid'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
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
import SimulatedTerminalCard from './SimulatedTerminalCard.vue'
import { useTerminalCanvas } from './useTerminalCanvas'

const DEFAULT_TASK_W = 344
const DEFAULT_TASK_H = 260
const DEFAULT_TERM_W = 416
const DEFAULT_TERM_H = 306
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
const camX = ref(24)
const camY = ref(16)
const camScale = ref(0.92)
const panning = ref(false)

let panStart: { x: number; y: number; cx: number; cy: number } | null = null

const isOverview = computed(() => camScale.value < OVERVIEW_THRESHOLD)

const topLevelTasks = computed<BacklogItem[]>(() =>
  backlog.items.filter((item) => !item.parent),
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

const taskEntries = computed(() =>
  topLevelTasks.value.map((item, index) => {
    const agents = agentsForTask(item)
    const hasPermission = agents.some((a) => a.status === 'waiting')
    const saved = canvas.taskPositions[item.id]
    const position = saved ?? {
      x: 52 + (index % 3) * 400,
      y: 120 + Math.floor(index / 3) * 340,
    }
    return {
      item,
      agents,
      hasPermission,
      expanded: canvas.isExpanded(item.id),
      position,
    }
  }),
)

const expandedTerminals = computed(() => {
  const list: {
    key: string
    taskId: string
    taskDisplayId: string
    taskPos: { x: number; y: number }
    agent: CanvasTaskAgent
    rect: { x: number; y: number; w: number; h: number }
  }[] = []

  for (const entry of taskEntries.value) {
    if (!entry.expanded) continue
    entry.agents.forEach((agent, agentIndex) => {
      const key = `${entry.item.id}:${agent.id}`
      const saved = canvas.terminalRects[key]
      const colOffset = (agentIndex % 2) * (DEFAULT_TERM_W + 24)
      const rowOffset = Math.floor(agentIndex / 2) * (DEFAULT_TERM_H + 24)
      const rect = {
        x: saved?.x ?? Math.max(24, entry.position.x + colOffset - (entry.agents.length > 1 ? 32 : 0)),
        y: saved?.y ?? entry.position.y + DEFAULT_TASK_H + 72 + rowOffset,
        w: saved?.w ?? DEFAULT_TERM_W,
        h: saved?.h ?? DEFAULT_TERM_H,
      }
      list.push({
        key,
        taskId: entry.item.id,
        taskDisplayId: entry.item.publicId ?? entry.item.id,
        taskPos: entry.position,
        agent,
        rect,
      })
    })
  }
  return list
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
  camY.value = Math.round(90 - entry.position.y * camScale.value)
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

function startTaskDrag(taskId: string, startPos: { x: number; y: number }, event: PointerEvent): void {
  if ((event.target as HTMLElement | null)?.closest('button')) return
  const originX = event.clientX
  const originY = event.clientY

  function onMove(moveEv: PointerEvent): void {
    const nextX = Math.round(startPos.x + (moveEv.clientX - originX) / camScale.value)
    const nextY = Math.round(startPos.y + (moveEv.clientY - originY) / camScale.value)
    canvas.setTaskPosition(taskId, { x: nextX, y: nextY })
  }
  function onUp(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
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

  function onMove(moveEv: PointerEvent): void {
    canvas.setTerminalRect(key, {
      ...startRect,
      x: Math.round(startRect.x + (moveEv.clientX - originX) / camScale.value),
      y: Math.round(startRect.y + (moveEv.clientY - originY) / camScale.value),
    })
  }
  function onUp(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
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
      class="absolute top-5.5 right-6 z-15 flex items-center gap-1 rounded-md border border-line bg-surface p-1 shadow-paper"
    >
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

    <div
      v-if="taskEntries.length === 0"
      class="flex h-full items-center justify-center p-8"
    >
      <UiEmpty
        :title="t('liveCanvas.emptyTitle')"
        :text="t('liveCanvas.emptyText')"
      />
    </div>

    <div
      v-else
      class="absolute top-0 left-0 h-[2400px] w-[3400px] origin-top-left"
      :style="{ transform: `translate(${camX}px, ${camY}px) scale(${camScale})` }"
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
