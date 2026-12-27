<script setup lang="ts">
import { computed } from 'vue'

// Desenho de uma tecla ou do mouse, com a parte que se usa preenchida e setas para o gesto.
export type HelpKey = 'left' | 'right' | 'wheel' | 'scroll' | 'left-drag' | 'right-drag' | 'wheel-drag' | 'select-tool' | 'ctrl' | 'shift'

const KEYCAP_LABELS: Partial<Record<HelpKey, string>> = { ctrl: 'Ctrl', shift: 'Shift' }
const KEYCAP_WIDTH = 34
const GLYPH_WIDTH = 22
const DRAG_WIDTH = 32

const props = defineProps<{ name: HelpKey }>()
const keycap = computed(() => KEYCAP_LABELS[props.name])
const dragged = computed(() => props.name.endsWith('-drag'))
const pressed = computed(() => props.name.replace('-drag', ''))
const width = computed(() => (keycap.value ? KEYCAP_WIDTH : dragged.value || props.name === 'scroll' ? DRAG_WIDTH : GLYPH_WIDTH))
</script>

<template>
  <svg :width="width" height="22" :viewBox="`0 0 ${width} 22`" class="shrink-0 text-ink" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <template v-if="keycap">
      <rect x="1" y="2" width="32" height="17" rx="4" class="fill-surface-2" />
      <path d="M3 20.5h28" class="text-muted" />
      <text x="17" y="14" text-anchor="middle" font-size="9" font-weight="600" fill="currentColor" stroke="none">{{ keycap }}</text>
    </template>
    <template v-else-if="name === 'select-tool'">
      <rect x="1" y="1" width="20" height="20" rx="5" class="fill-surface-2" />
      <rect x="5.5" y="6" width="11" height="10" stroke-dasharray="2.4 2" class="text-accent" />
    </template>
    <template v-else>
      <path v-if="pressed === 'left'" d="M11 2v8H4.500V8.500A6.500 6.500 0 0 1 11 2Z" class="fill-accent text-accent" />
      <path v-if="pressed === 'right'" d="M11 2v8h6.500V8.500A6.500 6.500 0 0 0 11 2Z" class="fill-accent text-accent" />
      <rect x="4.500" y="2" width="13" height="18" rx="6.500" />
      <path d="M4.500 10h13" />
      <path v-if="pressed === 'left' || pressed === 'right'" d="M11 2v8" />
      <rect v-else x="9.200" y="4.500" width="3.600" height="6" rx="1.800" class="fill-accent text-accent" />
      <path v-if="name === 'scroll'" d="M1.500 8 3 6.300 4.500 8M1.500 14 3 15.700 4.500 14" transform="translate(20 0)" />
      <path v-if="dragged" d="M21 11h9M23 9l-2 2 2 2M28 9l2 2-2 2" />
    </template>
  </svg>
</template>
