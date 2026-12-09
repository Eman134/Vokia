<script setup lang="ts">
import { computed } from 'vue'
import { DEFAULT_JITTER, sketchEllipse } from '../../../ui/sketch/sketchPath'
import VokiaDecisionMascot from './VokiaDecisionMascot.vue'

const props = defineProps<{
  score: number
  hasScore: boolean
  thinking?: boolean
  size?: number
}>()

const RING_BOX = 32
const RING_CENTER = RING_BOX / 2
const RING_RADIUS = 13
const RING_STROKE = 2.5
const RING_OFFSET = RING_CENTER - RING_RADIUS
const RING_SEED = 5
const RING_PATH = sketchEllipse(RING_RADIUS * 2, RING_RADIUS * 2, RING_SEED, DEFAULT_JITTER)
const PATH_LENGTH = 100
const SEGMENT_COUNT = 4
const SEGMENT_ARC = 20
const SEGMENT_GAP = 5
const SEGMENT_STEP = SEGMENT_ARC + SEGMENT_GAP
const SEGMENT_TRACK_DASH = `${SEGMENT_ARC} ${SEGMENT_GAP}`
const SEGMENT_SINGLE_DASH = `${SEGMENT_ARC} ${PATH_LENGTH - SEGMENT_ARC}`
const SEGMENT_OFFSETS = Array.from({ length: SEGMENT_COUNT }, (_, i) => -i * SEGMENT_STEP)

const activeStrokeClass = computed(() => (props.score > 0 ? 'stroke-ok' : 'stroke-line'))
</script>

<template>
  <svg
    class="size-full shrink-0"
    :class="{ 'motion-safe:animate-pulse': thinking }"
    :viewBox="`0 0 ${RING_BOX} ${RING_BOX}`"
    fill="none"
    :stroke-width="RING_STROKE"
    aria-hidden="true"
  >
    <g :transform="`translate(${RING_OFFSET} ${RING_OFFSET})`">
      <path
        :d="RING_PATH"
        class="stroke-line"
        :pathLength="PATH_LENGTH"
        stroke-linecap="round"
        :stroke-dasharray="SEGMENT_TRACK_DASH"
      />
      <path
        v-for="(offset, index) in SEGMENT_OFFSETS"
        v-show="hasScore && index < score"
        :key="index"
        :d="RING_PATH"
        :class="activeStrokeClass"
        class="transition-colors duration-150 ease-out motion-reduce:transition-none"
        :pathLength="PATH_LENGTH"
        stroke-linecap="round"
        :stroke-dasharray="SEGMENT_SINGLE_DASH"
        :stroke-dashoffset="offset"
      />
    </g>
  </svg>
  <span
    class="pointer-events-none absolute inset-0 flex items-center justify-center"
    data-testid="vokia-decision-mascot"
    :data-score="score"
  >
    <VokiaDecisionMascot :score="score" :thinking="thinking" :size="size ?? 18" />
  </span>
</template>
