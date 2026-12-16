<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { formatTokenCount } from '../../team/messageUsageFormat'
import type { DailyUsage } from '../usageAnalyticsApi'
import { SECTION_CARD_CLASSES, SECTION_TITLE_CLASSES, TOOLTIP_CLASSES } from './analyticsClasses'
import { buildTokenLineChart, LINE_CHART, type LinePoint } from './tokenLineChart'
import { useFloatingTooltip } from './useFloatingTooltip'

const AREA_GRADIENT_ID = 'vokia-tokens-area'
const POINT_RADIUS = 3.2
const POINT_RADIUS_HOVERED = 5
const HIT_RADIUS = 10
const AXIS_LABEL_GAP = 8
const X_LABEL_OFFSET = 16

const props = defineProps<{ days: readonly DailyUsage[] }>()

const { t, locale } = useI18n()
const wrapper = ref<HTMLElement | null>(null)
const tooltip = useFloatingTooltip<LinePoint>(wrapper, { edgeMargin: 180, offsetY: 12, topThreshold: 44 })
const chart = computed(() => buildTokenLineChart(props.days, locale.value))

function showsXLabel(point: LinePoint, step: number, count: number): boolean {
  return point.index % step === 0 || point.index === count - 1
}
</script>

<template>
  <section :class="SECTION_CARD_CLASSES">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.tokensOverTimeTitle') }}</h2>
        <p class="text-meta text-muted">{{ t('usage.analytics.tokensOverTimeSubtitle') }}</p>
      </div>
      <div class="flex flex-wrap items-center gap-3 text-meta text-muted">
        <span class="inline-flex items-center gap-1.5">
          <span class="h-0.5 w-4 rounded-full bg-accent" aria-hidden="true" />
          <span class="text-ink">{{ t('usage.analytics.totalTokens') }}</span>
        </span>
        <span class="inline-flex items-center gap-1.5">
          <span class="h-0.5 w-4 border-t-2 border-dashed border-ok" aria-hidden="true" />
          <span class="text-ink">{{ t('usage.analytics.outputPlusThought') }}</span>
        </span>
      </div>
    </div>

    <div v-if="chart" ref="wrapper" class="relative">
      <div class="w-full overflow-x-auto">
        <svg :viewBox="`0 0 ${LINE_CHART.width} ${LINE_CHART.height}`" class="h-48 w-full min-w-[460px]" role="img" :aria-label="t('usage.analytics.tokensLineAria')">
          <defs>
            <linearGradient :id="AREA_GRADIENT_ID" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="var(--color-accent)" stop-opacity="0.22" />
              <stop offset="100%" stop-color="var(--color-accent)" stop-opacity="0.01" />
            </linearGradient>
          </defs>
          <g v-for="tick in chart.yTicks" :key="tick.label">
            <line :x1="LINE_CHART.padLeft" :x2="LINE_CHART.width - LINE_CHART.padRight" :y1="tick.y" :y2="tick.y" stroke="var(--color-line)" stroke-dasharray="3 3" />
            <text :x="LINE_CHART.padLeft - AXIS_LABEL_GAP" :y="tick.y + 3.5" text-anchor="end" fill="var(--color-muted)" font-size="10">{{ tick.label }}</text>
          </g>
          <path :d="chart.areaPath" :fill="`url(#${AREA_GRADIENT_ID})`" />
          <polyline :points="chart.totalLine" fill="none" stroke="var(--color-accent)" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
          <polyline :points="chart.outputLine" fill="none" stroke="var(--color-ok)" stroke-width="1.6" stroke-dasharray="4 3" stroke-linecap="round" stroke-linejoin="round" />
          <g v-for="point in chart.points" :key="point.date">
            <text
              v-if="showsXLabel(point, chart.xLabelStep, chart.points.length)"
              :x="point.x"
              :y="chart.plotBottom + X_LABEL_OFFSET"
              text-anchor="middle"
              fill="var(--color-muted)"
              font-size="10"
            >
              {{ point.shortLabel }}
            </text>
            <circle
              :cx="point.x"
              :cy="point.yTotal"
              :r="tooltip.hovered.value?.index === point.index ? POINT_RADIUS_HOVERED : POINT_RADIUS"
              fill="var(--color-accent)"
              stroke="var(--color-surface)"
              stroke-width="1.5"
              class="pointer-events-none transition-[r] duration-100 ease-out motion-reduce:transition-none"
            />
            <circle
              :cx="point.x"
              :cy="point.yTotal"
              :r="HIT_RADIUS"
              fill="transparent"
              class="cursor-pointer"
              @mouseenter="tooltip.showAtElement(point, $event)"
              @mouseleave="tooltip.hide()"
            />
          </g>
        </svg>
      </div>
      <div v-if="tooltip.visible.value && tooltip.hovered.value" :class="TOOLTIP_CLASSES" class="whitespace-nowrap py-1.5" :style="tooltip.style.value">
        <strong class="text-ink">{{ tooltip.hovered.value.date }}</strong>
        · {{
          t('usage.analytics.lineTooltip', {
            total: formatTokenCount(tooltip.hovered.value.totalTokens),
            output: formatTokenCount(tooltip.hovered.value.outputTotal),
            turns: tooltip.hovered.value.turns,
            duration: tooltip.hovered.value.duration,
            cost: tooltip.hovered.value.cost,
          })
        }}
      </div>
    </div>
    <p v-else class="text-caption text-muted">{{ t('usage.analytics.noDailyData') }}</p>
  </section>
</template>
