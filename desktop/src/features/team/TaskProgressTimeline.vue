<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { TaskCardSnapshot, TaskCardStage } from './taskCard/taskCardApi'
import { currentStage, doneStages, isStageFinished, stageProgress, type StageProgress } from './taskCard/taskRunView'

const props = defineProps<{
  card: TaskCardSnapshot
}>()

const { t } = useI18n()

const FULL_RAIL_PERCENT = 100
const DOT_CLASSES: Record<StageProgress, string> = {
  done: 'border-ok bg-ok text-bg shadow-xs',
  review: 'border-ok bg-ok-soft text-ok',
  running: 'border-accent bg-surface',
  waiting: 'border-warn bg-warn-soft',
  pending: 'border-line bg-surface hover:border-muted',
}

const progressLabels = computed((): Record<StageProgress, string> => ({
  done: t('team.turnPlan.stepCompleted'),
  review: t('backlog.columns.inReview'),
  running: t('team.turnPlan.stepInProgress'),
  waiting: t('taskCard.stageWaiting'),
  pending: t('team.turnPlan.stepPending'),
}))

const totalCount = computed(() => props.card.stages.length)
const finishedCount = computed(() => doneStages(props.card))
const isCompleted = computed(() => totalCount.value > 0 && finishedCount.value === totalCount.value)
const statusLabel = computed(() =>
  isCompleted.value ? t('team.turnPlan.statusCompleted') : t('team.turnPlan.statusActive'),
)

const railFillPercent = computed(() => {
  const current = currentStage(props.card)
  if (current === undefined) return FULL_RAIL_PERCENT
  const lastIndex = totalCount.value - 1
  if (lastIndex <= 0) return 0
  return Math.round((props.card.stages.indexOf(current) / lastIndex) * FULL_RAIL_PERCENT)
})

function stageTooltip(stage: TaskCardStage): string {
  return `${stage.title}\n${progressLabels.value[stageProgress(stage)]}`
}

function isActive(stage: TaskCardStage): boolean {
  const progress = stageProgress(stage)
  return progress === 'running' || progress === 'waiting'
}
</script>

<template>
  <section
    v-if="totalCount > 0"
    class="flex min-w-0 items-center justify-between gap-3 rounded-md border border-line bg-surface-2/60 px-3 py-1.5"
    :aria-label="t('team.taskProgressTitle')"
    :data-plan-status="isCompleted ? 'completed' : 'active'"
    data-testid="task-progress-timeline"
  >
    <div
      class="relative inline-flex shrink-0 items-center justify-center gap-1.5 px-0.5 pt-0.5 pb-1 text-center text-tiny font-semibold tracking-tight select-none"
      :class="isCompleted ? 'text-ok' : 'text-ink'"
    >
      <svg
        v-if="isCompleted"
        class="size-3.5 shrink-0 text-ok"
        viewBox="0 0 20 20"
        fill="none"
        aria-hidden="true"
      >
        <path
          d="M4.5 10.5 C6.5 13 8 14.5 8.8 15 C11 11.4 13.5 7.8 16 5.2"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      <svg
        v-else
        class="size-3.5 shrink-0 animate-[spin_3.2s_linear_infinite] text-accent motion-reduce:animate-none"
        viewBox="0 0 20 20"
        fill="none"
        aria-hidden="true"
      >
        <path
          d="M10 3.5 C13.8 3.7 16.4 6.5 16.2 10.2 C16 13.8 13.2 16.3 9.7 16.2 C6.4 16 4 13.4 3.9 10.1"
          stroke="currentColor"
          stroke-width="1.7"
          stroke-linecap="round"
        />
      </svg>
      <span class="leading-none">{{ statusLabel }}</span>
      <UiHandLine
        variant="underline"
        draw
        class="pointer-events-none absolute right-0 bottom-0 left-0 h-1.5"
        :class="isCompleted ? 'text-ok/70' : 'text-accent/70'"
      />
    </div>

    <div
      class="relative flex h-6 min-w-24 flex-1 items-center justify-between px-1.5"
      role="list"
      :aria-label="t('team.taskProgressTitle')"
    >
      <div
        class="pointer-events-none absolute right-3 left-3 top-1/2 h-0.5 -translate-y-1/2 overflow-hidden rounded-full bg-line"
        aria-hidden="true"
      >
        <div
          class="h-full rounded-full transition-[width,background-color] duration-400 ease-out motion-reduce:transition-none"
          :class="isCompleted ? 'bg-ok' : 'bg-accent'"
          :style="{ width: `${railFillPercent}%` }"
        />
      </div>

      <div
        v-for="stage in card.stages"
        :key="stage.id"
        role="listitem"
        class="relative z-10 flex items-center justify-center"
      >
        <UiTooltip :text="stageTooltip(stage)">
          <span
            tabindex="0"
            :aria-label="stageTooltip(stage)"
            class="relative inline-flex size-4 cursor-pointer items-center justify-center rounded-full border-2 transition-transform duration-200 ease-out hover:scale-125 motion-reduce:transition-none"
            :class="[INK_FOCUS_CLASSES, DOT_CLASSES[stageProgress(stage)]]"
            data-testid="task-progress-dot"
            :data-stage-progress="stageProgress(stage)"
          >
            <span
              v-if="isActive(stage)"
              class="pointer-events-none absolute -inset-1 animate-ping rounded-full bg-accent/30 motion-reduce:animate-none"
              aria-hidden="true"
            />
            <span
              v-if="isActive(stage)"
              class="size-1.5 rounded-full bg-accent"
              aria-hidden="true"
            />
            <svg
              v-else-if="isStageFinished(stage)"
              class="size-2.5"
              viewBox="0 0 12 12"
              fill="none"
              stroke="currentColor"
              stroke-width="2.2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M2.5 6.2 5 8.7 9.5 3.5" />
            </svg>
          </span>
        </UiTooltip>
      </div>
    </div>

    <span
      class="shrink-0 text-tiny font-medium tabular-nums text-muted"
      data-testid="task-progress-count"
    >
      {{ finishedCount }}/{{ totalCount }}
    </span>
  </section>
</template>
