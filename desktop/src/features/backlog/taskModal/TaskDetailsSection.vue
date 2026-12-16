<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../../team/AgentPortrait.vue'
import type { AgentItemUsage } from '../../team/itemUsage'
import { formatCostUsd, formatThinkingDuration } from '../../team/messageUsageFormat'
import { useItemUsage } from '../../team/useItemUsage'
import { useRoster } from '../../team/useRoster'
import { effectiveLastActivityAt, openQuestionsCount } from '../backlogFilters'
import { ORIGIN_LABEL } from '../backlogLabels'
import type { BacklogItem } from '../backlogTypes'
import CardBudgetPanel from './CardBudgetPanel.vue'
import TaskSettingsFields from './TaskSettingsFields.vue'
import { SECTION_HEADING_CLASSES } from './taskModalClasses'
import { useCardUsageSummary } from './useCardUsageSummary'

type DetailRow = [label: string, value: string | undefined]

const props = defineProps<{ item: BacklogItem; usageByAgent: readonly AgentItemUsage[] }>()

const { t, locale } = useI18n()
const roster = useRoster()
const usage = useItemUsage(() => props.item.id)
const cardUsage = useCardUsageSummary(() => props.item.id)
const showMore = ref(false)

function presentRows(rows: DetailRow[]): [string, string][] {
  return rows.filter((row): row is [string, string] => Boolean(row[1]))
}

const summaryRows = computed(() =>
  presentRows([
    [t('backlog.modal.detailCost'), usage.value.turns > 0 ? (formatCostUsd(usage.value.costUsd) ?? undefined) : undefined],
    [t('backlog.modal.detailTime'), usage.value.workMs > 0 ? (formatThinkingDuration(usage.value.workMs) ?? undefined) : undefined],
  ]),
)

function interactionsLabel(current: BacklogItem): string | undefined {
  const total = current.interactionCount ?? 0
  const open = openQuestionsCount(current)
  if (open > 0) return t('backlog.modal.detailInteractionsOpen', { total, open }, open)
  return total > 0 ? `${total}` : undefined
}

function lastActivityLabel(current: BacklogItem): string | undefined {
  const ms = effectiveLastActivityAt(current)
  if (ms === null) return undefined
  return new Date(ms).toLocaleString(locale.value, { dateStyle: 'short', timeStyle: 'short' })
}

const secondaryRows = computed(() => {
  const current = props.item
  return presentRows([
    [t('backlog.modal.detailType'), current.type === 'feature' ? t('backlog.modal.detailTypeFeature') : t('backlog.modal.detailTypeTask')],
    [t('backlog.modal.detailOpenedBy'), current.by],
    [t('backlog.modal.detailOrigin'), ORIGIN_LABEL[current.origin]],
    [t('backlog.modal.detailFeature'), current.feature],
    [t('backlog.modal.detailPriority'), current.priority],
    [t('backlog.modal.detailEstimate'), current.estimate],
    [t('backlog.modal.detailInteractions'), interactionsLabel(current)],
    [t('backlog.modal.detailLastActivity'), lastActivityLabel(current)],
  ])
})

const hasMore = computed(
  () => secondaryRows.value.length > 0 || props.usageByAgent.length > 0 || cardUsage.summary.value !== null,
)

function agentUsageLabel(entry: AgentItemUsage): string {
  return [
    entry.workMs > 0 ? formatThinkingDuration(entry.workMs) : null,
    entry.costUsd > 0 ? formatCostUsd(entry.costUsd) : null,
  ]
    .filter(Boolean)
    .join(' · ')
}
</script>

<template>
  <section>
    <h3 class="mb-1.5" :class="SECTION_HEADING_CLASSES">{{ t('backlog.modal.detailsHeading') }}</h3>
    <dl class="grid grid-cols-[auto_1fr] items-center gap-x-4 gap-y-1.5 text-caption">
      <TaskSettingsFields :item="item" />
      <template v-for="[label, value] in showMore ? [...summaryRows, ...secondaryRows] : summaryRows" :key="label">
        <dt class="text-muted">{{ label }}</dt>
        <dd class="wrap-break-word text-ink">{{ value }}</dd>
      </template>
    </dl>
    <button
      v-if="hasMore"
      type="button"
      class="mt-2 inline-flex cursor-pointer items-center gap-1 text-tiny font-medium text-muted transition-colors hover:text-ink"
      :aria-expanded="showMore"
      data-testid="task-details-more-toggle"
      @click="showMore = !showMore"
    >
      <span aria-hidden="true">{{ showMore ? '▾' : '▸' }}</span>
      <span>{{ showMore ? t('backlog.modal.lessDetails') : t('backlog.modal.moreDetails') }}</span>
    </button>
    <CardBudgetPanel
      v-if="showMore && cardUsage.summary.value"
      :item-id="item.id"
      :summary="cardUsage.summary.value"
      @saved="cardUsage.reload()"
    />
    <div v-if="showMore && usageByAgent.length > 0" class="mt-2 flex flex-col gap-1.5 border-t border-line/60 pt-2" data-testid="task-time-by-agent">
      <span class="text-tiny font-semibold text-muted">{{ t('backlog.modal.timeByAgent') }}</span>
      <ul class="flex flex-col gap-1">
        <li v-for="entry in usageByAgent" :key="entry.agent" class="flex items-center justify-between gap-2 text-caption">
          <span class="flex min-w-0 items-center gap-1.5 text-ink">
            <AgentPortrait :who="entry.agent" :size="16" />
            <span class="truncate">{{ roster.nameOf(entry.agent) }}</span>
          </span>
          <span class="shrink-0 font-mono text-tiny text-muted tabular-nums">{{ agentUsageLabel(entry) }}</span>
        </li>
      </ul>
    </div>
  </section>
</template>
