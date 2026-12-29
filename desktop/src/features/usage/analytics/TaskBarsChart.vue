<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { formatTokenCount } from '../../team/messageUsageFormat'
import { formatDurationMs } from '../useUsageAnalytics'
import { TOOLTIP_CLASSES, TOOLTIP_ROW_CLASSES } from './analyticsClasses'
import { formatSpeedup } from './analyticsFormat'
import HumanVsAiLegend from './HumanVsAiLegend.vue'
import { buildTaskBars, type EnrichedTask, type TaskBar, type TaskChartMetric } from './taskStats'
import { useFloatingTooltip } from './useFloatingTooltip'

const WIDTH_TRANSITION = 'transition-[width] duration-150 ease-out motion-reduce:transition-none'
const METRIC_TITLE_KEY: Record<TaskChartMetric, string> = {
  tokens: 'usage.analytics.topTasksTokens',
  duration: 'usage.analytics.topTasksDuration',
  human_vs_ai: 'usage.analytics.topTasksHumanVsAi',
}

const props = defineProps<{ tasks: readonly EnrichedTask[]; metric: TaskChartMetric }>()

const { t } = useI18n()
const wrapper = ref<HTMLElement | null>(null)
const tooltip = useFloatingTooltip<TaskBar>(wrapper, { edgeMargin: 140, offsetY: 10, topThreshold: 56 })
const bars = computed(() => buildTaskBars(props.tasks, props.metric))
</script>

<template>
  <div ref="wrapper" class="relative flex flex-col gap-2">
    <div class="flex flex-wrap items-center justify-between gap-2 text-meta text-muted">
      <span>
        {{ t('usage.analytics.topTasksPrefix', { count: bars.length }) }}
        {{ t(METRIC_TITLE_KEY[metric]) }}{{ t('usage.analytics.topTasksSuffix') }}
      </span>
      <HumanVsAiLegend v-if="metric === 'human_vs_ai'" />
    </div>
    <div class="flex flex-col gap-1.5" role="img" :aria-label="t('usage.analytics.taskBarsAria')">
      <div
        v-for="bar in bars"
        :key="bar.task.cardId"
        class="flex cursor-pointer items-center gap-2.5 rounded-sm px-1.5 py-1 transition-colors hover:bg-surface"
        @mouseenter="tooltip.showAtPointer(bar, $event)"
        @mousemove="tooltip.showAtPointer(bar, $event)"
        @mouseleave="tooltip.hide()"
      >
        <span class="w-9 shrink-0 rounded-sm border px-1 py-0.5 text-center font-mono text-tiny font-semibold" :class="bar.task.effort.badgeClass">
          F{{ bar.task.effort.level }}
        </span>
        <div class="flex w-44 shrink-0 items-center gap-1.5 truncate text-caption">
          <span class="shrink-0 font-mono text-tiny text-muted">{{ bar.task.code }}</span>
          <span class="truncate font-medium text-ink">{{ bar.task.displayTitle }}</span>
        </div>
        <div v-if="metric === 'human_vs_ai'" class="flex min-w-0 flex-1 flex-col gap-0.5">
          <div class="h-2 w-full overflow-hidden rounded-sm bg-surface-2">
            <div class="h-full rounded-sm bg-muted/45" :class="WIDTH_TRANSITION" :style="{ width: `${bar.humanWidthPercent}%` }" />
          </div>
          <div class="h-2 w-full overflow-hidden rounded-sm bg-surface-2">
            <div class="h-full rounded-sm bg-ok" :class="WIDTH_TRANSITION" :style="{ width: `${bar.aiWidthPercent}%` }" />
          </div>
        </div>
        <div v-else class="h-3.5 min-w-0 flex-1 overflow-hidden rounded-sm bg-surface-2">
          <div class="h-full rounded-sm" :class="[WIDTH_TRANSITION, bar.task.effort.barClass]" :style="{ width: `${bar.widthPercent}%` }" />
        </div>
        <span class="w-28 shrink-0 text-right font-mono text-meta tabular-nums text-ink">{{ bar.metricFormatted }}</span>
      </div>
    </div>

    <div
      v-if="tooltip.visible.value && tooltip.hovered.value"
      :class="TOOLTIP_CLASSES"
      class="flex min-w-56 max-w-80 flex-col gap-1 py-2"
      :style="tooltip.style.value"
    >
      <div class="flex items-center justify-between gap-2">
        <strong class="truncate text-ink">{{ tooltip.hovered.value.task.code }} · {{ tooltip.hovered.value.task.displayTitle }}</strong>
        <span class="shrink-0 font-mono text-tiny font-semibold text-ink">
          {{ t('usage.analytics.fibLabel', { level: tooltip.hovered.value.task.effort.level }) }}{{ tooltip.hovered.value.task.effortEstimated ? ` ${t('usage.analytics.estSuffix')}` : '' }}
        </span>
      </div>
      <div :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.humanVsAiLabel') }}</span>
        <span class="font-mono text-ink">
          {{ formatDurationMs(tooltip.hovered.value.task.humanDurationMs) }} → {{ formatDurationMs(tooltip.hovered.value.task.durationMs) }}
          <strong v-if="tooltip.hovered.value.task.speedup" class="text-ok">({{ formatSpeedup(tooltip.hovered.value.task.speedup) }})</strong>
        </span>
      </div>
      <div :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.tokensTurnsLabel') }}</span>
        <span class="font-mono text-ink">
          {{ formatTokenCount(tooltip.hovered.value.task.totalTokens) }} ·
          {{ t('usage.analytics.turnsCount', { count: tooltip.hovered.value.task.turns }, tooltip.hovered.value.task.turns) }}
        </span>
      </div>
      <div :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.rateApiLabel') }}</span>
        <span class="font-mono text-ink">{{ tooltip.hovered.value.rate }} · {{ tooltip.hovered.value.cost }}</span>
      </div>
    </div>
  </div>
</template>
