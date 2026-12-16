<script setup lang="ts">
import { VIEW_COPY } from '../orchestrationLabels'
import { ARROW_WIDTH, ASYNC_DASH, COMMUNICATION_DASH, ENDPOINT_ARROW_WIDTH } from './flowCanvasStyle'

const SAMPLE_WIDTH = 28
const SAMPLE_Y = 4

// Rótulo lido na renderização (getter do VIEW_COPY), para acompanhar a troca de idioma.
const SAMPLES = [
  { label: () => VIEW_COPY.lineSync, dash: undefined, ink: false },
  { label: () => VIEW_COPY.lineAsync, dash: ASYNC_DASH, ink: false },
  { label: () => VIEW_COPY.lineAuto, dash: undefined, ink: true },
  { label: () => VIEW_COPY.lineCommunication, dash: COMMUNICATION_DASH, ink: false },
] as const
</script>

<template>
  <ul :aria-label="VIEW_COPY.lineLegend" class="m-0 flex list-none flex-wrap gap-x-4 gap-y-1 px-1 text-tiny text-muted">
    <li v-for="(sample, index) in SAMPLES" :key="index" class="flex items-center gap-2">
      <svg :width="SAMPLE_WIDTH" height="8" aria-hidden="true">
        <line
          x1="0"
          :y1="SAMPLE_Y"
          :x2="SAMPLE_WIDTH"
          :y2="SAMPLE_Y"
          :stroke-dasharray="sample.dash"
          :stroke-width="sample.ink ? ENDPOINT_ARROW_WIDTH : ARROW_WIDTH"
          :class="sample.ink ? 'stroke-ink' : 'stroke-accent'"
        />
      </svg>
      {{ sample.label() }}
    </li>
  </ul>
</template>
