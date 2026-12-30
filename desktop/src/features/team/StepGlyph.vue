<script lang="ts">
export type StepGlyphKind = 'done' | 'running' | 'pending' | 'blocked'
</script>

<script setup lang="ts">
import type { StateGlyphId, StateGlyphTone } from '../../ui/stateGlyphs'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'

defineProps<{ kind: StepGlyphKind }>()

const STEP_GLYPH_SIZE = 14

const STEP_GLYPHS: Record<StepGlyphKind, { state: StateGlyphId; tone: StateGlyphTone; still: boolean }> = {
  done: { state: 'done', tone: 'ok', still: true },
  running: { state: 'flow', tone: 'accent', still: false },
  pending: { state: 'queue', tone: 'muted', still: true },
  blocked: { state: 'warn', tone: 'warn', still: true },
}
</script>

<template>
  <UiStateGlyph
    :state="STEP_GLYPHS[kind].state"
    :tone="STEP_GLYPHS[kind].tone"
    :still="STEP_GLYPHS[kind].still"
    :size="STEP_GLYPH_SIZE"
  />
</template>
