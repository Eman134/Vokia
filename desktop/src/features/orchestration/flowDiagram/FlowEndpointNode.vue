<script setup lang="ts">
import { computed } from 'vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { DEFAULT_RECIPIENT } from '../../team/agents'
import { FLOW_GEOMETRY, type FlowPoint } from '../flowGraph'
import { VIEW_COPY } from '../orchestrationLabels'
import { PORT_CLASSES, PORT_RADIUS, PORT_STROKE_WIDTH } from './flowCanvasStyle'
import type { EndpointWhich } from './flowDiagramEvents'

const END_INNER_RADIUS = 5
const END_RING_WIDTH = 2
const EMBER_ICON_SIZE = 20
const EMBER_ICON_GAP = 2
const LABEL_GAP = 6
const LABEL_BASELINE = 4
const PROBLEM_SEPARATOR = ' — '

// O início é um disco cheio com a bolinha que liga o líder; o fim é um anel com miolo. Os dois mostram a brasa ao lado.
const props = defineProps<{
  which: EndpointWhich
  center: FlowPoint
  problems: readonly string[] | undefined
  hovered: boolean
  showPort: boolean
}>()
const emit = defineEmits<{ grab: [event: PointerEvent]; hover: [inside: boolean]; startLink: [event: PointerEvent] }>()

const radius = FLOW_GEOMETRY.endpointRadius
const label = computed(() => (props.which === 'start' ? VIEW_COPY.flowStart : VIEW_COPY.flowEnd))
const hasProblem = computed(() => (props.problems?.length ?? 0) > 0)
const title = computed(() => [label.value, ...(props.problems ?? [])].join(PROBLEM_SEPARATOR))
</script>

<template>
  <g
    role="img"
    :aria-label="label"
    class="cursor-grab"
    @pointerdown="emit('grab', $event)"
    @pointerenter="emit('hover', true)"
    @pointerleave="emit('hover', false)"
  >
    <title>{{ title }}</title>
    <template v-if="which === 'start'">
      <circle :cx="center.x" :cy="center.y" :r="radius" :class="hasProblem ? 'fill-danger' : 'fill-ink'" />
      <circle
        v-if="showPort"
        :cx="center.x"
        :cy="center.y + radius + PORT_RADIUS"
        :r="PORT_RADIUS"
        :stroke-width="PORT_STROKE_WIDTH"
        :class="PORT_CLASSES"
        @pointerdown="emit('startLink', $event)"
      />
    </template>
    <template v-else>
      <circle
        :cx="center.x"
        :cy="center.y"
        :r="radius"
        :class="hasProblem ? 'fill-danger/10 stroke-danger' : 'fill-surface stroke-ink'"
        :stroke-width="END_RING_WIDTH"
      />
      <circle :cx="center.x" :cy="center.y" :r="END_INNER_RADIUS" :class="hasProblem ? 'fill-danger' : 'fill-ink'" />
    </template>
    <foreignObject :x="center.x + radius + EMBER_ICON_GAP" :y="center.y - EMBER_ICON_SIZE / 2" :width="EMBER_ICON_SIZE" :height="EMBER_ICON_SIZE">
      <AgentPortrait :who="DEFAULT_RECIPIENT" :size="EMBER_ICON_SIZE" />
    </foreignObject>
    <text
      v-if="hovered"
      :x="center.x - radius - LABEL_GAP"
      :y="center.y + LABEL_BASELINE"
      text-anchor="end"
      class="fill-ink text-small pointer-events-none"
    >
      {{ label }}
    </text>
  </g>
</template>
