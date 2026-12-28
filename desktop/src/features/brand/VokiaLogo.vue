<script setup lang="ts">
import { computed } from 'vue'
import {
  LOGO_VIEWBOX,
  PIXEL_DROP_CELLS,
  PIXEL_LOGO_CELLS,
  type LogoSize,
  type LogoTone,
  type LogoVariant,
} from './brandLogo'

const props = withDefaults(
  defineProps<{
    variant: LogoVariant
    size: LogoSize
    tone?: LogoTone
  }>(),
  {
    tone: 'prod',
  },
)

const cellGap = computed(() => (props.size <= 18 ? 0.05 : 0.09))
const cellSize = computed(() => Number((1 - cellGap.value * 2).toFixed(2)))
const cellRadius = computed(() => (props.size <= 18 ? 0.08 : 0.18))
</script>

<template>
  <svg
    :width="size"
    :height="size"
    :viewBox="`0 -0.5 ${LOGO_VIEWBOX} ${LOGO_VIEWBOX}`"
    aria-hidden="true"
    :data-variant="variant"
    :data-tone="tone"
  >
    <template v-if="variant === 'gota'">
      <rect
        v-for="cell in PIXEL_DROP_CELLS"
        :key="`d-${cell.x}-${cell.y}`"
        :x="cell.x + cellGap"
        :y="cell.y + cellGap"
        :width="cellSize"
        :height="cellSize"
        :rx="cellRadius"
        fill="currentColor"
      />
    </template>
    <template v-else-if="variant === 'contorno'">
      <rect
        v-for="cell in PIXEL_LOGO_CELLS"
        :key="`o-${cell.x}-${cell.y}`"
        :x="cell.x + cellGap"
        :y="cell.y + cellGap"
        :width="cellSize"
        :height="cellSize"
        :rx="cellRadius"
        fill="none"
        stroke="currentColor"
        stroke-width="0.16"
        :opacity="cell.monoOpacity"
      />
    </template>
    <template v-else-if="variant === 'cheio'">
      <rect
        v-for="cell in PIXEL_LOGO_CELLS"
        :key="`m-${cell.x}-${cell.y}`"
        :x="cell.x + cellGap"
        :y="cell.y + cellGap"
        :width="cellSize"
        :height="cellSize"
        :rx="cellRadius"
        fill="currentColor"
        :opacity="cell.monoOpacity"
      />
    </template>
    <template v-else>
      <rect
        v-for="cell in PIXEL_LOGO_CELLS"
        :key="`c-${cell.x}-${cell.y}`"
        :x="cell.x + cellGap"
        :y="cell.y + cellGap"
        :width="cellSize"
        :height="cellSize"
        :rx="cellRadius"
        :fill="tone === 'dev' ? cell.fillDev : cell.fillProd"
        :opacity="cell.colorOpacity"
      />
    </template>
  </svg>
</template>
