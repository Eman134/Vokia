<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../../ui/UiSegmented.vue'
import type { UsageAnalyticsResponse } from '../usageAnalyticsApi'
import { SECTION_CARD_CLASSES, SECTION_TITLE_CLASSES, TOOLTIP_CLASSES, TOOLTIP_ROW_CLASSES } from './analyticsClasses'
import { buildStackedDays, providerBarClass, providerOrderOf, type ChartMetric, type StackedBarDay } from './providerChart'
import { useFloatingTooltip } from './useFloatingTooltip'
import { useProviderLabel } from './useProviderLabel'

const props = defineProps<{ data: UsageAnalyticsResponse }>()

const { t, locale } = useI18n()
const providerLabel = useProviderLabel()
const metric = ref<ChartMetric>('tokens')
const wrapper = ref<HTMLElement | null>(null)
const tooltip = useFloatingTooltip<StackedBarDay>(wrapper, { edgeMargin: 110, offsetY: 10, topThreshold: 56 })

const metricOptions = computed((): readonly { label: string; value: ChartMetric }[] => [
  { label: t('usage.analytics.metricTokens'), value: 'tokens' },
  { label: t('usage.analytics.metricCost'), value: 'cost' },
])

const providerOrder = computed(() => providerOrderOf(props.data))
const days = computed(() =>
  buildStackedDays({
    response: props.data,
    metric: metric.value,
    providerOrder: providerOrder.value,
    providerLabel,
    locale: locale.value,
    unpricedLabel: t('usage.analytics.unpriced'),
  }),
)
</script>

<template>
  <section :class="SECTION_CARD_CLASSES">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.dailyByProviderTitle') }}</h2>
        <p class="text-meta text-muted">
          {{ t('usage.analytics.dailyByProviderSubtitle', { timezone: data.range.timezone, offset: data.range.offset }) }}
        </p>
      </div>
      <UiSegmented v-model="metric" :options="metricOptions" :label="t('usage.analytics.chartMetricAria')" />
    </div>

    <div class="flex flex-wrap items-center gap-3 text-meta text-muted">
      <span v-for="(providerId, index) in providerOrder" :key="providerId" class="inline-flex items-center gap-1.5">
        <span class="size-2.5 rounded-sm" :class="providerBarClass(providerId, index)" aria-hidden="true" />
        <span class="text-ink">{{ providerLabel(providerId) }}</span>
      </span>
    </div>

    <div v-if="days.length > 0" ref="wrapper" class="relative">
      <div class="flex h-48 items-end gap-1.5 overflow-x-auto border-b border-line pt-4 pb-1" role="img" :aria-label="t('usage.analytics.dailyStackedAria')">
        <div
          v-for="day in days"
          :key="day.date"
          class="flex h-full min-w-8 flex-1 cursor-pointer flex-col items-center justify-end gap-1"
          @mouseenter="tooltip.showAtPointer(day, $event)"
          @mousemove="tooltip.showAtPointer(day, $event)"
          @mouseleave="tooltip.hide()"
        >
          <div class="flex h-36 w-full max-w-10 flex-col-reverse justify-start gap-px overflow-hidden rounded-t-sm bg-surface-2">
            <div
              v-for="segment in day.segments"
              :key="segment.providerId"
              class="w-full transition-[height] duration-150 ease-out motion-reduce:transition-none"
              :class="segment.colorClass"
              :style="{ height: `${segment.heightPercent}%` }"
            />
          </div>
          <span class="text-tiny tabular-nums text-muted">{{ day.shortLabel }}</span>
        </div>
      </div>
      <div
        v-if="tooltip.visible.value && tooltip.hovered.value"
        :class="TOOLTIP_CLASSES"
        class="flex min-w-44 flex-col gap-1 whitespace-nowrap py-2"
        :style="tooltip.style.value"
      >
        <div class="flex items-center justify-between gap-3">
          <strong class="text-ink">{{ tooltip.hovered.value.date }}</strong>
          <span class="font-semibold text-ink">{{ tooltip.hovered.value.totalFormatted }}</span>
        </div>
        <div v-for="segment in tooltip.hovered.value.segments" :key="segment.providerId" :class="TOOLTIP_ROW_CLASSES">
          <span class="inline-flex items-center gap-1.5">
            <span class="size-2 rounded-sm" :class="segment.colorClass" aria-hidden="true" />
            <span>{{ segment.label }}</span>
          </span>
          <span class="font-mono text-ink">{{ segment.formattedValue }}</span>
        </div>
      </div>
    </div>
  </section>
</template>
