<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { formatTokenCount } from '../../team/messageUsageFormat'
import { useRoster } from '../../team/useRoster'
import type { UsageAnalyticsResponse } from '../usageAnalyticsApi'
import { useUsageAnalytics } from '../useUsageAnalytics'
import { buildAgentPieSlices, PIE_RADIUS, type AgentPieSlice } from './agentPie'
import { SECTION_CARD_CLASSES, SECTION_TITLE_CLASSES, TOOLTIP_CLASSES } from './analyticsClasses'
import { formatPercent } from './analyticsFormat'
import { useFloatingTooltip } from './useFloatingTooltip'

const SLICE_WIDTH = 26
const SLICE_WIDTH_HOVERED = 32
const DIMMED_OPACITY = 0.45

const props = defineProps<{ data: UsageAnalyticsResponse }>()

const { t } = useI18n()
const roster = useRoster()
const analytics = useUsageAnalytics()
const wrapper = ref<HTMLElement | null>(null)
const tooltip = useFloatingTooltip<AgentPieSlice>(wrapper, { edgeMargin: 90, offsetY: 10, topThreshold: 40 })

const slices = computed(() => buildAgentPieSlices(props.data.byAgent, roster.nameOf))
const hoveredId = computed(() => tooltip.hovered.value?.agentId ?? null)

// Clicar no agente filtra a página por ele; clicar de novo volta a todos.
function toggleAgentFilter(agentId: string): void {
  void analytics.setAgentFilter(analytics.agentId === agentId ? null : agentId)
}

// Passar pela legenda destaca a fatia sem o balão, que segue o ponteiro só dentro do gráfico.
function highlight(slice: AgentPieSlice | null): void {
  tooltip.hide()
  tooltip.hovered.value = slice
}
</script>

<template>
  <section :class="SECTION_CARD_CLASSES">
    <div>
      <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.tokensByAgentTitle') }}</h2>
      <p class="text-meta text-muted">{{ t('usage.analytics.tokensByAgentSubtitle') }}</p>
    </div>
    <div v-if="slices.length > 0" class="flex flex-col items-center gap-4 @lg/page:flex-row @lg/page:items-center">
      <div ref="wrapper" class="relative grid size-48 shrink-0 place-items-center">
        <svg viewBox="0 0 200 200" class="size-48 -rotate-90" role="img" :aria-label="t('usage.analytics.agentPieAria')">
          <circle
            v-for="slice in slices"
            :key="slice.agentId"
            cx="100"
            cy="100"
            :r="PIE_RADIUS"
            fill="none"
            :stroke="slice.color"
            :stroke-width="hoveredId === slice.agentId ? SLICE_WIDTH_HOVERED : SLICE_WIDTH"
            :stroke-dasharray="slice.dashArray"
            :stroke-dashoffset="slice.dashOffset"
            class="cursor-pointer transition-[stroke-width,opacity] duration-150 ease-out motion-reduce:transition-none"
            :opacity="hoveredId && hoveredId !== slice.agentId ? DIMMED_OPACITY : 1"
            @mouseenter="tooltip.showAtPointer(slice, $event)"
            @mousemove="tooltip.showAtPointer(slice, $event)"
            @mouseleave="tooltip.hide()"
            @click="toggleAgentFilter(slice.agentId)"
          />
        </svg>
        <div class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center px-6 text-center">
          <template v-if="tooltip.hovered.value">
            <span class="max-w-full truncate text-tiny text-muted">{{ tooltip.hovered.value.name }}</span>
            <span class="text-card-title font-semibold tabular-nums text-ink">{{ formatTokenCount(tooltip.hovered.value.tokens) }}</span>
            <span class="text-tiny font-semibold tabular-nums text-muted">{{ formatPercent(tooltip.hovered.value.percent) }}</span>
          </template>
          <template v-else>
            <span class="text-tiny text-muted">{{ t('usage.analytics.totalLabel') }}</span>
            <span class="text-card-title font-semibold tabular-nums text-ink">{{ formatTokenCount(data.totals.totalTokens) }}</span>
          </template>
        </div>
        <div
          v-if="tooltip.visible.value && tooltip.hovered.value"
          :class="TOOLTIP_CLASSES"
          class="flex items-center gap-1.5 whitespace-nowrap py-1.5"
          :style="tooltip.style.value"
        >
          <span class="size-2 rounded-full" :style="{ backgroundColor: tooltip.hovered.value.color }" aria-hidden="true" />
          <strong class="text-ink">{{ tooltip.hovered.value.name }}</strong>
          <span>· {{ formatTokenCount(tooltip.hovered.value.tokens) }}</span>
          <span class="font-semibold text-ink">({{ formatPercent(tooltip.hovered.value.percent) }})</span>
        </div>
      </div>
      <ul class="flex min-w-0 flex-1 flex-col justify-center gap-1.5 self-stretch">
        <li
          v-for="slice in slices"
          :key="slice.agentId"
          class="flex cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-caption transition-colors hover:bg-surface-2"
          :class="hoveredId === slice.agentId && 'bg-surface-2'"
          @mouseenter="highlight(slice)"
          @mouseleave="highlight(null)"
          @click="toggleAgentFilter(slice.agentId)"
        >
          <span class="size-2.5 shrink-0 rounded-full" :style="{ backgroundColor: slice.color }" aria-hidden="true" />
          <AgentPortrait :who="slice.agentId" :size="20" class="shrink-0" />
          <span class="min-w-0 flex-1 truncate font-medium text-ink">{{ slice.name }}</span>
          <span class="shrink-0 font-mono text-meta tabular-nums text-muted">{{ formatTokenCount(slice.tokens) }}</span>
          <span class="w-12 shrink-0 text-right text-meta font-semibold tabular-nums text-ink">{{ formatPercent(slice.percent) }}</span>
        </li>
      </ul>
    </div>
    <p v-else class="text-caption text-muted">{{ t('usage.analytics.noAgentTokens') }}</p>
  </section>
</template>
