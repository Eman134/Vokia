<script setup lang="ts">
import UiButton from '../../../ui/UiButton.vue'
import { ZOOM_STEP } from '../flowGraph'
import { VIEW_COPY } from '../orchestrationLabels'
import type { FlowViewport } from './useFlowViewport'

defineProps<{ viewport: FlowViewport }>()

const ZOOM_IN_LABEL = '+'
const ZOOM_OUT_LABEL = '−'
</script>

<template>
  <div class="absolute right-2 top-2 z-10 flex gap-1">
    <UiButton variant="quiet" size="sm" :aria-label="VIEW_COPY.zoomIn" @press="viewport.zoomFromCentre(ZOOM_STEP)">{{ ZOOM_IN_LABEL }}</UiButton>
    <UiButton variant="quiet" size="sm" :aria-label="VIEW_COPY.zoomOut" @press="viewport.zoomFromCentre(1 / ZOOM_STEP)">{{ ZOOM_OUT_LABEL }}</UiButton>
    <UiButton variant="quiet" size="sm" :aria-label="VIEW_COPY.recenter" :title="VIEW_COPY.recenter" @press="viewport.recentre()">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
        <circle cx="12" cy="12" r="7" />
        <path d="M12 2v4M12 18v4M2 12h4M18 12h4" />
      </svg>
    </UiButton>
  </div>
</template>
