<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { TaskCardSnapshot } from './taskCard/taskCardApi'
import { ENDED_PHASES } from './taskCard/taskCardApi'
import { stageProgress, type StageProgress } from './taskCard/taskRunView'
import { useBacklog } from '../backlog/useBacklog'
import { useItemPlan } from '../backlog/useItemPlan'
import { breakdownOf } from '../backlog/planBreakdown'
import { parseProposal } from '../backlog/planProposal'
import { stagesOf } from '../artifacts/planProgress'
import { useTurnPlans } from './useTurnPlans'

interface TimelineStep {
  id: string
  title: string
  progress: StageProgress
}

const props = defineProps<{
  card: TaskCardSnapshot
}>()

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const turnPlans = useTurnPlans()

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

const timelineSteps = computed<TimelineStep[]>(() => {
  if (props.card.stages.length > 0) {
    return props.card.stages.map((stage) => ({
      id: stage.id,
      title: stage.title,
      progress: stageProgress(stage),
    }))
  }

  const itemId = props.card.execution.itemId
  const live = !ENDED_PHASES.has(props.card.phase)

  // Fallback 1: live TurnPlan emitted by an active agent working on this card
  for (const activeAgent of props.card.active) {
    const planEntry = turnPlans.livePlanOf(activeAgent.agent, itemId)
    if (planEntry && planEntry.plan.steps.length > 0) {
      return planEntry.plan.steps.map((step) => ({
        id: step.id,
        title: step.status === 'in_progress' && step.activeText ? step.activeText : step.text,
        progress:
          step.status === 'completed'
            ? 'done'
            : step.status === 'in_progress'
              ? 'running'
              : 'pending',
      }))
    }
  }

  const item = backlog.items.find((entry) => entry.id === itemId)
  if (!item) return []

  // Fallback 2: PlanBreakdown micro-tasks
  const plan = itemPlan.planOf(itemId)
  if (plan.proposal) {
    const parsed = parseProposal(plan.proposal)
    const breakdown = breakdownOf(item, parsed, stagesOf(backlog.items, itemId))
    if (breakdown.steps.length > 0) {
      return breakdown.steps.map((step) => ({
        id: step.id,
        title: step.title,
        progress:
          step.status === 'concluído'
            ? 'done'
            : step.status === 'em revisão'
              ? 'review'
              : step.status === 'em andamento'
                ? 'running'
                : 'pending',
      }))
    }
  }

  // Fallback 3: Acceptance criteria on the card
  if (item.criteria && item.criteria.length > 0) {
    let firstOpenSeen = false
    return item.criteria.map((criterion) => {
      if (criterion.done) {
        return { id: criterion.id, title: criterion.text, progress: 'done' as const }
      }
      const isCurrent = live && !firstOpenSeen
      firstOpenSeen = true
      return {
        id: criterion.id,
        title: criterion.text,
        progress: isCurrent ? ('running' as const) : ('pending' as const),
      }
    })
  }

  return []
})

const totalCount = computed(() => timelineSteps.value.length)
const finishedCount = computed(
  () => timelineSteps.value.filter((step) => step.progress === 'done' || step.progress === 'review').length,
)
const isCompleted = computed(() => totalCount.value > 0 && finishedCount.value === totalCount.value)
const statusLabel = computed(() =>
  isCompleted.value ? t('team.turnPlan.statusCompleted') : t('team.turnPlan.statusActive'),
)

const railFillPercent = computed(() => {
  const current = timelineSteps.value.find((step) => step.progress === 'running' || step.progress === 'waiting')
    ?? timelineSteps.value.find((step) => step.progress === 'pending')
  if (current === undefined) return FULL_RAIL_PERCENT
  const lastIndex = totalCount.value - 1
  if (lastIndex <= 0) return 0
  return Math.round((timelineSteps.value.indexOf(current) / lastIndex) * FULL_RAIL_PERCENT)
})

function stageTooltip(step: TimelineStep): string {
  return `${step.title}\n${progressLabels.value[step.progress]}`
}

function isActive(step: TimelineStep): boolean {
  return step.progress === 'running' || step.progress === 'waiting'
}

function isStepFinished(step: TimelineStep): boolean {
  return step.progress === 'done' || step.progress === 'review'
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
        v-for="stage in timelineSteps"
        :key="stage.id"
        role="listitem"
        class="relative z-10 flex items-center justify-center"
      >
        <UiTooltip :text="stageTooltip(stage)">
          <span
            tabindex="0"
            :aria-label="stageTooltip(stage)"
            class="relative inline-flex size-4 cursor-pointer items-center justify-center rounded-full border-2 transition-transform duration-200 ease-out hover:scale-125 motion-reduce:transition-none"
            :class="[INK_FOCUS_CLASSES, DOT_CLASSES[stage.progress]]"
            data-testid="task-progress-dot"
            :data-stage-progress="stage.progress"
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
              v-else-if="isStepFinished(stage)"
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
