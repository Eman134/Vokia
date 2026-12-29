<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { FibonacciEffort } from '../../backlog/effort'
import { formatTokenCount } from '../../team/messageUsageFormat'
import { formatDurationMs, formatEstimatedUsd } from '../useUsageAnalytics'
import { TOOLTIP_CLASSES, TOOLTIP_ROW_CLASSES } from './analyticsClasses'
import { formatSpeedup, NO_VALUE } from './analyticsFormat'
import HumanVsAiLegend from './HumanVsAiLegend.vue'
import { buildEffortBuckets, type EffortBucket, type EnrichedTask, type TaskChartMetric } from './taskStats'
import { useFloatingTooltip } from './useFloatingTooltip'
import { useIntegerFormat } from './useIntegerFormat'

const BAR_TRANSITION = 'transition-[height] duration-150 ease-out motion-reduce:transition-none'

const props = defineProps<{ tasks: readonly EnrichedTask[]; metric: TaskChartMetric; selected: FibonacciEffort | null }>()
const emit = defineEmits<{ select: [level: FibonacciEffort | null] }>()

const { t } = useI18n()
const integer = useIntegerFormat()
const wrapper = ref<HTMLElement | null>(null)
const tooltip = useFloatingTooltip<EffortBucket>(wrapper, { edgeMargin: 140, offsetY: 10, topThreshold: 56 })
const buckets = computed(() => buildEffortBuckets(props.tasks, props.metric))

function countLabel(bucket: EffortBucket): string {
  if (bucket.count === 0) return NO_VALUE
  if (props.metric === 'human_vs_ai' && bucket.speedup) return `${bucket.count} · ${formatSpeedup(bucket.speedup)}`
  return t('usage.analytics.taskCount', { count: bucket.count }, bucket.count)
}

function toggle(level: FibonacciEffort): void {
  emit('select', props.selected === level ? null : level)
}
</script>

<template>
  <div ref="wrapper" class="relative flex flex-col gap-2">
    <div class="flex flex-wrap items-center justify-between gap-2 text-meta text-muted">
      <div class="flex flex-wrap items-center gap-3">
        <span>{{ t('usage.analytics.effortDistHint') }}</span>
        <HumanVsAiLegend v-if="metric === 'human_vs_ai'" />
      </div>
      <button
        v-if="selected !== null"
        type="button"
        class="cursor-pointer rounded-sm border border-line bg-surface px-2 py-0.5 text-tiny font-medium text-ink hover:bg-hover"
        @click="emit('select', null)"
      >
        {{ t('usage.analytics.clearEffortFilter', { level: selected }) }}
      </button>
    </div>
    <div class="flex h-44 items-end gap-3 border-b border-line pt-4 pb-1" role="img" :aria-label="t('usage.analytics.taskEffortChartAria')">
      <button
        v-for="bucket in buckets"
        :key="bucket.meta.level"
        type="button"
        class="flex h-full min-w-12 flex-1 cursor-pointer flex-col items-center justify-end gap-1 rounded-sm px-1 transition-opacity"
        :class="selected !== null && selected !== bucket.meta.level ? 'opacity-45' : 'opacity-100'"
        @mouseenter="tooltip.showAtPointer(bucket, $event)"
        @mousemove="tooltip.showAtPointer(bucket, $event)"
        @mouseleave="tooltip.hide()"
        @click="toggle(bucket.meta.level)"
      >
        <span class="text-tiny font-medium tabular-nums text-muted">{{ countLabel(bucket) }}</span>
        <div v-if="metric === 'human_vs_ai'" class="flex h-28 w-full max-w-16 items-end justify-center gap-1 rounded-t-sm bg-surface-2 px-1">
          <div class="w-1/2 rounded-t-sm bg-muted/45" :class="BAR_TRANSITION" :style="{ height: `${bucket.humanHeightPercent}%` }" />
          <div class="w-1/2 rounded-t-sm bg-ok" :class="BAR_TRANSITION" :style="{ height: `${bucket.aiHeightPercent}%` }" />
        </div>
        <div v-else class="flex h-28 w-full max-w-14 items-end overflow-hidden rounded-t-sm bg-surface-2">
          <div class="w-full rounded-t-sm" :class="[BAR_TRANSITION, bucket.meta.barClass]" :style="{ height: `${bucket.heightPercent}%` }" />
        </div>
        <div class="flex flex-col items-center leading-tight">
          <span class="font-mono text-caption font-semibold text-ink">{{ t('usage.analytics.fibLabel', { level: bucket.meta.level }) }}</span>
          <span class="text-tiny text-muted">{{ bucket.meta.label }} ({{ bucket.meta.humanLabel }})</span>
        </div>
      </button>
    </div>

    <div
      v-if="tooltip.visible.value && tooltip.hovered.value"
      :class="TOOLTIP_CLASSES"
      class="flex min-w-56 max-w-80 flex-col gap-1 py-2"
      :style="tooltip.style.value"
    >
      <div class="flex items-center justify-between gap-3">
        <strong class="text-ink">{{ t('usage.analytics.effortTooltipHeader', { level: tooltip.hovered.value.meta.level, label: tooltip.hovered.value.meta.label }) }}</strong>
        <span class="font-semibold text-ink">{{ t('usage.analytics.taskCount', { count: tooltip.hovered.value.count }, tooltip.hovered.value.count) }}</span>
      </div>
      <div :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.humanVsAiLabel') }}</span>
        <span class="font-mono text-ink">
          {{ formatDurationMs(tooltip.hovered.value.totalHumanDurationMs) }} → {{ formatDurationMs(tooltip.hovered.value.totalDurationMs) }}
          <strong v-if="tooltip.hovered.value.speedup" class="text-ok">({{ formatSpeedup(tooltip.hovered.value.speedup) }})</strong>
        </span>
      </div>
      <div :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.colTokens') }}</span>
        <span class="font-mono text-ink">{{ formatTokenCount(tooltip.hovered.value.totalTokens) }}</span>
      </div>
      <div :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.turnsLabel') }}</span>
        <span class="font-mono text-ink">{{ integer.format(tooltip.hovered.value.totalTurns) }}</span>
      </div>
      <div v-if="tooltip.hovered.value.totalCostUsd !== null" :class="TOOLTIP_ROW_CLASSES">
        <span>{{ t('usage.analytics.apiEquivLabel') }}</span>
        <span class="font-mono text-ink">{{ formatEstimatedUsd(tooltip.hovered.value.totalCostUsd) }}</span>
      </div>
      <div v-if="tooltip.hovered.value.sampleTitles.length > 0" class="mt-0.5 border-t border-line pt-1 text-tiny text-muted">
        <div v-for="title in tooltip.hovered.value.sampleTitles" :key="title" class="truncate">• {{ title }}</div>
      </div>
    </div>
  </div>
</template>
