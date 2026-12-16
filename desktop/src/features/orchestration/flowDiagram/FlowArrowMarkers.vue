<script setup lang="ts">
import { ARROWHEAD_ID, ARROWHEAD_INK_ID } from './flowCanvasStyle'

const MARKERS = [
  { id: ARROWHEAD_ID, fill: 'fill-accent' },
  { id: ARROWHEAD_INK_ID, fill: 'fill-ink' },
] as const
</script>

<template>
  <defs>
    <marker
      v-for="marker in MARKERS"
      :id="marker.id"
      :key="marker.id"
      viewBox="0 0 10 10"
      refX="9"
      refY="5"
      markerWidth="7"
      markerHeight="7"
      orient="auto-start-reverse"
    >
      <path d="M0 0 L10 5 L0 10 z" :class="marker.fill" />
    </marker>
  </defs>
</template>
