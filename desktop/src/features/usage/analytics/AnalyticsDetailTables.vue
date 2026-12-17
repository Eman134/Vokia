<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiTable from '../../../ui/UiTable.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { useRoster } from '../../team/useRoster'
import type { UsageAnalyticsResponse } from '../usageAnalyticsApi'
import { SECTION_CARD_CLASSES, SECTION_TITLE_CLASSES, UNPRICED_CELL_CLASSES } from './analyticsClasses'
import { agentColumns, agentRow, dailyColumns, dailyRow, modelColumns, modelRow } from './analyticsTables'
import { useIntegerFormat } from './useIntegerFormat'
import { useProviderLabel } from './useProviderLabel'

const NARROW_TABLE_MIN_WIDTH = 460
const WIDE_TABLE_MIN_WIDTH = 760

const props = defineProps<{ data: UsageAnalyticsResponse }>()

const { t } = useI18n()
const roster = useRoster()
const providerLabel = useProviderLabel()
const integer = useIntegerFormat()

const agentRows = computed(() => props.data.byAgent.map((row) => agentRow(row, roster.nameOf(row.agentId), integer.value)))
const modelRows = computed(() => props.data.byModel.map((row) => modelRow(row, providerLabel(row.providerId), integer.value)))
const dailyRows = computed(() => [...props.data.daily].reverse().map((row) => dailyRow(row, integer.value)))
</script>

<template>
  <div class="grid grid-cols-1 gap-4 @4xl/page:grid-cols-2">
    <section :class="SECTION_CARD_CLASSES">
      <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.byAgentTitle') }}</h2>
      <UiTable :columns="agentColumns(t)" :rows="agentRows" :min-width="NARROW_TABLE_MIN_WIDTH">
        <template #cell-agent="{ row }">
          <span class="inline-flex items-center gap-2 font-medium text-ink">
            <AgentPortrait :who="String(row.agentId)" :size="20" class="shrink-0" />
            <span>{{ row.agent }}</span>
          </span>
        </template>
        <template #cell-cost="{ row }">
          <span :class="row.unpriced ? UNPRICED_CELL_CLASSES : ''">{{ row.cost }}</span>
        </template>
      </UiTable>
    </section>

    <section :class="SECTION_CARD_CLASSES">
      <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.byModelTitle') }}</h2>
      <UiTable :columns="modelColumns(t)" :rows="modelRows" :min-width="NARROW_TABLE_MIN_WIDTH">
        <template #cell-model="{ row }">
          <div class="flex flex-col">
            <span class="font-medium text-ink">{{ row.model }}</span>
            <span class="text-tiny text-muted">{{ row.provider }}</span>
          </div>
        </template>
        <template #cell-cost="{ row }">
          <span :class="row.unpriced ? UNPRICED_CELL_CLASSES : ''">{{ row.cost }}</span>
        </template>
      </UiTable>
    </section>
  </div>

  <section :class="SECTION_CARD_CLASSES">
    <div class="flex flex-wrap items-baseline justify-between gap-2">
      <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.dailyTableTitle') }}</h2>
      <span class="text-meta text-muted">{{ t('usage.analytics.dailyTableMeta', { badge: t('usage.analytics.costBadge') }) }}</span>
    </div>
    <UiTable :columns="dailyColumns(t)" :rows="dailyRows" :min-width="WIDE_TABLE_MIN_WIDTH">
      <template #cell-cost="{ row }">
        <span :class="row.unpriced ? UNPRICED_CELL_CLASSES : ''">{{ row.cost }}</span>
      </template>
    </UiTable>
  </section>
</template>
