<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { TurnPlan, TurnPlanStep, TurnPlanStepStatus } from './events'
import type { TurnPlanCardStatus } from './useTurnPlans'

const props = defineProps<{
  plan: TurnPlan
  status: TurnPlanCardStatus
}>()

const { t } = useI18n()

const STEP_STATUS_LABELS = computed((): Record<TurnPlanStepStatus, string> => ({
  pending: t('team.turnPlan.stepPending'),
  in_progress: t('team.turnPlan.stepInProgress'),
  completed: t('team.turnPlan.stepCompleted'),
}))

const totalCount = computed(() => props.plan.steps.length)
const completedCount = computed(
  () => props.plan.steps.filter((step) => step.status === 'completed').length,
)
const isCompleted = computed(
  () => props.status === 'completed' || (totalCount.value > 0 && completedCount.value === totalCount.value),
)

const statusLabel = computed(() =>
  isCompleted.value ? t('team.turnPlan.statusCompleted') : t('team.turnPlan.statusActive'),
)

const railFillPercent = computed(() => {
  const total = totalCount.value
  if (total <= 1) return isCompleted.value ? 100 : 0
  if (isCompleted.value) return 100

  const inProgressIndex = props.plan.steps.findIndex((step) => step.status === 'in_progress')
  const lastCompletedIndex = props.plan.steps.reduce(
    (last, step, index) => (step.status === 'completed' ? index : last),
    0,
  )
  const reachedIndex = inProgressIndex >= 0 ? Math.max(inProgressIndex, lastCompletedIndex) : lastCompletedIndex
  return Math.min(100, Math.round((reachedIndex / (total - 1)) * 100))
})

function stepDisplayText(step: TurnPlanStep): string {
  if (step.status === 'in_progress' && step.activeText && step.activeText.trim() !== '') {
    return step.activeText
  }
  return step.text
}

function stepTooltip(step: TurnPlanStep): string {
  return `${stepDisplayText(step)}\n${STEP_STATUS_LABELS.value[step.status]}`
}
</script>

<template>
  <section
    v-if="plan.steps.length > 0"
    class="flex min-w-0 items-center justify-between gap-3 rounded-md border border-line bg-surface-2/60 px-3 py-1.5"
    :aria-label="t('team.taskProgressTitle')"
    :data-plan-status="status"
    data-testid="task-progress-timeline"
  >
    <!-- Status estilo Excalidraw (discreto, centralizado, sem tag fechada) -->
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

    <!-- Trilha horizontal com pontinhos de timeline -->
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
        v-for="(step, index) in plan.steps"
        :key="step.id ?? `${index}-${step.text}`"
        role="listitem"
        class="relative z-10 flex items-center justify-center"
      >
        <UiTooltip :text="stepTooltip(step)">
          <span
            tabindex="0"
            :aria-label="stepTooltip(step)"
            class="relative inline-flex size-4 cursor-pointer items-center justify-center rounded-full border-2 transition-transform duration-200 ease-out hover:scale-125 motion-reduce:transition-none"
            :class="[
              INK_FOCUS_CLASSES,
              step.status === 'completed'
                ? 'border-ok bg-ok text-bg shadow-xs'
                : step.status === 'in_progress'
                  ? 'border-accent bg-surface'
                  : 'border-line bg-surface hover:border-muted',
            ]"
            data-testid="task-progress-dot"
            :data-step-status="step.status"
          >
            <span
              v-if="step.status === 'in_progress'"
              class="pointer-events-none absolute -inset-1 animate-ping rounded-full bg-accent/30 motion-reduce:animate-none"
              aria-hidden="true"
            />
            <span
              v-if="step.status === 'in_progress'"
              class="size-1.5 rounded-full bg-accent"
              aria-hidden="true"
            />
            <svg
              v-else-if="step.status === 'completed'"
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

    <!-- Apenas contagem de etapas (sem porcentagem) -->
    <span
      class="shrink-0 text-tiny font-medium tabular-nums text-muted"
      data-testid="task-progress-count"
    >
      {{ completedCount }}/{{ totalCount }}
    </span>
  </section>
</template>
