<script setup lang="ts">
import { computed } from 'vue'
import { FLOW_GEOMETRY, type FlowLayout } from '../flowGraph'
import { VIEW_COPY } from '../orchestrationLabels'
import { ARROW_WIDTH, ARROWHEAD_ID, arrowMarker, linePath, NODE_RADIUS } from './flowCanvasStyle'

// Estado vazio: cartão-guia abaixo do início, onde o primeiro agente vai entrar.
const ICON_RADIUS = 12
const ICON_ARM = 6
const ICON_DY = 30
const TITLE_DY = 62
const STEP_DYS = [86, 104] as const
const OUTLINE_WIDTH = 1.5

const props = defineProps<{ layout: FlowLayout; box: NonNullable<FlowLayout['emptyBox']> }>()

const steps = computed(() => [VIEW_COPY.emptyFlowStepOne, VIEW_COPY.emptyFlowStepTwo])
const radius = FLOW_GEOMETRY.endpointRadius
const x = computed(() => props.layout.start.x)
const iconY = computed(() => props.box.top + ICON_DY)
const intoBox = computed(() => linePath({ x: x.value, y: props.layout.start.y + radius }, { x: x.value, y: props.box.top }))
const outOfBox = computed(() =>
  linePath({ x: x.value, y: props.box.top + props.box.height }, { x: props.layout.end.x, y: props.layout.end.y - radius }),
)
const plusIcon = computed(
  () => `M ${x.value} ${iconY.value - ICON_ARM} V ${iconY.value + ICON_ARM} M ${x.value - ICON_ARM} ${iconY.value} H ${x.value + ICON_ARM}`,
)
</script>

<template>
  <g role="img" :aria-label="VIEW_COPY.emptyFlowTitle">
    <path :d="intoBox" fill="none" :stroke-width="ARROW_WIDTH" :marker-end="arrowMarker(ARROWHEAD_ID)" class="stroke-muted" />
    <path :d="outOfBox" fill="none" :stroke-width="ARROW_WIDTH" :marker-end="arrowMarker(ARROWHEAD_ID)" class="stroke-muted" />
    <rect :x="box.left" :y="box.top" :width="box.width" :height="box.height" :rx="NODE_RADIUS" class="fill-surface stroke-line" :stroke-width="OUTLINE_WIDTH" />
    <circle :cx="x" :cy="iconY" :r="ICON_RADIUS" fill="none" class="stroke-muted" :stroke-width="OUTLINE_WIDTH" />
    <path :d="plusIcon" fill="none" class="stroke-muted" :stroke-width="OUTLINE_WIDTH" stroke-linecap="round" />
    <text :x="x" :y="box.top + TITLE_DY" text-anchor="middle" class="fill-ink text-control font-semibold">
      {{ VIEW_COPY.emptyFlowTitle }}
    </text>
    <text v-for="(step, index) in steps" :key="index" :x="x" :y="box.top + STEP_DYS[index]" text-anchor="middle" class="fill-muted text-small">
      {{ index + 1 }}. {{ step }}
    </text>
  </g>
</template>
