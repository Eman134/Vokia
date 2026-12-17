<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { formatTokenCount } from '../../team/messageUsageFormat'
import type { UsageAnalyticsResponse } from '../usageAnalyticsApi'
import { formatDurationMs, formatEstimatedUsd } from '../useUsageAnalytics'
import { formatPercent } from './analyticsFormat'
import { useIntegerFormat } from './useIntegerFormat'

const CARD_CLASSES = 'flex min-w-0 flex-col gap-1.5 rounded-md border border-line bg-surface p-4'
const VALUE_CLASSES = 'text-section font-semibold tabular-nums'

defineProps<{ data: UsageAnalyticsResponse }>()

const { t } = useI18n()
const integer = useIntegerFormat()
</script>

<template>
  <div class="grid grid-cols-1 gap-3 @lg/page:grid-cols-2 @4xl/page:grid-cols-4">
    <article :class="CARD_CLASSES">
      <p class="text-caption text-muted">{{ t('usage.analytics.totalTokens') }}</p>
      <p :class="VALUE_CLASSES" class="text-ink">{{ formatTokenCount(data.totals.totalTokens) }}</p>
      <p class="text-meta tabular-nums text-muted">
        {{ t('usage.analytics.inOutShort', { input: formatTokenCount(data.totals.inputTokens), output: formatTokenCount(data.totals.outputTokens) }) }}
        <template v-if="data.totals.thoughtTokens > 0">
          · {{ t('usage.analytics.thoughtShort', { thought: formatTokenCount(data.totals.thoughtTokens) }) }}
        </template>
      </p>
    </article>

    <article :class="CARD_CLASSES">
      <p class="text-caption text-muted">{{ t('usage.analytics.costBadge') }}</p>
      <p :class="VALUE_CLASSES" class="text-ink">{{ formatEstimatedUsd(data.totals.costUsdEstimated) }}</p>
      <p class="text-meta text-muted">
        <template v-if="data.totals.unpricedTurns > 0">
          {{ t('usage.analytics.unpricedTurnsCount', { count: data.totals.unpricedTurns }, data.totals.unpricedTurns) }}
        </template>
        <template v-else>
          {{ t('usage.analytics.allPricedTurns', { count: integer.format(data.totals.pricedTurns) }, data.totals.pricedTurns) }}
        </template>
      </p>
    </article>

    <article :class="CARD_CLASSES">
      <p class="text-caption text-muted">{{ t('usage.analytics.savingsTitle') }}</p>
      <p :class="VALUE_CLASSES" class="text-ok">{{ formatPercent(data.savings.savingsPercent) }}</p>
      <p class="text-meta tabular-nums text-muted">
        {{ t('usage.analytics.savingsDetail', { amount: formatEstimatedUsd(data.savings.totalSavingsUsd), percent: data.savings.cacheHitPercent.toFixed(1) }) }}
      </p>
    </article>

    <article :class="CARD_CLASSES">
      <p class="text-caption text-muted">{{ t('usage.analytics.turnsAndTime') }}</p>
      <p :class="VALUE_CLASSES" class="text-ink">{{ integer.format(data.totals.turns) }}</p>
      <p class="text-meta tabular-nums text-muted">
        {{ t('usage.analytics.durationLabel', { duration: formatDurationMs(data.totals.durationMs) }) }}
        <template v-if="data.totals.fallbackTurns > 0">
          · {{ t('usage.analytics.fallbackCount', { count: data.totals.fallbackTurns }, data.totals.fallbackTurns) }}
        </template>
      </p>
    </article>
  </div>

  <div v-if="data.totals.unpricedTurns > 0" class="rounded-md border border-line bg-warn-soft px-3.5 py-2 text-caption text-warn-text">
    {{ t('usage.analytics.unpricedNoticePre', { count: data.totals.unpricedTurns }, data.totals.unpricedTurns) }}
    <strong>{{ t('usage.analytics.unpriced') }}</strong> {{ t('usage.analytics.unpricedNoticePost') }}
  </div>
</template>
