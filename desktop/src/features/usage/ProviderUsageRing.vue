<script setup lang="ts">
import { computed } from 'vue'
import type { ProviderPlanUsage, ProviderUsageWindow } from '../team/events'
import ProviderAvatar from './ProviderAvatar.vue'
import { isUsingCredits, providerDisplayName, ringDash, usageBgClass, usageStrokeClass, windowKindLabel, type ProviderThresholds } from './usagePlans'

const RING_BOX = 30
const RING_CENTER = RING_BOX / 2
const RING_STROKE = 2
// Por fora a janela curta (5h), por dentro a longa (7d).
const RING_RADII = [13.6, 10.4] as const
const LONG_WINDOW_STROKE = 'stroke-feature-purple'
const LOGO_SIZE = 10

const props = defineProps<{ provider: ProviderPlanUsage; windows: ProviderUsageWindow[]; thresholds: ProviderThresholds }>()

const usingCredits = computed(() => isUsingCredits(props.provider))
const rings = computed(() =>
  RING_RADII.map((radius, index) => ({ radius, window: props.windows[index], long: index > 0 })).filter((ring) => ring.window !== undefined),
)
const worst = computed(() => Math.max(0, ...props.windows.map((window) => window.percent)))
const hint = computed(() =>
  [providerDisplayName(props.provider), ...props.windows.map((window) => `${windowKindLabel(window.kind, window.label)} ${window.percent}%`)].join(' · '),
)

function strokeOf(window: ProviderUsageWindow, long: boolean): string {
  const calm = !usingCredits.value && window.percent < props.thresholds.warn
  return calm && long ? LONG_WINDOW_STROKE : usageStrokeClass(window.percent, props.thresholds, usingCredits.value)
}
</script>

<template>
  <span class="relative grid size-6.25 shrink-0 place-items-center" :title="hint">
    <svg class="absolute inset-0 size-full" :viewBox="`0 0 ${RING_BOX} ${RING_BOX}`" fill="none" :stroke-width="RING_STROKE" aria-hidden="true">
      <template v-for="ring in rings" :key="ring.radius">
        <circle :cx="RING_CENTER" :cy="RING_CENTER" :r="ring.radius" class="stroke-line" />
        <circle
          :cx="RING_CENTER"
          :cy="RING_CENTER"
          :r="ring.radius"
          stroke-linecap="round"
          :class="strokeOf(ring.window!, ring.long)"
          :stroke-dasharray="ringDash(ring.window!.percent, ring.radius)"
          :transform="`rotate(-90 ${RING_CENTER} ${RING_CENTER})`"
        />
      </template>
    </svg>
    <ProviderAvatar :provider-id="provider.providerId" :label="providerDisplayName(provider)" :size="LOGO_SIZE" class="relative" />
    <span
      v-if="usingCredits || worst >= thresholds.warn"
      class="absolute top-0 right-0 size-1.5 rounded-full"
      :class="usageBgClass(worst, thresholds, usingCredits)"
      aria-hidden="true"
    />
  </span>
</template>
