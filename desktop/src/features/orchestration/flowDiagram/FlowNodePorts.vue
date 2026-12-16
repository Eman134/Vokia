<script setup lang="ts">
import { AGENT_HALF, PORT_SIDES, portAt, type FlowPoint, type HalfSize, type PortSide } from '../flowGraph'
import { PORT_CLASSES, PORT_RADIUS, PORT_STROKE_WIDTH } from './flowCanvasStyle'

withDefaults(defineProps<{ center: FlowPoint; half?: HalfSize }>(), { half: () => AGENT_HALF })
const emit = defineEmits<{ startLink: [side: PortSide, event: PointerEvent] }>()
</script>

<template>
  <circle
    v-for="side in PORT_SIDES"
    :key="side"
    :cx="portAt(center, side, half).x"
    :cy="portAt(center, side, half).y"
    :r="PORT_RADIUS"
    :stroke-width="PORT_STROKE_WIDTH"
    :class="PORT_CLASSES"
    @pointerdown="emit('startLink', side, $event)"
  />
</template>
