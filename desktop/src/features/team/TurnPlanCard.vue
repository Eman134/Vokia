<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Agent, TurnPlan, TurnPlanStep, TurnPlanStepStatus } from './events'
import { useTurnPlans, type TurnPlanCardStatus } from './useTurnPlans'
import { useRequests } from './useRequests'
import { useFeed } from './useFeed'
import { useNavigation } from '../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const props = defineProps<{
  plan: TurnPlan
  status: TurnPlanCardStatus
  compact?: boolean
  title?: string
  defaultOpen?: boolean
  projectId?: number
  agent?: Agent
  cardId?: string
}>()

const { t } = useI18n()
const turnPlans = useTurnPlans()
const requests = useRequests()
const feed = useFeed()
const navigation = useNavigation()

const STATUS_LABELS = computed((): Record<TurnPlanCardStatus, string> => ({
  active: t('team.turnPlan.statusActive'),
  completed: t('team.turnPlan.statusCompleted'),
  partial: t('team.turnPlan.statusPartial'),
  replaced: t('team.turnPlan.statusReplaced'),
}))
const STEP_STATUS_SR = computed((): Record<TurnPlanStepStatus, string> => ({
  pending: t('team.turnPlan.stepPending'),
  in_progress: t('team.turnPlan.stepInProgress'),
  completed: t('team.turnPlan.stepCompleted'),
}))

const CARD_CLASSES = 'flex min-w-0 flex-col rounded-md border border-line bg-surface'
const CARD_REPLACED_CLASSES = 'flex min-w-0 flex-col rounded-md border border-line/70 bg-surface-2/50'
const HEADER_BUTTON_CLASSES = `flex w-full cursor-pointer items-center justify-between gap-2 text-left transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`
const BADGE_BASE_CLASSES = 'shrink-0 rounded-sm px-1.5 py-0.5 text-tiny font-medium'
const BADGE_CLASSES: Record<TurnPlanCardStatus, string> = {
  active: `${BADGE_BASE_CLASSES} bg-accent-soft text-accent`,
  completed: `${BADGE_BASE_CLASSES} bg-ok-soft text-ok`,
  partial: `${BADGE_BASE_CLASSES} bg-warn-soft text-warn-text`,
  replaced: `${BADGE_BASE_CLASSES} bg-surface-2 text-muted`,
}
const STEP_ROW_BASE_CLASSES = 'flex min-w-0 items-start gap-2 rounded-sm px-1.5 py-1 text-caption'
const STEP_ROW_ACTIVE_CLASSES = `${STEP_ROW_BASE_CLASSES} bg-accent-soft text-ink font-medium`
const STEP_ROW_COMPLETED_CLASSES = `${STEP_ROW_BASE_CLASSES} text-muted`
const STEP_ROW_PENDING_CLASSES = `${STEP_ROW_BASE_CLASSES} text-muted`

const open = ref(props.defaultOpen ?? props.status !== 'replaced')
const listId = useId()
const editing = ref(false)
const saving = ref(false)
const draftSteps = ref<TurnPlanStep[]>([])
const newStepText = ref('')

const canEdit = computed(
  () => props.status === 'active' && Boolean(props.agent) && props.projectId !== undefined,
)

function startEdit(): void {
  if (!canEdit.value) return
  draftSteps.value = props.plan.steps.map((step) => ({ ...step }))
  newStepText.value = ''
  editing.value = true
  open.value = true
}

function cancelEdit(): void {
  editing.value = false
  draftSteps.value = []
  newStepText.value = ''
}

function addPendingStep(): void {
  const text = newStepText.value.trim()
  if (!text) return
  draftSteps.value.push({
    id: `manual-${Date.now()}-${draftSteps.value.length + 1}`,
    text,
    status: 'pending',
  })
  newStepText.value = ''
}

function removePendingStep(index: number): void {
  const target = draftSteps.value[index]
  if (!target || target.status !== 'pending') return
  draftSteps.value.splice(index, 1)
}

function movePendingStep(index: number, delta: -1 | 1): void {
  const nextIndex = index + delta
  const current = draftSteps.value[index]
  const neighbor = draftSteps.value[nextIndex]
  if (!current || !neighbor || current.status !== 'pending' || neighbor.status !== 'pending') return
  const copy = [...draftSteps.value]
  copy[index] = neighbor
  copy[nextIndex] = current
  draftSteps.value = copy
}

async function saveAndSteer(): Promise<void> {
  if (!props.agent || props.projectId === undefined || saving.value) return
  const cleaned = draftSteps.value
    .map((step) => ({ ...step, text: step.text.trim() }))
    .filter((step) => step.text.length > 0)
  if (cleaned.length === 0) return
  saving.value = true
  try {
    turnPlans.updateSteps(props.projectId, props.agent, cleaned)
    const pendingLines = cleaned
      .filter((step) => step.status === 'pending')
      .map((step, idx) => `${idx + 1}. ${step.text}`)
    const steerText =
      pendingLines.length > 0
        ? `[Plano do turno ajustado pelo usuário]\nSiga esta ordem atualizada para os passos pendentes:\n${pendingLines.join('\n')}`
        : `[Plano do turno ajustado pelo usuário]\nTodos os passos pendentes foram removidos; finalize o turno com segurança.`
    feed.notify(t('team.turnPlan.steeredNote'))
    editing.value = false
    await requests.send(steerText, props.agent, {
      projectId: props.projectId,
      itemId: props.cardId ?? undefined,
      userAuthored: true,
    })
  } finally {
    saving.value = false
  }
}

watch(
  () => props.status,
  (next) => {
    if (next === 'replaced') {
      open.value = false
    }
  },
)

const totalCount = computed(() => props.plan.steps.length)
const completedCount = computed(
  () => props.plan.steps.filter((step) => step.status === 'completed').length,
)
const progressPercent = computed(() =>
  totalCount.value > 0 ? Math.round((completedCount.value / totalCount.value) * 100) : 0,
)
const progressLabel = computed(
  () => t('team.turnPlan.progress', { done: completedCount.value, total: totalCount.value }),
)
const titleText = computed(() =>
  props.status === 'replaced' ? t('team.turnPlan.replacedTitle') : (props.title ?? t('team.turnPlan.title')),
)
const progressBarFillClasses = computed(() =>
  props.status === 'completed' ? 'bg-ok' : 'bg-accent',
)

function stepDisplayText(step: TurnPlanStep): string {
  if (step.status === 'in_progress' && step.activeText && step.activeText.trim() !== '') {
    return step.activeText
  }
  return step.text
}

function stepRowClasses(status: TurnPlanStepStatus): string {
  if (status === 'in_progress') return STEP_ROW_ACTIVE_CLASSES
  if (status === 'completed') return STEP_ROW_COMPLETED_CLASSES
  return STEP_ROW_PENDING_CLASSES
}
</script>

<template>
  <section
    v-if="plan.steps.length > 0"
    :class="[status === 'replaced' ? CARD_REPLACED_CLASSES : CARD_CLASSES, compact ? 'max-w-full' : 'max-w-xl']"
    :data-plan-status="status"
    data-testid="turn-plan-card"
  >
    <button
      type="button"
      :class="[HEADER_BUTTON_CLASSES, compact ? 'px-2.5 py-1.5 rounded-md' : 'px-3 py-2 rounded-md']"
      :aria-expanded="open"
      :aria-controls="listId"
      data-testid="turn-plan-toggle"
      @click="open = !open"
    >
      <span class="flex min-w-0 items-center gap-2">
        <svg
          class="size-3.5 shrink-0 text-muted"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M3 4.5h10" />
          <path d="M3 8h7" />
          <path d="M3 11.5h5" />
          <path d="m10.5 11 1.2 1.2 2.3-2.4" />
        </svg>
        <span class="truncate text-caption font-semibold text-ink">{{ titleText }}</span>
        <span :class="BADGE_CLASSES[status]">{{ STATUS_LABELS[status] }}</span>
      </span>
      <span class="flex shrink-0 items-center gap-2 text-small text-muted tabular-nums">
        <span data-testid="turn-plan-progress">{{ progressLabel }}</span>
        <span aria-hidden="true">{{ open ? '▾' : '▸' }}</span>
      </span>
    </button>

    <div v-if="open" :id="listId" :class="['flex flex-col gap-2 border-t border-line', compact ? 'px-2.5 py-2' : 'px-3 py-2.5']">
      <div class="h-1 w-full overflow-hidden rounded-full bg-surface-2" aria-hidden="true">
        <div
          class="h-full rounded-full transition-[width] duration-200 motion-reduce:transition-none"
          :class="progressBarFillClasses"
          :style="{ width: `${progressPercent}%` }"
        />
      </div>
      <p v-if="plan.explanation" class="wrap-break-word text-small text-muted">
        {{ plan.explanation }}
      </p>
      <div v-if="!editing && (canEdit || cardId)" class="flex flex-wrap items-center justify-end gap-2">
        <button
          v-if="cardId"
          type="button"
          class="cursor-pointer text-tiny text-muted hover:text-accent"
          data-testid="turn-plan-open-card"
          @click="navigation.openCard(cardId)"
        >
          {{ t('team.turnPlan.openCardPlan') }}
        </button>
        <button
          v-if="canEdit"
          type="button"
          class="cursor-pointer rounded-sm border border-line bg-surface-2 px-2 py-0.5 text-tiny font-medium text-ink hover:border-accent hover:text-accent"
          data-testid="turn-plan-edit"
          @click="startEdit"
        >
          {{ t('team.turnPlan.edit') }}
        </button>
      </div>
      <ol v-if="!editing" class="flex flex-col gap-0.5" data-testid="turn-plan-steps">
        <li
          v-for="step in plan.steps"
          :key="step.id"
          :class="stepRowClasses(step.status)"
          :data-step-status="step.status"
        >
          <!-- Formas distintas além da cor: concluída = círculo preenchido com ✓; em andamento = anel duplo com centro ativo; pendente = círculo vazado tracejado. -->
          <span class="mt-0.5 flex size-4 shrink-0 items-center justify-center" :aria-label="STEP_STATUS_SR[step.status]">
            <svg
              v-if="step.status === 'completed'"
              class="size-3.5 text-ok"
              viewBox="0 0 16 16"
              fill="none"
              aria-hidden="true"
            >
              <circle cx="8" cy="8" r="6.5" fill="currentColor" />
              <path
                d="M5.2 8.2 7.1 10.1 11 6"
                stroke="var(--color-accent-ink)"
                stroke-width="1.6"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
            <svg
              v-else-if="step.status === 'in_progress'"
              class="size-3.5 text-accent"
              viewBox="0 0 16 16"
              fill="none"
              aria-hidden="true"
            >
              <circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.5" />
              <circle cx="8" cy="8" r="2.7" fill="currentColor" class="animate-pulse motion-reduce:animate-none" />
            </svg>
            <svg
              v-else
              class="size-3.5 text-faint"
              viewBox="0 0 16 16"
              fill="none"
              aria-hidden="true"
            >
              <circle
                cx="8"
                cy="8"
                r="5.5"
                stroke="currentColor"
                stroke-width="1.4"
                stroke-dasharray="2.4 2"
              />
            </svg>
          </span>
          <span
            class="wrap-break-word min-w-0 flex-1"
            :class="step.status === 'completed' ? 'line-through decoration-line' : ''"
          >
            {{ stepDisplayText(step) }}
          </span>
        </li>
      </ol>

      <div v-else class="flex flex-col gap-2" data-testid="turn-plan-editor">
        <ol class="flex flex-col gap-1.5">
          <li
            v-for="(step, idx) in draftSteps"
            :key="step.id"
            :class="stepRowClasses(step.status)"
          >
            <span class="w-4 shrink-0 text-tiny text-faint tabular-nums">{{ idx + 1 }}.</span>
            <input
              v-if="step.status === 'pending'"
              v-model="step.text"
              type="text"
              class="min-w-0 flex-1 rounded-sm border border-line bg-surface px-2 py-1 text-caption text-ink outline-none focus:border-accent"
            />
            <span
              v-else
              class="min-w-0 flex-1 opacity-70"
              :class="step.status === 'completed' ? 'line-through decoration-line' : ''"
            >
              {{ stepDisplayText(step) }}
            </span>
            <div v-if="step.status === 'pending'" class="flex shrink-0 items-center gap-1">
              <button
                type="button"
                class="cursor-pointer rounded-sm border border-line px-1.5 py-0.5 text-tiny text-muted hover:text-ink disabled:opacity-40"
                :disabled="idx === 0 || draftSteps[idx - 1]?.status !== 'pending'"
                @click="movePendingStep(idx, -1)"
              >
                ↑
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-sm border border-line px-1.5 py-0.5 text-tiny text-muted hover:text-ink disabled:opacity-40"
                :disabled="idx === draftSteps.length - 1 || draftSteps[idx + 1]?.status !== 'pending'"
                @click="movePendingStep(idx, 1)"
              >
                ↓
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-sm border border-line px-1.5 py-0.5 text-tiny text-danger hover:bg-danger/10 focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
                :aria-label="t('common.delete')"
                :title="t('common.delete')"
                @click="removePendingStep(idx)"
              >
                ×
              </button>
            </div>
          </li>
        </ol>

        <div class="flex gap-1.5">
          <input
            v-model="newStepText"
            type="text"
            class="min-w-0 flex-1 rounded-sm border border-line bg-surface px-2 py-1 text-caption text-ink outline-none focus:border-accent"
            :placeholder="t('team.turnPlan.newStepPlaceholder')"
            @keydown.enter.prevent="addPendingStep"
          />
          <button
            type="button"
            class="cursor-pointer rounded-sm border border-line bg-surface-2 px-2 py-1 text-tiny font-medium text-ink hover:border-accent"
            @click="addPendingStep"
          >
            + {{ t('team.turnPlan.addStep') }}
          </button>
        </div>

        <div class="flex items-center justify-end gap-2">
          <button
            type="button"
            class="cursor-pointer px-2 py-1 text-tiny text-muted hover:text-ink"
            @click="cancelEdit"
          >
            {{ t('team.turnPlan.cancel') }}
          </button>
          <button
            type="button"
            class="cursor-pointer rounded-sm bg-accent px-2.5 py-1 text-tiny font-medium text-accent-ink disabled:opacity-50"
            :disabled="saving"
            data-testid="turn-plan-save"
            @click="saveAndSteer"
          >
            {{ t('team.turnPlan.saveAndSteer') }}
          </button>
        </div>
      </div>
    </div>
  </section>
</template>
