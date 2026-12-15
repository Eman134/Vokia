<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../../ui/UiSegmented.vue'
import type { FibonacciEffort } from '../../backlog/effort'
import { useProjects } from '../../projects/useProjects'
import type { TaskBreakdown } from '../usageAnalyticsApi'
import { SECTION_CARD_CLASSES, SECTION_TITLE_CLASSES } from './analyticsClasses'
import { formatSpeedup } from './analyticsFormat'
import TaskBarsChart from './TaskBarsChart.vue'
import TaskEffortChart from './TaskEffortChart.vue'
import TaskStatsTable from './TaskStatsTable.vue'
import { enrichTasks, summarizeTasks, type TaskChartMetric, type TaskChartMode } from './taskStats'

const props = defineProps<{ rows: readonly TaskBreakdown[] }>()

const { t } = useI18n()
const projects = useProjects()
const mode = ref<TaskChartMode>('effort')
const metric = ref<TaskChartMetric>('human_vs_ai')
const effortFilter = ref<FibonacciEffort | null>(null)

const modeOptions = computed((): { label: string; value: TaskChartMode }[] => [
  { label: t('usage.analytics.modeEffort'), value: 'effort' },
  { label: t('usage.analytics.modeByTask'), value: 'tasks' },
])
const metricOptions = computed((): { label: string; value: TaskChartMetric }[] => [
  { label: t('usage.analytics.metricHumanVsAi'), value: 'human_vs_ai' },
  { label: t('usage.analytics.metricTokens'), value: 'tokens' },
  { label: t('usage.analytics.metricAiTime'), value: 'duration' },
])

function projectName(projectId: number | null): string | null {
  return projectId === null ? null : (projects.projects.find((p) => p.id === projectId)?.name ?? null)
}

const tasks = computed(() => enrichTasks(props.rows, projectName))
const summary = computed(() => summarizeTasks(tasks.value))
const tableTasks = computed(() =>
  effortFilter.value === null ? tasks.value : tasks.value.filter((task) => task.effort.level === effortFilter.value),
)
</script>

<template>
  <section :class="SECTION_CARD_CLASSES">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 :class="SECTION_TITLE_CLASSES">{{ t('usage.analytics.tasksStatsTitle') }}</h2>
        <p class="text-meta text-muted">{{ t('usage.analytics.tasksStatsSubtitle') }}</p>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <div v-if="summary.count > 0" class="flex flex-wrap items-center gap-2 text-meta tabular-nums text-muted">
          <span>{{ t('usage.analytics.taskCount', { count: summary.count }, summary.count) }}</span>
          <span>· {{ t('usage.analytics.humanEst') }} <strong class="text-ink">{{ summary.totalHumanDuration }}</strong></span>
          <span>{{ t('usage.analytics.vsAi') }} <strong class="text-ok">{{ summary.totalDuration }}</strong></span>
          <span v-if="summary.speedup !== null" class="rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-semibold text-ok">
            {{ t('usage.analytics.faster', { speedup: formatSpeedup(summary.speedup) }) }}
          </span>
          <span>· {{ t('usage.analytics.avgRate', { rate: summary.avgRate }) }}</span>
        </div>
        <template v-if="tasks.length > 0">
          <UiSegmented v-model="mode" :options="modeOptions" :label="t('usage.analytics.taskChartModeAria')" />
          <UiSegmented v-model="metric" :options="metricOptions" :label="t('usage.analytics.taskChartMetricAria')" />
        </template>
      </div>
    </div>

    <div v-if="tasks.length > 0" class="rounded-md border border-line bg-surface-2/40 p-3.5">
      <TaskEffortChart
        v-if="mode === 'effort'"
        :tasks="tasks"
        :metric="metric"
        :selected="effortFilter"
        @select="effortFilter = $event"
      />
      <TaskBarsChart v-else :tasks="tasks" :metric="metric" />
    </div>

    <TaskStatsTable :tasks="tableTasks" />
  </section>
</template>
