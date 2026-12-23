<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, ListTodo, Plus, X } from 'lucide-vue-next'
import { useNavigation } from '../../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { stagesOf } from '../../artifacts/planProgress'
import { breakdownOf } from '../../backlog/planBreakdown'
import { parseProposal } from '../../backlog/planProposal'
import { useBacklog } from '../../backlog/useBacklog'
import { useItemPlan } from '../../backlog/useItemPlan'
import { parseEphemeralActivity } from '../../workHub/ephemeral/ephemeralTurnState'
import { useEphemeral } from '../../workHub/ephemeral/useEphemeral'
import { ENDED_PHASES, type TaskCardSnapshot } from '../taskCard/taskCardApi'
import { stageProgress, type StageProgress } from '../taskCard/taskRunView'
import { useTurnPlans } from '../useTurnPlans'
import { useThreadSteps, type ThreadStepItem } from './useThreadSteps'

const MAX_INLINE_DOTS = 8
const DOT_CLASSES: Record<StageProgress, string> = {
  done: 'border-ok bg-ok text-bg',
  review: 'border-ok bg-ok-soft text-ok',
  running: 'border-accent bg-accent motion-safe:animate-pulse',
  waiting: 'border-warn bg-warn-soft',
  pending: 'border-muted/60 bg-transparent',
}

const props = defineProps<{
  card?: TaskCardSnapshot | null
  roomId?: string | null
}>()

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const turnPlans = useTurnPlans()
const ephemeral = useEphemeral()
const navigation = useNavigation()
const threadSteps = useThreadSteps()

const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)
const newStepTitle = ref('')

const itemId = computed(() => props.card?.execution.itemId ?? null)
const threadKey = computed(() => {
  if (props.roomId) return `room:${props.roomId}`
  if (itemId.value) return `card:${itemId.value}`
  return 'conversation:default'
})

const cardItem = computed(() =>
  itemId.value ? (backlog.items.find((entry) => entry.id === itemId.value) ?? null) : null,
)
const criteria = computed(() => cardItem.value?.criteria ?? [])
const criteriaDone = computed(() => criteria.value.filter((c) => c.done).length)

const baseSteps = computed<ThreadStepItem[]>(() => {
  const card = props.card
  if (card && itemId.value) {
    const live = !ENDED_PHASES.has(card.phase)
    if (card.stages.length > 0) {
      const mapped: ThreadStepItem[] = card.stages.map((stage) => ({
        id: stage.id,
        title: stage.title,
        progress: stageProgress(stage),
        source: 'card',
      }))
      if (live && !mapped.some((s) => s.progress === 'running' || s.progress === 'waiting')) {
        const firstOpen = mapped.find((s) => s.progress === 'pending')
        if (firstOpen) firstOpen.progress = 'running'
      }
      return mapped
    }
    for (const activeAgent of card.active) {
      const planEntry = turnPlans.livePlanOf(activeAgent.agent, itemId.value)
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
          source: 'plan',
        }))
      }
    }
    const item = cardItem.value
    if (item) {
      const plan = itemPlan.planOf(itemId.value)
      if (plan.proposal) {
        const parsed = parseProposal(plan.proposal)
        const breakdown = breakdownOf(item, parsed, stagesOf(backlog.items, itemId.value))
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
            source: 'card',
          }))
        }
      }
    }
    return []
  }

  if (props.roomId) {
    const livePlan = ephemeral.pendingOf(props.roomId)?.activity?.plan
    if (livePlan && livePlan.steps.length > 0) {
      return livePlan.steps.map((step) => ({
        id: step.id,
        title: step.status === 'in_progress' && step.activeText ? step.activeText : step.text,
        progress:
          step.status === 'completed'
            ? 'done'
            : step.status === 'in_progress'
              ? 'running'
              : 'pending',
        source: 'plan',
      }))
    }
    const roomMsgs = ephemeral.messagesByRoom[props.roomId] ?? []
    for (let i = roomMsgs.length - 1; i >= 0; i -= 1) {
      const parsed = parseEphemeralActivity(roomMsgs[i].activity)
      if (parsed?.plan && parsed.plan.steps.length > 0) {
        return parsed.plan.steps.map((step) => ({
          id: step.id,
          title: step.text,
          progress: step.status === 'completed' ? 'done' : step.status === 'in_progress' ? 'running' : 'pending',
          source: 'plan',
        }))
      }
    }
  }

  return []
})

const steps = computed(() => threadSteps.mergedFor(threadKey.value, baseSteps.value))
const totalCount = computed(() => steps.value.length)
const doneCount = computed(
  () => steps.value.filter((s) => s.progress === 'done' || s.progress === 'review').length,
)
const activeStep = computed(
  () =>
    steps.value.find((s) => s.progress === 'running' || s.progress === 'waiting') ??
    steps.value.find((s) => s.progress === 'pending') ??
    null,
)
const visibleDots = computed(() => steps.value.slice(0, MAX_INLINE_DOTS))

function isFinished(progress: StageProgress): boolean {
  return progress === 'done' || progress === 'review'
}

function isRunning(progress: StageProgress): boolean {
  return progress === 'running' || progress === 'waiting'
}

function submitNewStep(): void {
  const title = newStepTitle.value.trim()
  if (!title) return
  threadSteps.addStep(threadKey.value, title)
  newStepTitle.value = ''
}

function openCardModal(): void {
  if (!itemId.value) return
  menu.close()
  navigation.openCard(itemId.value)
}

function toggleCriterion(criterionId: string): void {
  if (!itemId.value) return
  backlog.toggleCriterion(itemId.value, criterionId)
}
</script>

<template>
  <div ref="root" class="relative flex min-w-0 items-center" @keydown.esc="menu.onEscape">
    <span class="mx-0.5 h-4 w-px shrink-0 bg-line" aria-hidden="true" />
    <button
      ref="trigger"
      type="button"
      data-testid="action-bar-thread-steps"
      :aria-expanded="menu.open.value"
      :title="activeStep ? `${doneCount}/${totalCount} · ${activeStep.title}` : t('team.threadSteps.title')"
      :class="[
        'inline-flex h-7 max-w-64 min-w-0 cursor-pointer items-center gap-1.5 rounded-full px-2 text-tiny transition-colors',
        menu.open.value ? 'bg-surface-2 text-ink shadow-seg' : 'text-muted hover:bg-hover hover:text-ink',
        INK_FOCUS_CLASSES,
      ]"
      @click="menu.toggle()"
    >
      <template v-if="totalCount > 0">
        <span class="flex shrink-0 items-center gap-1" aria-hidden="true">
          <span
            v-for="step in visibleDots"
            :key="step.id"
            class="size-2 rounded-full border transition-colors"
            :class="DOT_CLASSES[step.progress]"
          />
        </span>
        <span class="shrink-0 font-mono text-tiny font-semibold tabular-nums text-ink">
          {{ doneCount }}/{{ totalCount }}
        </span>
        <span v-if="activeStep" class="min-w-0 truncate text-tiny text-muted">
          · {{ activeStep.title }}
        </span>
      </template>
      <template v-else>
        <ListTodo class="size-3.5 shrink-0" />
        <span class="truncate font-medium">{{ t('team.threadSteps.emptyTrigger') }}</span>
      </template>
    </button>

    <div
      v-if="menu.open.value"
      data-testid="thread-steps-popover"
      class="absolute bottom-full left-0 z-30 mb-2 flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-paper"
      @click.stop
    >
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-1.5">
          <span class="text-caption font-semibold text-ink">{{ t('team.threadSteps.title') }}</span>
          <span v-if="totalCount > 0" class="font-mono text-tiny tabular-nums text-muted">
            {{ doneCount }}/{{ totalCount }}
          </span>
        </div>
        <button
          v-if="itemId"
          type="button"
          class="cursor-pointer text-tiny font-medium text-accent hover:underline"
          :class="INK_FOCUS_CLASSES"
          @click="openCardModal"
        >
          {{ t('taskCard.openCard') }}
        </button>
      </div>

      <ul v-if="steps.length > 0" class="flex max-h-60 flex-col gap-1 overflow-y-auto">
        <li
          v-for="step in steps"
          :key="step.id"
          class="group/step flex items-center gap-2 rounded-sm px-1.5 py-1 text-caption transition-colors"
          :class="isRunning(step.progress) ? 'bg-accent-soft/45 text-ink font-medium' : 'text-ink hover:bg-hover/60'"
        >
          <button
            type="button"
            class="inline-flex size-4 shrink-0 cursor-pointer items-center justify-center rounded-full border transition-colors"
            :class="DOT_CLASSES[step.progress]"
            :title="t('team.threadSteps.toggleStatus')"
            :aria-label="t('team.threadSteps.toggleStatus')"
            @click="threadSteps.toggleStep(threadKey, step.id, step.progress)"
          >
            <Check v-if="isFinished(step.progress)" class="size-2.5" />
          </button>
          <span
            class="min-w-0 flex-1 wrap-break-word"
            :class="isFinished(step.progress) ? 'line-through text-muted' : isRunning(step.progress) ? 'text-accent' : 'text-ink'"
          >
            {{ step.title }}
          </span>
          <button
            type="button"
            class="inline-flex size-4 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-danger group-hover/step:opacity-100 focus-visible:opacity-100"
            :title="t('team.threadSteps.removeStep')"
            :aria-label="t('team.threadSteps.removeStep')"
            @click="threadSteps.removeStep(threadKey, step.id)"
          >
            <X class="size-3" />
          </button>
        </li>
      </ul>
      <p v-else class="text-tiny text-muted">
        {{ t('team.threadSteps.emptyHint') }}
      </p>

      <form class="flex items-center gap-1.5 border-t border-line/60 pt-2" @submit.prevent="submitNewStep">
        <input
          v-model="newStepTitle"
          type="text"
          :placeholder="t('team.threadSteps.addPlaceholder')"
          class="min-w-0 flex-1 rounded-sm border border-line bg-paper px-2 py-1 text-caption text-ink outline-none placeholder:text-faint focus:border-accent"
        />
        <button
          type="submit"
          :disabled="!newStepTitle.trim()"
          :aria-label="t('team.threadSteps.addButton')"
          :title="t('team.threadSteps.addButton')"
          class="inline-flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-sm bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
        >
          <Plus class="size-3.5" />
        </button>
      </form>

      <div v-if="criteria.length > 0" class="flex flex-col gap-1 border-t border-line/60 pt-2">
        <span class="text-tiny font-semibold text-muted">
          {{ t('decisions.criteriaCount', { done: criteriaDone, total: criteria.length }) }}
        </span>
        <label
          v-for="criterion in criteria"
          :key="criterion.id"
          class="flex cursor-pointer items-start gap-2 rounded-sm px-1.5 py-1 text-caption hover:bg-hover"
        >
          <input
            type="checkbox"
            :checked="criterion.done"
            class="mt-0.5 size-3.5 shrink-0 accent-accent"
            @change="toggleCriterion(criterion.id)"
          />
          <span class="min-w-0 flex-1 wrap-break-word" :class="criterion.done ? 'line-through text-muted' : 'text-ink'">
            {{ criterion.text }}
          </span>
        </label>
      </div>
    </div>
  </div>
</template>
