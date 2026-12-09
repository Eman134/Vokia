<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  DEFAULT_JITTER,
  sketchDiamond,
  sketchEllipse,
  sketchQuadratic,
  sketchRect,
} from '../../ui/sketch/sketchPath'
import type { ContextGraphEdge, ContextGraphNode, ContextGraphNodeKind } from './learningApi'

interface SimNode {
  node: ContextGraphNode
  x: number
  y: number
  vx: number
  vy: number
  degree: number
  radius: number
}

const NODE_COLOR: Record<ContextGraphNodeKind, string> = {
  decision: 'var(--color-mark-pink)',
  keyword: 'var(--color-mark-blue)',
  memory: 'var(--color-mark-green)',
  card: 'var(--color-mark-yellow)',
  file: 'var(--color-accent-soft)',
  artifact: 'var(--color-warn-soft)',
  cluster: 'var(--color-surface-2)',
}

const props = defineProps<{
  nodes: readonly ContextGraphNode[]
  edges: readonly ContextGraphEdge[]
  selectedNodeId: string | null
  staleNodeIds?: ReadonlySet<string>
}>()

const STALE_DASH = '4 3'

const emit = defineEmits<{
  'update:selectedNodeId': [id: string | null]
}>()

const hoveredNodeId = ref<string | null>(null)
const zoom = ref(1)
const panX = ref(0)
const panY = ref(0)
const isPanning = ref(false)
const panStart = ref({ x: 0, y: 0 })
const svgRef = ref<SVGSVGElement | null>(null)
const graphGroupRef = ref<SVGGElement | null>(null)
const draggingNodeId = ref<string | null>(null)
const dragOffset = ref({ x: 0, y: 0 })
const dragStartClient = ref({ x: 0, y: 0 })
const didDragNode = ref(false)
const draggedPositions = ref<Record<string, { x: number; y: number }>>({})

watch(
  () => props.nodes,
  () => {
    draggedPositions.value = {}
  },
)

function resetView(): void {
  zoom.value = 1
  panX.value = 0
  panY.value = 0
  draggedPositions.value = {}
}

function adjustZoom(delta: number): void {
  zoom.value = Math.min(2.4, Math.max(0.55, Number((zoom.value + delta).toFixed(2))))
}

function onWheel(e: WheelEvent): void {
  e.preventDefault()
  adjustZoom(e.deltaY < 0 ? 0.12 : -0.12)
}

function clientToGraphPoint(clientX: number, clientY: number): { x: number; y: number } | null {
  const svg = svgRef.value
  const group = graphGroupRef.value
  if (!svg || !group) return null
  const ctm = group.getScreenCTM()
  if (!ctm) return null
  const pt = svg.createSVGPoint()
  pt.x = clientX
  pt.y = clientY
  const transformed = pt.matrixTransform(ctm.inverse())
  return { x: transformed.x, y: transformed.y }
}

function startNodeDrag(e: PointerEvent, sim: SimNode): void {
  if (e.button !== 0) return
  const pt = clientToGraphPoint(e.clientX, e.clientY)
  if (!pt) return
  draggingNodeId.value = sim.node.id
  dragOffset.value = { x: sim.x - pt.x, y: sim.y - pt.y }
  dragStartClient.value = { x: e.clientX, y: e.clientY }
  didDragNode.value = false
}

function startPan(e: PointerEvent): void {
  if ((e.target as HTMLElement)?.closest('[data-graph-node]')) return
  isPanning.value = true
  panStart.value = { x: e.clientX - panX.value, y: e.clientY - panY.value }
}

function movePan(e: PointerEvent): void {
  if (draggingNodeId.value !== null) {
    const dx = e.clientX - dragStartClient.value.x
    const dy = e.clientY - dragStartClient.value.y
    if (!didDragNode.value && dx * dx + dy * dy > 16) {
      didDragNode.value = true
    }
    if (didDragNode.value) {
      const pt = clientToGraphPoint(e.clientX, e.clientY)
      if (pt) {
        draggedPositions.value = {
          ...draggedPositions.value,
          [draggingNodeId.value]: {
            x: pt.x + dragOffset.value.x,
            y: pt.y + dragOffset.value.y,
          },
        }
      }
    }
    return
  }
  if (!isPanning.value) return
  panX.value = e.clientX - panStart.value.x
  panY.value = e.clientY - panStart.value.y
}

function endPan(): void {
  draggingNodeId.value = null
  isPanning.value = false
}

function onNodeClick(id: string): void {
  if (didDragNode.value) {
    didDragNode.value = false
    return
  }
  emit('update:selectedNodeId', props.selectedNodeId === id ? null : id)
}

const simulatedNodes = computed<SimNode[]>(() => {
  const nodes = props.nodes
  const edges = props.edges
  if (nodes.length === 0) return []

  const degreeMap = new Map<string, number>()
  for (const edge of edges) {
    degreeMap.set(edge.source, (degreeMap.get(edge.source) ?? 0) + 1)
    degreeMap.set(edge.target, (degreeMap.get(edge.target) ?? 0) + 1)
  }

  const W = 800
  const H = 440
  const cx = W / 2
  const cy = H / 2
  const spread = Math.max(1, Math.sqrt(nodes.length / 10))
  const minX = cx - 330 * spread
  const maxX = cx + 330 * spread
  const minY = cy - 180 * spread
  const maxY = cy + 180 * spread

  const sim: SimNode[] = nodes.map((node, i) => {
    const angle = (2 * Math.PI * i) / Math.max(1, nodes.length)
    const ring =
      (node.kind === 'card'
        ? 105
        : node.kind === 'keyword'
          ? 160
          : node.kind === 'decision' || node.kind === 'memory'
            ? 195
            : 230) * Math.min(1.6, spread)
    const degree = degreeMap.get(node.id) ?? 0
    return {
      node,
      x: cx + Math.cos(angle) * ring,
      y: cy + Math.sin(angle) * ring * 0.78,
      vx: 0,
      vy: 0,
      degree,
      radius: Math.min(18, 8 + Math.sqrt(degree) * 3.5),
    }
  })

  const indexById = new Map(sim.map((s, idx) => [s.node.id, idx]))
  const iterations = 130

  for (let step = 0; step < iterations; step++) {
    const cooling = 1 - step / (iterations + 12)
    for (let i = 0; i < sim.length; i++) {
      for (let j = i + 1; j < sim.length; j++) {
        const a = sim[i]
        const b = sim[j]
        let dx = b.x - a.x
        let dy = b.y - a.y
        let distSq = dx * dx + dy * dy
        if (distSq < 1) {
          dx = 1
          dy = 1
          distSq = 2
        }
        const dist = Math.sqrt(distSq)
        const minSep = 125
        const sepBoost = dist < minSep ? (minSep - dist) * 0.3 : 0
        const force = (14500 / distSq + sepBoost) * cooling
        const fx = (dx / dist) * force
        const fy = (dy / dist) * force
        a.vx -= fx
        a.vy -= fy
        b.vx += fx
        b.vy += fy
      }
    }

    for (const edge of edges) {
      const ia = indexById.get(edge.source)
      const ib = indexById.get(edge.target)
      if (ia === undefined || ib === undefined) continue
      const a = sim[ia]
      const b = sim[ib]
      const dx = b.x - a.x
      const dy = b.y - a.y
      const dist = Math.max(1, Math.sqrt(dx * dx + dy * dy))
      const ideal = 155
      const force = (dist - ideal) * 0.045 * cooling
      const fx = (dx / dist) * force
      const fy = (dy / dist) * force
      a.vx += fx
      a.vy += fy
      b.vx -= fx
      b.vy -= fy
    }

    for (const s of sim) {
      s.vx += (cx - s.x) * 0.008 * cooling
      s.vy += (cy - s.y) * 0.008 * cooling
      s.x = Math.max(minX, Math.min(maxX, s.x + s.vx * 0.65))
      s.y = Math.max(minY, Math.min(maxY, s.y + s.vy * 0.65))
      s.vx *= 0.55
      s.vy *= 0.55
    }
  }

  // Hard collision-resolution pass considering both node circles and label bounding boxes
  const halfWidth = (s: SimNode) => {
    const labelLen = Math.min(26, s.node.label.length)
    return Math.max(s.radius + 14, (labelLen * 6.2 + 20) / 2)
  }
  const halfHeight = (s: SimNode) => s.radius + 20

  for (let pass = 0; pass < 40; pass++) {
    let moved = false
    for (let i = 0; i < sim.length; i++) {
      for (let j = i + 1; j < sim.length; j++) {
        const a = sim[i]
        const b = sim[j]
        let dx = b.x - a.x
        let dy = b.y - a.y
        if (dx === 0 && dy === 0) {
          dx = (i % 2 === 0 ? 1 : -1) * 0.5
          dy = (j % 2 === 0 ? 1 : -1) * 0.5
        }
        const overlapX = halfWidth(a) + halfWidth(b) - Math.abs(dx)
        const overlapY = halfHeight(a) + halfHeight(b) - Math.abs(dy)
        if (overlapX > 0 && overlapY > 0) {
          moved = true
          if (overlapX < overlapY) {
            const push = overlapX / 2 + 0.5
            const sign = dx >= 0 ? 1 : -1
            a.x -= sign * push
            b.x += sign * push
          } else {
            const push = overlapY / 2 + 0.5
            const sign = dy >= 0 ? 1 : -1
            a.y -= sign * push
            b.y += sign * push
          }
        }
      }
    }
    if (!moved) break
  }

  return sim
})

const displayedNodes = computed<SimNode[]>(() => {
  const overrides = draggedPositions.value
  if (Object.keys(overrides).length === 0) return simulatedNodes.value
  return simulatedNodes.value.map((s) => {
    const pos = overrides[s.node.id]
    return pos ? { ...s, x: pos.x, y: pos.y } : s
  })
})

const simMap = computed(() => new Map(displayedNodes.value.map((s) => [s.node.id, s])))

function hashSeed(id: string): number {
  let h = 2166136261
  for (let i = 0; i < id.length; i += 1) {
    h ^= id.charCodeAt(i)
    h = Math.imul(h, 16777619)
  }
  return h >>> 0
}

function nodeSketchPath(sim: SimNode): string {
  const d = sim.radius * 2
  const seed = hashSeed(sim.node.id)
  if (sim.node.kind === 'decision') return sketchDiamond(d + 4, d + 4, seed, DEFAULT_JITTER * 0.9)
  if (sim.node.kind === 'artifact') return sketchRect(d + 2, d + 2, seed, DEFAULT_JITTER * 0.85)
  return sketchEllipse(d + 3, d + 3, seed, DEFAULT_JITTER * 0.9)
}

function nodeSketchOffset(sim: SimNode): number {
  if (sim.node.kind === 'decision') return sim.radius + 2
  if (sim.node.kind === 'artifact') return sim.radius + 1
  return sim.radius + 1.5
}

const positionedEdges = computed(() => {
  const map = simMap.value
  const list: Array<{ edge: ContextGraphEdge; d: string }> = []
  for (const edge of props.edges) {
    const src = map.get(edge.source)
    const dst = map.get(edge.target)
    if (!src || !dst) continue
    const dx = dst.x - src.x
    const dy = dst.y - src.y
    const cx = (src.x + dst.x) / 2 - dy * 0.11
    const cy = (src.y + dst.y) / 2 + dx * 0.11
    list.push({
      edge,
      d: sketchQuadratic(
        { x: src.x, y: src.y },
        { x: cx, y: cy },
        { x: dst.x, y: dst.y },
        hashSeed(edge.id),
        DEFAULT_JITTER,
      ),
    })
  }
  return list
})

const focusNodeId = computed(() => hoveredNodeId.value ?? props.selectedNodeId)

function edgeStroke(kind: ContextGraphEdge['kind']): string {
  if (kind === 'conflict_risk') return 'var(--color-warn)'
  if (kind === 'touches_file' || kind === 'about_card' || kind === 'artifact_link') return 'var(--color-ok)'
  if (kind === 'has_keyword') return 'var(--color-accent)'
  if (kind === 'contradicts') return 'var(--color-danger)'
  return 'var(--color-graphite)'
}

function nodeStroke(id: string): string {
  if (props.selectedNodeId === id || hoveredNodeId.value === id) return 'var(--color-accent)'
  return props.staleNodeIds?.has(id) ? 'var(--color-warn)' : 'var(--color-ink)'
}

function edgeOpacity(edge: ContextGraphEdge): number {
  const focus = focusNodeId.value
  if (!focus) return 0.65
  return edge.source === focus || edge.target === focus ? 1 : 0.16
}
</script>

<template>
  <div
    class="relative isolate z-0 h-[340px] w-full overflow-hidden select-none"
    style="background-color: light-dark(#fcf6e3, #17171c);"
    :class="isPanning ? 'cursor-grabbing' : 'cursor-grab'"
    @wheel="onWheel"
    @pointerdown="startPan"
    @pointermove="movePan"
    @pointerup="endPan"
    @pointerleave="endPan"
  >
    <div class="absolute bottom-3 left-3 z-[1] flex items-center gap-1 rounded-md border border-line bg-surface p-1 text-tiny text-ink shadow-paper">
      <button type="button" class="cursor-pointer rounded-sm px-2 py-0.5 hover:bg-hover" title="Diminuir zoom" @click="adjustZoom(-0.15)">−</button>
      <span class="px-1 tabular-nums text-muted">{{ Math.round(zoom * 100) }}%</span>
      <button type="button" class="cursor-pointer rounded-sm px-2 py-0.5 hover:bg-hover" title="Aumentar zoom" @click="adjustZoom(0.15)">+</button>
      <button type="button" class="cursor-pointer rounded-sm px-2 py-0.5 text-muted hover:bg-hover hover:text-ink" @click="resetView()">Reset</button>
    </div>

    <svg
      ref="svgRef"
      viewBox="0 0 800 440"
      class="h-full w-full"
      preserveAspectRatio="xMidYMid meet"
    >
      <g ref="graphGroupRef" :transform="`translate(${400 + panX}, ${220 + panY}) scale(${zoom}) translate(-400, -220)`">
        <path
          v-for="item in positionedEdges"
          :key="item.edge.id"
          :d="item.d"
          :stroke="edgeStroke(item.edge.kind)"
          :stroke-width="focusNodeId && (item.edge.source === focusNodeId || item.edge.target === focusNodeId) ? 2.1 : 1.4"
          :stroke-dasharray="item.edge.kind === 'conflict_risk' ? '5 4' : item.edge.kind === 'superseded_by' ? '2 4' : undefined"
          :stroke-opacity="edgeOpacity(item.edge)"
          stroke-linecap="round"
          fill="none"
        />

        <g
          v-for="sim in displayedNodes"
          :key="sim.node.id"
          data-graph-node
          :class="draggingNodeId === sim.node.id ? 'cursor-grabbing' : 'cursor-grab'"
          @pointerdown.stop="startNodeDrag($event, sim)"
          @mouseenter="hoveredNodeId = sim.node.id"
          @mouseleave="hoveredNodeId = null"
          @click.stop="onNodeClick(sim.node.id)"
        >
          <g :transform="`translate(${sim.x - nodeSketchOffset(sim) + 1.5}, ${sim.y - nodeSketchOffset(sim) + 2})`">
            <path :d="nodeSketchPath(sim)" :fill="NODE_COLOR[sim.node.kind]" fill-opacity="0.92" />
          </g>
          <g :transform="`translate(${sim.x - nodeSketchOffset(sim)}, ${sim.y - nodeSketchOffset(sim)})`">
            <path
              :d="nodeSketchPath(sim)"
              fill="none"
              :stroke="nodeStroke(sim.node.id)"
              :stroke-dasharray="staleNodeIds?.has(sim.node.id) ? STALE_DASH : undefined"
              :stroke-width="selectedNodeId === sim.node.id ? 2.1 : 1.45"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </g>
          <text
            :x="sim.x"
            :y="sim.y + sim.radius + 17"
            text-anchor="middle"
            fill="var(--color-ink)"
            font-size="11"
            font-weight="600"
            class="pointer-events-none select-none"
            style="paint-order: stroke; stroke: light-dark(#fcf6e3, #17171c); stroke-width: 4.5px; stroke-linejoin: round;"
          >
            {{ sim.node.label.length > 22 ? `${sim.node.label.slice(0, 21)}…` : sim.node.label }}
          </text>
        </g>
      </g>
    </svg>
  </div>
</template>
