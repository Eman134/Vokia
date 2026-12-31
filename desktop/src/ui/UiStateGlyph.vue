<script setup lang="ts">
import { computed } from 'vue'
import {
  buildWaitTeamGlyph,
  STATE_GLYPH_DEFAULT_TONE,
  STATE_GLYPH_MARKUP,
  STATE_GLYPH_TONE_CLASSES,
  type StateGlyphId,
  type StateGlyphTone,
} from './stateGlyphs'

const DEFAULT_SIZE = 16
const DEFAULT_WAIT_TOTAL = 3

const props = withDefaults(
  defineProps<{
    state: StateGlyphId
    size?: number
    tone?: StateGlyphTone
    still?: boolean
    waitDone?: number
    waitTotal?: number
  }>(),
  {
    size: DEFAULT_SIZE,
    tone: undefined,
    still: false,
    waitDone: 0,
    waitTotal: DEFAULT_WAIT_TOTAL,
  },
)

const waitGlyph = computed(() =>
  props.state === 'waitTeam' ? buildWaitTeamGlyph(props.waitDone, props.waitTotal) : null,
)

const resolvedTone = computed<StateGlyphTone>(() => {
  if (props.tone) return props.tone
  if (waitGlyph.value?.allReturned) return 'ok'
  return STATE_GLYPH_DEFAULT_TONE[props.state]
})

const markup = computed(() => waitGlyph.value?.markup ?? STATE_GLYPH_MARKUP[props.state])
</script>

<template>
  <!-- eslint-disable vue/no-v-html -- SVG estático gerado de STATE_GLYPH_MARKUP (sem entrada do usuário). -->
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.7"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
    class="state-glyph block shrink-0 overflow-visible"
    :class="[STATE_GLYPH_TONE_CLASSES[resolvedTone], { 'state-glyph--still': still }]"
    v-html="markup"
  />
</template>

<style scoped>
.state-glyph :deep(*) {
  transform-box: view-box;
  transform-origin: 12px 12px;
}

.state-glyph :deep(.sg-inl) {
  animation: var(--animate-state-inl);
}

.state-glyph :deep(.sg-inr) {
  animation: var(--animate-state-inr);
}

.state-glyph :deep(.sg-spins) {
  animation: var(--animate-state-spin);
}

.state-glyph :deep(.sg-fall) {
  animation: var(--animate-state-fall);
}

.state-glyph :deep(.sg-side) {
  animation: var(--animate-state-side);
}

.state-glyph :deep(.sg-nudge) {
  animation: var(--animate-state-nudge);
}

.state-glyph :deep(.sg-pulse) {
  animation: var(--animate-state-pulse);
}

.state-glyph :deep(.sg-blink) {
  animation: var(--animate-state-blink);
}

.state-glyph :deep(.sg-draw) {
  stroke-dasharray: 40;
  animation: var(--animate-state-draw);
}

.state-glyph :deep(.sg-march) {
  stroke-dasharray: 3 3;
  animation: var(--animate-state-march);
}

.state-glyph :deep(.sg-sway) {
  animation: var(--animate-state-sway);
}

.state-glyph :deep(.sg-pop) {
  animation: var(--animate-state-pop);
}

.state-glyph :deep(.sg-ping) {
  animation: var(--animate-state-ping);
}

.state-glyph :deep(.sg-shake) {
  animation: var(--animate-state-shake);
}

.state-glyph :deep(.sg-flip) {
  animation: var(--animate-state-flip);
}

.state-glyph :deep(.sg-once) {
  stroke-dasharray: 40;
  animation: var(--animate-state-once);
}

.state-glyph :deep(.sg-link) {
  stroke-dasharray: 10;
  animation: var(--animate-state-link);
}

.state-glyph :deep(.sg-node) {
  transform-box: fill-box;
  transform-origin: center;
  animation: var(--animate-state-node);
}

.state-glyph :deep(.sg-d1) {
  animation-delay: 0.18s;
}

.state-glyph :deep(.sg-d2) {
  animation-delay: 0.36s;
}

.state-glyph :deep(.sg-l2) {
  animation-delay: 0.4s;
}

.state-glyph :deep(.sg-l3) {
  animation-delay: 0.8s;
}

.state-glyph--still :deep(*) {
  animation: none !important;
  stroke-dashoffset: 0 !important;
}
</style>
