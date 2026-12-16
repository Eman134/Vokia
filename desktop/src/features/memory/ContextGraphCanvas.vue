<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { MODAL_GRAPH_LAYOUT, truncatedLabel, type GraphLayout } from './graph/graphLayout'
import { simulateGraph } from './graph/graphSimulation'
import { edgeSketchPath, nodeSketchOffset, nodeSketchPath } from './graph/graphSketch'
import { edgeDash, edgeStroke, nodeColor, STALE_DASH } from './graph/graphStyle'
import { BUTTON_ZOOM_STEP, useGraphViewport } from './graph/useGraphViewport'
import type { ContextGraphEdge, ContextGraphNode } from './learningApi'

const EDGE_IDLE_OPACITY = 0.65
const EDGE_FOCUSED_OPACITY = 1
const EDGE_MATCHED_OPACITY = 0.95
const EDGE_FADED_OPACITY = 0.14
const NODE_FADED_OPACITY = 0.24
const STROKE_WIDTH = 1.4
const STROKE_WIDTH_FOCUSED = 2.1
const OUTLINE_WIDTH = 1.45
// O preenchimento sai um pouco do traço, como marca-texto ao lado do contorno a lápis.
const FILL_SHIFT = { x: 1.5, y: 2 }
const LABEL_GAP = 17
const PERCENT = 100
const ZOOM_BUTTON_CLASSES = 'cursor-pointer rounded-sm px-2 py-0.5 hover:bg-hover'

const props = withDefaults(
  defineProps<{
    nodes: readonly ContextGraphNode[]
    edges: readonly ContextGraphEdge[]
    selectedNodeId: string | null
    staleNodeIds?: ReadonlySet<string>
    layout?: GraphLayout
    // Com filtros de busca ativos, os nós que casam; null quando não há filtro.
    matchedIds?: ReadonlySet<string> | null
    dimUnfocused?: boolean
  }>(),
  { staleNodeIds: undefined, layout: () => MODAL_GRAPH_LAYOUT, matchedIds: null, dimUnfocused: false },
)
const emit = defineEmits<{ 'update:selectedNodeId': [id: string | null] }>()

const { t } = useI18n()
const svg = ref<SVGSVGElement | null>(null)
const group = ref<SVGGElement | null>(null)
const hoveredNodeId = ref<string | null>(null)
const viewport = useGraphViewport(svg, group)
const { zoom, panX, panY, isPanning, draggingNodeId } = viewport

const simulated = computed(() => simulateGraph(props.nodes, props.edges, props.layout))
const displayedNodes = computed(() => viewport.placed(simulated.value))
const positionedEdges = computed(() => {
  const byId = new Map(displayedNodes.value.map((sim) => [sim.node.id, sim]))
  return props.edges.flatMap((edge) => {
    const from = byId.get(edge.source)
    const to = byId.get(edge.target)
    return from && to ? [{ edge, d: edgeSketchPath(edge, from, to) }] : []
  })
})

const focusNodeId = computed(() => hoveredNodeId.value ?? props.selectedNodeId)
const touchesFocus = (edge: ContextGraphEdge) => edge.source === focusNodeId.value || edge.target === focusNodeId.value
const highlightedIds = computed<ReadonlySet<string> | null>(() => {
  const focus = focusNodeId.value
  if (!focus) return props.matchedIds
  const ids = new Set([focus])
  for (const edge of props.edges) {
    if (edge.source === focus) ids.add(edge.target)
    if (edge.target === focus) ids.add(edge.source)
  }
  return ids
})
const center = computed(() => ({ x: props.layout.width / 2, y: props.layout.height / 2 }))
const groupTransform = computed(() => `translate(${center.value.x + panX.value}, ${center.value.y + panY.value}) scale(${zoom.value}) translate(${-center.value.x}, ${-center.value.y})`)

function edgeOpacity(edge: ContextGraphEdge): number {
  if (focusNodeId.value) return touchesFocus(edge) ? EDGE_FOCUSED_OPACITY : EDGE_FADED_OPACITY
  const matched = props.matchedIds
  if (!matched) return EDGE_IDLE_OPACITY
  return matched.has(edge.source) || matched.has(edge.target) ? EDGE_MATCHED_OPACITY : EDGE_FADED_OPACITY
}

function nodeOpacity(id: string): number {
  const highlighted = highlightedIds.value
  return !props.dimUnfocused || !highlighted || highlighted.has(id) ? 1 : NODE_FADED_OPACITY
}

function nodeStroke(id: string): string {
  if (props.selectedNodeId === id || hoveredNodeId.value === id) return 'var(--color-accent)'
  return props.staleNodeIds?.has(id) ? 'var(--color-warn)' : 'var(--color-ink)'
}

function onNodeClick(id: string): void {
  if (viewport.consumeNodeDrag()) return
  emit('update:selectedNodeId', props.selectedNodeId === id ? null : id)
}

watch(
  () => props.nodes,
  () => (viewport.draggedPositions.value = {}),
)

defineExpose({ resetView: viewport.resetView })
</script>

<template>
  <div
    class="relative isolate z-0 overflow-hidden bg-graph-paper select-none"
    :class="isPanning ? 'cursor-grabbing' : 'cursor-grab'"
    data-testid="context-graph-canvas"
    @wheel="viewport.onWheel"
    @pointerdown="viewport.startPan"
    @pointermove="viewport.onPointerMove"
    @pointerup="viewport.endGesture"
    @pointerleave="viewport.endGesture"
  >
    <slot name="overlay" />

    <div class="absolute bottom-3 left-3 z-[1] flex items-center gap-1 rounded-md border border-line bg-surface p-1 text-tiny text-ink shadow-paper">
      <button type="button" :class="ZOOM_BUTTON_CLASSES" :title="t('memory.graphPanel.zoomOut')" data-testid="context-graph-zoom-out" @click="viewport.adjustZoom(-BUTTON_ZOOM_STEP)">−</button>
      <span class="px-1 tabular-nums text-muted" data-testid="context-graph-zoom-level">{{ Math.round(zoom * PERCENT) }}%</span>
      <button type="button" :class="ZOOM_BUTTON_CLASSES" :title="t('memory.graphPanel.zoomIn')" data-testid="context-graph-zoom-in" @click="viewport.adjustZoom(BUTTON_ZOOM_STEP)">+</button>
      <button type="button" :class="[ZOOM_BUTTON_CLASSES, 'text-muted hover:text-ink']" data-testid="context-graph-reset" @click="viewport.resetView()">{{ t('memory.graphPanel.resetZoom') }}</button>
    </div>

    <svg ref="svg" :viewBox="`0 0 ${layout.width} ${layout.height}`" class="h-full w-full" preserveAspectRatio="xMidYMid meet">
      <g ref="group" :transform="groupTransform">
        <path
          v-for="item in positionedEdges"
          :key="item.edge.id"
          :d="item.d"
          :stroke="edgeStroke(item.edge.kind)"
          :stroke-width="focusNodeId && touchesFocus(item.edge) ? STROKE_WIDTH_FOCUSED : STROKE_WIDTH"
          :stroke-dasharray="edgeDash(item.edge.kind)"
          :stroke-opacity="edgeOpacity(item.edge)"
          stroke-linecap="round"
          fill="none"
        />

        <g
          v-for="sim in displayedNodes"
          :key="sim.node.id"
          data-graph-node
          :data-graph-node-id="sim.node.id"
          :class="draggingNodeId === sim.node.id ? 'cursor-grabbing' : 'cursor-grab'"
          class="transition-opacity duration-150"
          :style="{ opacity: nodeOpacity(sim.node.id) }"
          @pointerdown.stop="viewport.startNodeDrag($event, sim)"
          @mouseenter="hoveredNodeId = sim.node.id"
          @mouseleave="hoveredNodeId = null"
          @click.stop="onNodeClick(sim.node.id)"
        >
          <g :transform="`translate(${sim.x - nodeSketchOffset(sim) + FILL_SHIFT.x}, ${sim.y - nodeSketchOffset(sim) + FILL_SHIFT.y})`">
            <path :d="nodeSketchPath(sim)" :fill="nodeColor(sim.node)" fill-opacity="0.92" />
          </g>
          <g :transform="`translate(${sim.x - nodeSketchOffset(sim)}, ${sim.y - nodeSketchOffset(sim)})`">
            <path
              :d="nodeSketchPath(sim)"
              fill="none"
              :stroke="nodeStroke(sim.node.id)"
              :stroke-dasharray="staleNodeIds?.has(sim.node.id) ? STALE_DASH : undefined"
              :stroke-width="selectedNodeId === sim.node.id ? STROKE_WIDTH_FOCUSED : OUTLINE_WIDTH"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </g>
          <text
            :x="sim.x"
            :y="sim.y + sim.radius + LABEL_GAP"
            text-anchor="middle"
            fill="var(--color-ink)"
            :font-size="layout.fontSize"
            font-weight="600"
            class="pointer-events-none select-none"
            style="paint-order: stroke; stroke: var(--color-graph-paper); stroke-width: 4.5px; stroke-linejoin: round"
          >
            {{ truncatedLabel(sim.node.label, layout) }}
          </text>
        </g>
      </g>
    </svg>
  </div>
</template>
