<script setup lang="ts">
import { computed, ref } from 'vue'
import { DOT_GRID_CLASSES } from '../../ui/dotGrid'
import type { Agent } from '../team/events'
import {
  AGENT_HALF,
  agentAt,
  CANVAS_AREA,
  canvasLayout,
  GATEWAY_HALF,
  type CompletedFlow,
  type FlowEndpoints,
  type FlowPoint,
  type HalfSize,
} from './flowGraph'
import { arrowMarker, ARROW_WIDTH, ARROWHEAD_ID } from './flowDiagram/flowCanvasStyle'
import type { EndpointWhich, FlowDiagramEmit } from './flowDiagram/flowDiagramEvents'
import { buildLines, type FlowLine, type ToolbarKey } from './flowDiagram/flowLines'
import FlowAgentNode from './flowDiagram/FlowAgentNode.vue'
import FlowArrowMarkers from './flowDiagram/FlowArrowMarkers.vue'
import FlowEmptyGuide from './flowDiagram/FlowEmptyGuide.vue'
import FlowEndpointNode from './flowDiagram/FlowEndpointNode.vue'
import FlowGatewayNode from './flowDiagram/FlowGatewayNode.vue'
import FlowLegend from './flowDiagram/FlowLegend.vue'
import FlowLinesLayer from './flowDiagram/FlowLinesLayer.vue'
import FlowZoomControls from './flowDiagram/FlowZoomControls.vue'
import { useCanvasGestures } from './flowDiagram/useCanvasGestures'
import { useFlowViewport } from './flowDiagram/useFlowViewport'
import { useHoverLinger } from './flowDiagram/useHoverLinger'
import { useLinkDrag } from './flowDiagram/useLinkDrag'
import { VIEW_COPY } from './orchestrationLabels'
import { FLOW_END, FLOW_START } from './orchestrationTypes'
import type { DraftGateway, FlowNodeConfig } from './useFlowDraft'

const PREVIEW_DASH = '6 5'
const MARQUEE_DASH = '4 3'
const MARQUEE_OPACITY = 0.12

const props = defineProps<{
  agents: Agent[]
  gateways: readonly DraftGateway[]
  positions: ReadonlyMap<Agent, FlowPoint>
  endpoints: FlowEndpoints
  links: CompletedFlow
  curves: ReadonlyMap<string, number>
  selectedAgent: Agent | null
  groupSelected: readonly Agent[]
  selectedLine: string | null
  configOf: (agent: Agent) => FlowNodeConfig
  // Início, fim, agentes e gateways com problema de validação: ficam no token de erro e mostram a mensagem ao passar o mouse.
  problems: ReadonlyMap<string, readonly string[]>
}>()
const emit = defineEmits<FlowDiagramEmit>()

const svgRef = ref<SVGSVGElement | null>(null)
const containerRef = ref<HTMLDivElement | null>(null)
const hoveredEndpoint = ref<EndpointWhich | null>(null)

const layout = computed(() => canvasLayout(props.agents, props.positions, props.endpoints))
const placementOf = computed(() => new Map(layout.value.nodes.map((node) => [node.agent, node])))
const gatewayNodes = computed(() =>
  props.gateways.map((gateway) => ({ ...gateway, ...(props.positions.get(gateway.id) ?? { x: CANVAS_AREA / 2, y: CANVAS_AREA / 2 }) })),
)
const gatewayById = computed(() => new Map(gatewayNodes.value.map((gateway) => [gateway.id, gateway])))

// Centro e meia medida de qualquer nó do desenho: agente (cartão) ou gateway (losango).
const nodeCenter = (id: string): FlowPoint | undefined => placementOf.value.get(id) ?? gatewayById.value.get(id)
const halfOf = (id: string): HalfSize => (gatewayById.value.has(id) ? GATEWAY_HALF : AGENT_HALF)

function nodeAt(point: FlowPoint): string | null {
  const agent = agentAt(layout.value.nodes, point)
  if (agent !== null) return agent
  const hit = gatewayNodes.value.find(
    (gateway) => Math.abs(point.x - gateway.x) <= GATEWAY_HALF.width && Math.abs(point.y - gateway.y) <= GATEWAY_HALF.height,
  )
  return hit?.id ?? null
}

const lines = computed(() =>
  buildLines({
    links: props.links,
    curves: props.curves,
    start: layout.value.start,
    end: layout.value.end,
    leaderCenter: props.links.startAgent ? placementOf.value.get(props.links.startAgent) : undefined,
    nodeCenter,
    halfOf,
  }),
)

// O watch do viewport só dispara depois do setup, quando `gestures` já existe.
const viewport = useFlowViewport({ svg: svgRef, container: containerRef, layout, isGestureActive: () => gestures.isActive() })
const gestures = useCanvasGestures(
  { viewport, layout, positions: () => props.positions, groupSelected: () => props.groupSelected },
  emit,
)
const link = useLinkDrag(
  {
    canvasPoint: viewport.canvasPoint,
    nodeAt,
    nodeCenter,
    halfOf,
    isGateway: (id) => gatewayById.value.has(id),
    start: () => layout.value.start,
    end: () => layout.value.end,
  },
  emit,
)
const hover = useHoverLinger()

const marqueeBox = computed(() => {
  const rect = gestures.marqueeRect.value
  if (!rect) return null
  return {
    x: Math.min(rect.from.x, rect.to.x),
    y: Math.min(rect.from.y, rect.to.y),
    width: Math.abs(rect.to.x - rect.from.x),
    height: Math.abs(rect.to.y - rect.from.y),
  }
})

const isHighlighted = (id: string) => props.selectedAgent === id || props.groupSelected.includes(id)
// Bolinhas de conexão só aparecem com o mouse sobre o nó ou depois de clicar nele; durante a ligação, as do nó de origem ficam.
const showPorts = (id: string) => hover.hovered.value === id || isHighlighted(id) || link.isFrom(id)

function onEndpointHover(which: EndpointWhich, inside: boolean): void {
  if (inside) hoveredEndpoint.value = which
  else if (hoveredEndpoint.value === which) hoveredEndpoint.value = null
}

function onNodeHover(id: string, inside: boolean): void {
  if (inside) hover.enter(id)
  else hover.leave(id)
}

function onToolbar(line: FlowLine, key: ToolbarKey): void {
  if (key !== 'remove') {
    if (line.edge) emit('setKind', line.edge, key)
  } else if (line.edge) {
    emit('unlink', line.edge)
  } else {
    emit('removeLine', line.key)
  }
}

defineExpose({ toCanvasPoint: viewport.canvasPoint })
</script>

<template>
  <div data-flow-canvas class="flex min-h-0 w-full flex-col gap-2">
    <div ref="containerRef" class="relative min-h-0 w-full flex-1">
      <div aria-hidden="true" :class="DOT_GRID_CLASSES" />
      <FlowZoomControls :viewport="viewport" />
      <svg
        ref="svgRef"
        :viewBox="viewport.viewBox.value"
        role="group"
        :aria-label="VIEW_COPY.flowTitle"
        class="absolute inset-0 h-full w-full touch-none select-none"
        @wheel="viewport.onWheel"
      >
        <FlowArrowMarkers />
        <rect :x="0" :y="0" :width="CANVAS_AREA" :height="CANVAS_AREA" fill="transparent" class="cursor-default" @pointerdown="gestures.onBackgroundDown" />

        <FlowEndpointNode
          which="start"
          :center="layout.start"
          :problems="problems.get(FLOW_START)"
          :hovered="hoveredEndpoint === 'start'"
          :show-port="hoveredEndpoint === 'start' || link.isFrom(FLOW_START)"
          @grab="gestures.startEndpointDrag('start', $event)"
          @hover="onEndpointHover('start', $event)"
          @start-link="link.startFromStart"
        />
        <FlowEndpointNode
          which="end"
          :center="layout.end"
          :problems="problems.get(FLOW_END)"
          :hovered="hoveredEndpoint === 'end'"
          :show-port="false"
          @grab="gestures.startEndpointDrag('end', $event)"
          @hover="onEndpointHover('end', $event)"
        />
        <FlowEmptyGuide v-if="layout.emptyBox" :layout="layout" :box="layout.emptyBox" />

        <FlowLinesLayer
          :lines="lines"
          :selected-line="selectedLine"
          @select-line="emit('selectLine', $event)"
          @bend-start="gestures.startCurveDrag"
          @toolbar="onToolbar"
        />
        <path
          v-if="link.drag.value"
          :d="link.previewPath.value"
          fill="none"
          :stroke-width="ARROW_WIDTH"
          :stroke-dasharray="PREVIEW_DASH"
          :marker-end="arrowMarker(ARROWHEAD_ID)"
          class="stroke-accent"
          pointer-events="none"
        />
        <rect
          v-if="marqueeBox"
          v-bind="marqueeBox"
          :fill-opacity="MARQUEE_OPACITY"
          :stroke-dasharray="MARQUEE_DASH"
          class="fill-accent stroke-accent"
          pointer-events="none"
        />

        <FlowAgentNode
          v-for="node in layout.nodes"
          :key="node.agent"
          :node="node"
          :config="configOf(node.agent)"
          :problems="problems.get(node.agent)"
          :highlighted="isHighlighted(node.agent)"
          :leader="links.startAgent === node.agent"
          :show-ports="showPorts(node.agent)"
          @grab="gestures.startNodeDrag(node.agent, $event)"
          @hover="onNodeHover(node.agent, $event)"
          @select="emit('select', node.agent, false)"
          @start-link="(side, event) => link.startFromNode(node.agent, side, event)"
        />
        <FlowGatewayNode
          v-for="gateway in gatewayNodes"
          :key="gateway.id"
          :gateway="gateway"
          :problems="problems.get(gateway.id)"
          :highlighted="isHighlighted(gateway.id)"
          :show-ports="showPorts(gateway.id)"
          @grab="gestures.startNodeDrag(gateway.id, $event)"
          @hover="onNodeHover(gateway.id, $event)"
          @select="emit('select', gateway.id, false)"
          @start-link="(side, event) => link.startFromNode(gateway.id, side, event)"
        />
      </svg>
    </div>
    <FlowLegend />
  </div>
</template>
