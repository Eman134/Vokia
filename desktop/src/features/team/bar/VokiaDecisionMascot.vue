<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    score: number
    thinking?: boolean
    size?: number
  }>(),
  {
    thinking: false,
    size: 18,
  },
)

const stage = computed(() => Math.max(0, Math.min(4, Math.round(props.score))))

const FLAME_BODY_D =
  'M32 4 C 34 11, 38 14, 42 19 C 49 27, 52 33, 52 40 C 52 52, 43 60, 32 60 C 21 60, 12 52, 12 40 C 12 31, 18 24, 23 18 C 24 23, 26 25, 29 26 C 27 19, 28 11, 32 4 Z'
const FLAME_TUFT_D = 'M36 8 C 41 11, 43 6, 42 2 C 46 6, 46 13, 40 16 Z'

const bodyOpacity = computed(() => (stage.value === 0 ? 0.78 : 1))
</script>

<template>
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 64 64"
    fill="none"
    aria-hidden="true"
    class="transition-transform duration-150 ease-out motion-reduce:transition-none"
    :class="{
      'motion-safe:animate-pulse': thinking,
      'scale-105': stage >= 4 && !thinking,
    }"
  >
    <!-- Faíscas extras na etapa 4/4 -->
    <g v-if="stage >= 4" style="fill: var(--color-ink)">
      <circle cx="10" cy="18" r="2.2" opacity="0.8" />
      <circle cx="54" cy="16" r="2.4" opacity="0.85" />
      <circle cx="53" cy="48" r="1.8" opacity="0.65" />
    </g>

    <!-- Corpo do mascote na cor do tema (preto no claro, branco no escuro) -->
    <g :opacity="bodyOpacity" style="fill: var(--color-ink)">
      <path :d="FLAME_BODY_D" />
      <path :d="FLAME_TUFT_D" />
    </g>

    <!-- Etapa 0: neutro / aguardando contexto -->
    <g v-if="stage === 0">
      <circle cx="25" cy="40" r="2.4" style="fill: var(--color-surface)" />
      <circle cx="39" cy="40" r="2.4" style="fill: var(--color-surface)" />
      <path d="M27.5 48.5 H36.5" style="stroke: var(--color-surface)" stroke-width="2.6" stroke-linecap="round" />
    </g>

    <!-- Etapa 1: curioso, leve sorriso -->
    <g v-else-if="stage === 1">
      <circle cx="24.5" cy="39.5" r="2.8" style="fill: var(--color-surface)" />
      <circle cx="39.5" cy="39.5" r="2.8" style="fill: var(--color-surface)" />
      <path d="M27.5 47.5 Q32 51 36.5 47.5" style="stroke: var(--color-surface)" stroke-width="2.6" stroke-linecap="round" />
    </g>

    <!-- Etapa 2: contente com bochechas -->
    <g v-else-if="stage === 2">
      <ellipse cx="20.5" cy="44.5" rx="3.2" ry="1.8" fill="#ff8f8f" opacity="0.65" />
      <ellipse cx="43.5" cy="44.5" rx="3.2" ry="1.8" fill="#ff8f8f" opacity="0.65" />
      <circle cx="24.5" cy="39" r="3" style="fill: var(--color-surface)" />
      <circle cx="39.5" cy="39" r="3" style="fill: var(--color-surface)" />
      <path d="M26.5 47 Q32 52.5 37.5 47" style="stroke: var(--color-surface)" stroke-width="2.7" stroke-linecap="round" />
    </g>

    <!-- Etapa 3: bem feliz (piscadinha alegre) -->
    <g v-else-if="stage === 3">
      <ellipse cx="20" cy="44.5" rx="3.4" ry="1.9" fill="#ff8f8f" opacity="0.7" />
      <ellipse cx="44" cy="44.5" rx="3.4" ry="1.9" fill="#ff8f8f" opacity="0.7" />
      <circle cx="24.5" cy="39" r="3.1" style="fill: var(--color-surface)" />
      <path d="M35.5 40 Q39.5 35.5 43.5 40" style="stroke: var(--color-surface)" stroke-width="2.7" stroke-linecap="round" />
      <path d="M25.5 46.5 Q32 53.5 38.5 46.5" style="stroke: var(--color-surface)" stroke-width="2.8" stroke-linecap="round" />
    </g>

    <!-- Etapa 4: radiante / super feliz -->
    <g v-else>
      <ellipse cx="19.5" cy="44" rx="3.6" ry="2" fill="#ff8f8f" opacity="0.8" />
      <ellipse cx="44.5" cy="44" rx="3.6" ry="2" fill="#ff8f8f" opacity="0.8" />
      <path d="M20.5 39.5 Q24.5 34.5 28.5 39.5" style="stroke: var(--color-surface)" stroke-width="2.8" stroke-linecap="round" />
      <path d="M35.5 39.5 Q39.5 34.5 43.5 39.5" style="stroke: var(--color-surface)" stroke-width="2.8" stroke-linecap="round" />
      <path d="M25 46 Q32 55 39 46 Z" style="fill: var(--color-surface)" />
    </g>
  </svg>
</template>
