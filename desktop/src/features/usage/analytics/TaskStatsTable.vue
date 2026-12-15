<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiTable from '../../../ui/UiTable.vue'
import { UNPRICED_CELL_CLASSES } from './analyticsClasses'
import { NO_VALUE } from './analyticsFormat'
import { taskColumns, taskRow } from './analyticsTables'
import type { EnrichedTask } from './taskStats'
import { useIntegerFormat } from './useIntegerFormat'

const TABLE_MIN_WIDTH = 760

const props = defineProps<{ tasks: readonly EnrichedTask[] }>()

const { t } = useI18n()
const integer = useIntegerFormat()
const columns = computed(() => taskColumns(t))
const rows = computed(() => props.tasks.map((task) => taskRow(task, integer.value, t)))
</script>

<template>
  <UiTable v-if="rows.length > 0" :columns="columns" :rows="rows" :min-width="TABLE_MIN_WIDTH">
    <template #cell-task="{ row }">
      <div class="flex min-w-0 flex-col">
        <div class="flex items-center gap-1.5">
          <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-semibold text-muted">{{ row.code }}</span>
          <span class="truncate font-medium text-ink">{{ row.title }}</span>
        </div>
        <span v-if="row.project" class="text-tiny text-muted">{{ row.project }}</span>
      </div>
    </template>
    <template #cell-effort="{ row }">
      <span
        class="inline-flex items-center gap-1 rounded-sm border px-1.5 py-0.5 font-mono text-tiny font-semibold"
        :class="String(row.effortBadgeClass)"
        :title="row.effortEstimated ? t('usage.analytics.effortEstimatedTitle') : t('usage.analytics.effortDefinedTitle')"
      >
        Fib {{ row.effortLevel }} · {{ row.effortLabel }}{{ row.effortEstimated ? ` ${t('usage.analytics.estSuffix')}` : '' }}
      </span>
    </template>
    <template #cell-comparison="{ row }">
      <div class="flex items-center justify-end gap-1.5 tabular-nums">
        <span class="text-muted">{{ row.humanDuration }} →</span>
        <span class="font-medium text-ink">{{ row.duration }}</span>
        <span v-if="row.speedup !== NO_VALUE" class="rounded-sm bg-surface-2 px-1 py-0.5 font-mono text-tiny font-semibold text-ok">{{ row.speedup }}</span>
      </div>
    </template>
    <template #cell-tokens="{ row }">
      <div class="flex flex-col items-end">
        <span class="font-medium text-ink">{{ row.tokens }}</span>
        <span class="text-tiny text-muted">{{ row.tokensDetail }}</span>
      </div>
    </template>
    <template #cell-cost="{ row }">
      <span :class="row.unpriced ? UNPRICED_CELL_CLASSES : ''">{{ row.cost }}</span>
    </template>
  </UiTable>
  <p v-else class="text-caption text-muted">{{ t('usage.analytics.noTasksInPeriod') }}</p>
</template>
