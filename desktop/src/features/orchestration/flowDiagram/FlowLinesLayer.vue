<script setup lang="ts">
import { computed } from 'vue'
import { VIEW_COPY } from '../orchestrationLabels'
import {
  ARROW_WIDTH,
  ARROWHEAD_ID,
  ARROWHEAD_INK_ID,
  arrowMarker,
  ENDPOINT_ARROW_WIDTH,
} from './flowCanvasStyle'
import { lineToolbar, type FlowLine, type ToolbarKey } from './flowLines'

const ARROW_SELECTED_WIDTH = 2.5
const ARROW_HIT_WIDTH = 14
const COMMUNICATION_LABEL_DY = -6
const HANDLE_RADIUS = 6
const HANDLE_STROKE_WIDTH = 1.5
const TOOLBAR_HEIGHT = 24
const TOOLBAR_TEXT_BASELINE = 4

const props = defineProps<{ lines: FlowLine[]; selectedLine: string | null }>()
const emit = defineEmits<{
  selectLine: [key: string]
  bendStart: [line: FlowLine, event: PointerEvent]
  toolbar: [line: FlowLine, key: ToolbarKey]
}>()

const selected = computed(() => props.lines.find((line) => line.key === props.selectedLine) ?? null)
const toolbar = computed(() => (selected.value ? lineToolbar(selected.value) : null))

function toolbarLabel(key: ToolbarKey): string {
  if (key === 'sync') return VIEW_COPY.lineSync
  if (key === 'async') return VIEW_COPY.lineAsync
  return VIEW_COPY.removeArrow
}

function strokeWidth(line: FlowLine): number {
  if (line.key === props.selectedLine) return ARROW_SELECTED_WIDTH
  return line.endpoint ? ENDPOINT_ARROW_WIDTH : ARROW_WIDTH
}

function strokeClass(line: FlowLine): string {
  if (line.key === props.selectedLine) return 'stroke-ink-pen'
  return line.endpoint ? 'stroke-ink' : 'stroke-graphite'
}

function marker(line: FlowLine): string | undefined {
  if (!line.arrow) return undefined
  return arrowMarker(line.endpoint ? ARROWHEAD_INK_ID : ARROWHEAD_ID)
}
</script>

<template>
  <g v-for="line in lines" :key="line.key">
    <path :d="line.d" fill="none" :stroke-width="ARROW_HIT_WIDTH" class="cursor-pointer stroke-line opacity-0" @click="emit('selectLine', line.key)" />
    <path
      :d="line.sketch"
      fill="none"
      stroke-linecap="round"
      :stroke-width="strokeWidth(line)"
      :stroke-dasharray="line.dash"
      :marker-end="marker(line)"
      :class="strokeClass(line)"
      pointer-events="none"
    />
    <text
      v-if="line.communication"
      :x="line.middle.x"
      :y="line.middle.y + COMMUNICATION_LABEL_DY"
      text-anchor="middle"
      class="pointer-events-none fill-muted font-hand text-annotation"
    >
      {{ VIEW_COPY.communicates }}
    </text>
    <circle
      v-if="line.key === selectedLine"
      :cx="line.middle.x"
      :cy="line.middle.y"
      :r="HANDLE_RADIUS"
      class="cursor-move fill-surface stroke-accent"
      :stroke-width="HANDLE_STROKE_WIDTH"
      @pointerdown="emit('bendStart', line, $event)"
    />
  </g>

  <g v-if="toolbar && selected">
    <g
      v-for="button in toolbar.buttons"
      :key="button.key"
      role="button"
      tabindex="0"
      :aria-label="toolbarLabel(button.key)"
      class="cursor-pointer outline-none focus-visible:opacity-80"
      @click="emit('toolbar', selected, button.key)"
      @keydown.enter.prevent="emit('toolbar', selected, button.key)"
      @keydown.space.prevent="emit('toolbar', selected, button.key)"
    >
      <rect
        :x="button.x"
        :y="toolbar.y"
        :width="button.width"
        :height="TOOLBAR_HEIGHT"
        :rx="TOOLBAR_HEIGHT / 2"
        :class="button.active ? 'fill-accent' : 'fill-surface stroke-line'"
        :stroke-width="HANDLE_STROKE_WIDTH"
      />
      <text
        :x="button.x + button.width / 2"
        :y="toolbar.y + TOOLBAR_HEIGHT / 2 + TOOLBAR_TEXT_BASELINE"
        text-anchor="middle"
        :class="button.active ? 'fill-surface text-small font-semibold' : 'fill-ink text-small'"
      >
        {{ toolbarLabel(button.key) }}
      </text>
    </g>
  </g>
</template>
