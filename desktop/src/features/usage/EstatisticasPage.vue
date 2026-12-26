<script setup lang="ts">
import { RefreshCw } from 'lucide-vue-next'
import { onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import { useProjects } from '../projects/useProjects'
import { useProviders } from '../providers/useProviders'
import { useRoster } from '../team/useRoster'
import AgentTokensPie from './analytics/AgentTokensPie.vue'
import AnalyticsDetailTables from './analytics/AnalyticsDetailTables.vue'
import AnalyticsFilters from './analytics/AnalyticsFilters.vue'
import AnalyticsSummaryCards from './analytics/AnalyticsSummaryCards.vue'
import ProviderDailyChart from './analytics/ProviderDailyChart.vue'
import TaskStatsSection from './analytics/TaskStatsSection.vue'
import TokensLineChart from './analytics/TokensLineChart.vue'
import { useUsageAnalytics } from './useUsageAnalytics'

const PAGE_CLASSES = `min-w-0 flex-1 overflow-y-auto ${PAGE_INSET_CLASSES}`
const SUMMARY_SKELETONS = 4

const { t } = useI18n()
const analytics = useUsageAnalytics()
const projects = useProjects()
const roster = useRoster()
const providers = useProviders()
const { data, loading, error, isEmpty } = storeToRefs(analytics)
const showDetailedTables = ref(false)

onMounted(async () => {
  await Promise.allSettled([
    projects.loaded ? Promise.resolve() : projects.load(),
    roster.agents.length > 0 ? Promise.resolve() : roster.load(),
    providers.providers.length > 0 ? Promise.resolve() : providers.load(),
    analytics.load(),
  ])
})
</script>

<template>
  <section :class="PAGE_CLASSES">
    <div class="flex min-w-0 flex-col gap-5">
      <UiPageHeader :title="t('usage.analytics.pageTitle')" :subtitle="t('usage.analytics.pageSubtitle')">
        <template #actions>
          <UiBadge status="lote" :label="t('usage.analytics.costBadge')" />
          <UiTooltip :text="loading ? t('usage.analytics.refreshing') : t('usage.analytics.refresh')">
            <button
              type="button"
              :disabled="loading"
              :aria-label="loading ? t('usage.analytics.refreshing') : t('usage.analytics.refresh')"
              :class="`grid size-7 shrink-0 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`"
              @click="analytics.load()"
            >
              <UiIcon :icon="RefreshCw" :size="14" :class="loading && 'animate-spin'" />
            </button>
          </UiTooltip>
        </template>
      </UiPageHeader>

      <AnalyticsFilters :loading="loading" />

      <div class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3.5 py-2 text-caption text-muted">
        <span>{{ data?.costDisclaimer ?? t('usage.analytics.costDisclaimerDefault') }}</span>
        <span v-if="data" class="tabular-nums text-meta">
          {{ data.range.from }} → {{ data.range.to }} ({{ data.range.timezone }}, {{ data.range.offset }}) · {{ t('usage.analytics.tableVersion') }}
          {{ data.pricingVersion }}
        </span>
      </div>

      <UiNotice v-if="error !== null" :text="error" @close="error = null" />

      <div v-if="loading && !data" class="flex flex-col gap-4">
        <div class="grid grid-cols-1 gap-3 @lg/page:grid-cols-2 @4xl/page:grid-cols-4">
          <UiSkeleton v-for="n in SUMMARY_SKELETONS" :key="n" type="card" />
        </div>
        <div class="grid grid-cols-1 gap-4 @3xl/page:grid-cols-2">
          <UiSkeleton type="card" />
          <UiSkeleton type="card" />
        </div>
      </div>

      <UiEmpty v-else-if="!loading && isEmpty" :title="t('usage.analytics.emptyTitle')" :text="t('usage.analytics.emptyText')" />

      <template v-else-if="data">
        <AnalyticsSummaryCards :data="data" />
        <div class="grid grid-cols-1 gap-4 @4xl/page:grid-cols-2">
          <ProviderDailyChart :data="data" />
          <AgentTokensPie :data="data" />
        </div>
        <TokensLineChart :days="data.daily" />
        <TaskStatsSection :rows="data.byTask" />

        <div class="flex items-center">
          <UiButton variant="quiet" size="sm" @press="showDetailedTables = !showDetailedTables">
            {{ showDetailedTables ? t('usage.analytics.hideDetails') : t('usage.analytics.showDetails') }}
          </UiButton>
        </div>
        <AnalyticsDetailTables v-if="showDetailedTables" :data="data" />
      </template>
    </div>
  </section>
</template>
