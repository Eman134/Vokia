<script setup lang="ts">
import type { CanvasEdge } from './canvasEdges'

defineProps<{ edges: readonly CanvasEdge[] }>()
</script>

<template>
  <svg class="pointer-events-none absolute inset-0 size-full overflow-visible select-none" aria-hidden="true">
    <path
      v-for="edge in edges"
      :key="edge.key"
      :d="edge.path"
      fill="none"
      :stroke="edge.live ? 'var(--color-ink-pen)' : 'var(--color-graphite)'"
      :stroke-width="edge.live ? 2 : 1.6"
      stroke-dasharray="5 5"
      :opacity="edge.live ? 0.92 : 0.72"
    />
  </svg>
  <span
    v-for="edge in edges"
    :key="`note-${edge.key}`"
    class="pointer-events-none absolute z-4 -translate-x-1/2 -translate-y-1/2 select-none rounded-sm border border-line/70 bg-paper/95 px-2 py-0.5 font-hand text-annotation whitespace-nowrap text-muted shadow-seg"
    :style="{ left: `${edge.noteX}px`, top: `${edge.noteY}px` }"
  >
    {{ edge.note }}
  </span>
</template>
