<script setup lang="ts">
import { computed } from 'vue'
import { GATEWAY_HALF, type FlowPoint, type PortSide } from '../flowGraph'
import { gatewayLabel } from '../gatewayLabels'
import type { DraftGateway } from '../useFlowDraft'
import {
  NODE_GROUP_CLASSES,
  NODE_SELECTED_WIDTH,
  NODE_STROKE_WIDTH,
  nodeFillClass,
  nodeStrokeClass,
} from './flowCanvasStyle'
import FlowNodePorts from './FlowNodePorts.vue'
import { gatewaySketch } from './nodeSketch'

const ICON_ARM = 7
const ICON_STROKE_WIDTH = 2
const PROBLEM_SEPARATOR = ' — '

const props = defineProps<{
  gateway: DraftGateway & FlowPoint
  problems: readonly string[] | undefined
  highlighted: boolean
  showPorts: boolean
}>()
const emit = defineEmits<{
  grab: [event: PointerEvent]
  hover: [inside: boolean]
  select: []
  startLink: [side: PortSide, event: PointerEvent]
}>()

const hasProblem = computed(() => (props.problems?.length ?? 0) > 0)
const isParallel = computed(() => props.gateway.kind === 'paralelo')
const diamond = computed(() => {
  const { x, y } = props.gateway
  const { width, height } = GATEWAY_HALF
  return `${x},${y - height} ${x + width},${y} ${x},${y + height} ${x - width},${y}`
})
// Paralelo leva um "+", exclusivo um "×" (braços encurtados em 1 para caber no losango).
const icon = computed(() => {
  const { x, y } = props.gateway
  if (isParallel.value) return `M ${x - ICON_ARM} ${y} H ${x + ICON_ARM} M ${x} ${y - ICON_ARM} V ${y + ICON_ARM}`
  const arm = ICON_ARM - 1
  return `M ${x - arm} ${y - arm} L ${x + arm} ${y + arm} M ${x + arm} ${y - arm} L ${x - arm} ${y + arm}`
})
</script>

<template>
  <g
    role="button"
    tabindex="0"
    :aria-label="gatewayLabel(gateway.kind)"
    :class="NODE_GROUP_CLASSES"
    @pointerdown="emit('grab', $event)"
    @pointerenter="emit('hover', true)"
    @pointerleave="emit('hover', false)"
    @keydown.enter.prevent="emit('select')"
    @keydown.space.prevent="emit('select')"
  >
    <title v-if="hasProblem">{{ problems?.join(PROBLEM_SEPARATOR) }}</title>
    <polygon :points="diamond" :class="nodeFillClass(hasProblem, highlighted)" />
    <path
      :d="gatewaySketch(gateway.id)"
      :transform="`translate(${gateway.x - GATEWAY_HALF.width} ${gateway.y - GATEWAY_HALF.height})`"
      fill="none"
      stroke-linecap="round"
      :stroke-width="highlighted ? NODE_SELECTED_WIDTH : NODE_STROKE_WIDTH"
      :class="nodeStrokeClass(hasProblem, highlighted)"
      pointer-events="none"
    />
    <path :d="icon" fill="none" class="stroke-ink" :stroke-width="ICON_STROKE_WIDTH" stroke-linecap="round" pointer-events="none" />
    <FlowNodePorts v-if="showPorts" :center="gateway" :half="GATEWAY_HALF" @start-link="(side, event) => emit('startLink', side, event)" />
  </g>
</template>
