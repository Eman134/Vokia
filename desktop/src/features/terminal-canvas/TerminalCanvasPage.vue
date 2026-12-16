<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { DOT_GRID_CLASSES } from '../../ui/dotGrid'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import CanvasTaskCard from './CanvasTaskCard.vue'
import { edgeOf } from './page/canvasEdges'
import CanvasEdges from './page/CanvasEdges.vue'
import CanvasToolbar from './page/CanvasToolbar.vue'
import CanvasZoomControls from './page/CanvasZoomControls.vue'
import { useCanvasAgents } from './page/useCanvasAgents'
import { useCanvasCamera } from './page/useCanvasCamera'
import { useCanvasPan } from './page/useCanvasPan'
import { useCanvasScene } from './page/useCanvasScene'
import { useCanvasWindowDrag } from './page/useCanvasWindowDrag'
import { useStopCanvasAgent } from './page/useStopCanvasAgent'
import SimulatedTerminalCard from './SimulatedTerminalCard.vue'
import { useTerminalCanvas } from './useTerminalCanvas'

const { t } = useI18n()
const projects = useProjects()
const backlog = useBacklog()
const canvas = useTerminalCanvas()
const viewport = ref<HTMLElement | null>(null)
const searchQuery = ref('')

const { agentsForTask } = useCanvasAgents()
const { stoppingAgents, stopCanvasAgent } = useStopCanvasAgent()
const scene = useCanvasScene(searchQuery, agentsForTask)
const camera = useCanvasCamera(viewport)
const drag = useCanvasWindowDrag({ scale: camera.camScale, occupiedRectsExcept: scene.occupiedRectsExcept })
const isInteracting = computed(() => pan.panning.value || drag.activeDrag.value !== null)
const pan = useCanvasPan(viewport, camera, () => isInteracting.value)

const { taskEntries, terminals, canvasSize } = scene
const { camX, camY, camScale, isOverview } = camera
const panning = pan.panning
const edges = computed(() => (canvas.showConnections ? terminals.value.map(edgeOf) : []))
const hasSearch = computed(() => searchQuery.value.trim().length > 0)

const subtitleText = computed(() => {
  const total = taskEntries.value.length
  const expanded = taskEntries.value.filter((entry) => entry.expanded).length
  return expanded > 0 ? t('liveCanvas.subtitleExpanded', { total, expanded }) : t('liveCanvas.subtitle', { total }, total)
})

function centerOnTask(taskId: string): void {
  const entry = taskEntries.value.find((candidate) => candidate.item.id === taskId)
  if (entry) camera.centerOn(entry.position)
}

function focusFirstSearchMatch(): void {
  const first = taskEntries.value[0]
  if (first) centerOnTask(first.item.id)
}

function organize(): void {
  canvas.resetLayout()
  camera.fit(scene.allRects.value)
}

watch(
  () => projects.selected?.id ?? null,
  (projectId) => {
    canvas.loadForProject(projectId)
    if (projectId !== null) void backlog.load(projectId)
  },
  { immediate: true },
)

watch(
  () => [canvas.pendingFocusTaskId, taskEntries.value.length],
  () => {
    const targetId = canvas.consumePendingFocus()
    if (targetId) centerOnTask(targetId)
  },
  { immediate: true },
)
</script>

<template>
  <main
    ref="viewport"
    class="relative min-h-0 min-w-0 flex-1 overflow-hidden bg-paper select-none"
    :class="[panning ? 'cursor-grabbing' : 'cursor-grab', isInteracting ? 'canvas-interacting' : '']"
    data-testid="live-canvas-page"
    @mousedown="pan.onMouseDown"
    @selectstart="pan.onSelectStart"
    @pointerdown="pan.onPointerDown"
    @pointermove="pan.onPointerMove"
    @pointerup="pan.onPointerUp"
    @pointercancel="pan.onPointerUp"
    @lostpointercapture="pan.onPointerUp"
    @wheel="pan.onWheel"
  >
    <div :class="DOT_GRID_CLASSES" aria-hidden="true" />

    <header class="pointer-events-none absolute top-5.5 left-6.5 z-15 select-none">
      <div class="w-fit max-w-full">
        <h1 class="text-section font-semibold tracking-tight text-ink">{{ t('liveCanvas.title') }}</h1>
        <UiHandLine class="h-1.5 w-full text-graphite" />
      </div>
      <p class="mt-1 text-small text-muted" data-testid="live-canvas-subtitle">{{ subtitleText }}</p>
    </header>

    <CanvasToolbar v-model:search="searchQuery" @focus-first-match="focusFirstSearchMatch" @organize="organize" />

    <div v-if="taskEntries.length === 0" class="relative z-1 flex h-full select-none items-center justify-center p-8">
      <UiEmpty
        :title="hasSearch ? t('liveCanvas.search.emptyTitle') : t('liveCanvas.emptyTitle')"
        :text="hasSearch ? t('liveCanvas.search.emptyText', { query: searchQuery.trim() }) : t('liveCanvas.emptyText')"
      />
    </div>

    <div
      v-else
      class="absolute top-0 left-0 origin-top-left"
      data-testid="live-canvas-world"
      :style="{ width: `${canvasSize.w}px`, height: `${canvasSize.h}px`, transform: `translate(${camX}px, ${camY}px) scale(${camScale})` }"
    >
      <CanvasEdges :edges="edges" />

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
        @drag-start="drag.startTaskDrag(entry.item.id, entry.position, $event)"
        @open-detail="backlog.open(entry.item.id)"
        @stop-agent="(agentId) => void stopCanvasAgent(entry.item.id, agentId)"
      />

      <SimulatedTerminalCard
        v-for="term in terminals"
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
        @drag-start="drag.startTerminalDrag(term.key, term.rect, $event)"
        @resize-start="drag.startTerminalResize(term.key, term.rect, $event)"
      />
    </div>

    <CanvasZoomControls :scale="camScale" @zoom="camera.zoomAt" @fit="camera.fit(scene.allRects.value)" />
  </main>
</template>

<style scoped>
.canvas-interacting,
.canvas-interacting * {
  user-select: none !important;
  -webkit-user-select: none !important;
}
</style>
