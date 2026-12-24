<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check } from 'lucide-vue-next'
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
import ConversationTools from './ConversationTools.vue'

type PillState = 'done' | 'current' | 'pending'

interface ThreadStep {
  id: string
  title: string
  progress: StageProgress
}

const STEP_CLASSES: Record<PillState, string> = {
  done: 'text-ink hover:bg-hover',
  current: 'bg-ink text-bg font-semibold',
  pending: 'text-muted hover:bg-hover hover:text-ink',
}
const DOT_CLASSES: Record<PillState, string> = {
  done: 'bg-accent-soft text-accent',
  current: 'bg-bg text-ink',
  pending: 'border border-line text-muted',
}
const POPOVER_DOT_CLASSES: Record<PillState, string> = {
  done: 'border-ok bg-ok text-bg',
  current: 'border-accent bg-accent motion-safe:animate-pulse',
  pending: 'border-muted/60 bg-transparent',
}

const props = defineProps<{
  card?: TaskCardSnapshot | null
  roomId?: string | null
  expanded?: boolean
}>()
const emit = defineEmits<{ newRequest: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const turnPlans = useTurnPlans()
const ephemeral = useEphemeral()
const navigation = useNavigation()

const root = ref<HTMLElement>()
const menu = usePopoverMenu(root, root)
const inspectedStepId = ref<string | null>(null)

const itemId = computed(() => props.card?.execution.itemId ?? null)
const cardItem = computed(() =>
  itemId.value ? (backlog.items.find((entry) => entry.id === itemId.value) ?? null) : null,
)
const criteria = computed(() => cardItem.value?.criteria ?? [])
const criteriaDone = computed(() => criteria.value.filter((c) => c.done).length)

const steps = computed<ThreadStep[]>(() => {
  const card = props.card
  if (card && itemId.value) {
    const live = !ENDED_PHASES.has(card.phase)
    if (card.stages.length > 0) {
      const mapped: ThreadStep[] = card.stages.map((stage) => ({
        id: stage.id,
        title: stage.title,
        progress: stageProgress(stage),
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
          }))
        }
      }
      if (criteria.value.length > 0) {
        const mapped: ThreadStep[] = criteria.value.map((c) => ({
          id: c.id,
          title: c.text,
          progress: c.done ? 'done' : 'pending',
        }))
        if (live) {
          const firstOpen = mapped.find((s) => s.progress === 'pending')
          if (firstOpen) firstOpen.progress = 'running'
        }
        return mapped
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
      }))
    }
    const roomMsgs = ephemeral.messagesByRoom[props.roomId] ?? []
    for (let i = roomMsgs.length - 1; i >= 0; i -= 1) {
      const parsed = parseEphemeralActivity(roomMsgs[i].activity)
      if (parsed?.plan && parsed.plan.steps.length > 0) {
        return parsed.plan.steps.map((step) => ({
          id: step.id,
          title: step.text,
          progress:
            step.status === 'completed'
              ? 'done'
              : step.status === 'in_progress'
                ? 'running'
                : 'pending',
        }))
      }
    }
  }

  return []
})

const doneCount = computed(
  () => steps.value.filter((s) => s.progress === 'done' || s.progress === 'review').length,
)

const activeIndex = computed(() => {
  const runningIdx = steps.value.findIndex(
    (s) => s.progress === 'running' || s.progress === 'waiting',
  )
  if (runningIdx >= 0) return runningIdx
  const pendingIdx = steps.value.findIndex((s) => s.progress === 'pending')
  if (pendingIdx >= 0) return pendingIdx
  return steps.value.length - 1
})

function pillStateOf(step: ThreadStep, index: number): PillState {
  if (step.progress === 'done' || step.progress === 'review') return 'done'
  if (step.progress === 'running' || step.progress === 'waiting' || index === activeIndex.value) {
    return 'current'
  }
  return 'pending'
}

function statusTextOf(step: ThreadStep): string {
  if (step.progress === 'done') return t('team.turnPlan.stepCompleted')
  if (step.progress === 'review') return t('backlog.columns.inReview')
  if (step.progress === 'running') return t('team.turnPlan.stepInProgress')
  if (step.progress === 'waiting') return t('taskCard.stageWaiting')
  return t('team.turnPlan.stepPending')
}

function inspectStep(step: ThreadStep): void {
  if (menu.open.value && inspectedStepId.value === step.id) {
    menu.close()
    inspectedStepId.value = null
    return
  }
  inspectedStepId.value = step.id
  if (!menu.open.value) menu.toggle()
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
  <div
    v-if="steps.length > 0"
    ref="root"
    class="relative flex min-w-0 max-w-full items-center"
    data-testid="action-bar-thread-steps"
    @keydown.esc="menu.onEscape"
  >
    <ol class="flex min-w-0 max-w-full items-center gap-1 max-md:gap-0.5">
      <li
        v-for="(step, index) in steps"
        :key="step.id"
        :class="pillStateOf(step, index) === 'current' ? 'min-w-0 max-w-full' : 'shrink-0'"
      >
        <button
          type="button"
          class="flex h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-full px-1 text-label transition-colors"
          :class="[
            STEP_CLASSES[pillStateOf(step, index)],
            pillStateOf(step, index) === 'current' ? 'min-w-0 pr-3 max-lg:pr-1' : '',
            INK_FOCUS_CLASSES,
          ]"
          :title="`${index + 1}. ${step.title} · ${statusTextOf(step)}`"
          :aria-current="pillStateOf(step, index) === 'current' ? 'step' : undefined"
          :aria-expanded="menu.open.value && inspectedStepId === step.id"
          @click="inspectStep(step)"
        >
          <span
            class="grid size-5.5 shrink-0 place-items-center rounded-full text-small font-bold"
            :class="DOT_CLASSES[pillStateOf(step, index)]"
          >
            {{ pillStateOf(step, index) === 'done' ? '✓' : index + 1 }}
          </span>
          <span
            v-if="pillStateOf(step, index) === 'current'"
            class="max-w-40 truncate pr-0.5 max-lg:hidden"
          >
            {{ step.title }}
          </span>
        </button>
      </li>
    </ol>

    <div
      v-if="menu.open.value"
      data-testid="thread-steps-popover"
      class="absolute bottom-full left-0 z-30 mb-2 flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-paper"
      @click.stop
    >
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-1.5">
          <span class="text-caption font-semibold text-ink">{{ t('team.threadSteps.title') }}</span>
          <span class="font-mono text-tiny tabular-nums text-muted">
            {{ doneCount }}/{{ steps.length }}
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

      <ul class="flex max-h-60 flex-col gap-1 overflow-y-auto">
        <li
          v-for="(step, index) in steps"
          :key="step.id"
          class="flex items-start gap-2 rounded-sm px-1.5 py-1 text-caption transition-colors"
          :class="
            inspectedStepId === step.id
              ? 'bg-surface-2 ring-1 ring-line font-medium text-ink'
              : pillStateOf(step, index) === 'current'
                ? 'bg-accent-soft/45 text-ink font-medium'
                : 'text-ink'
          "
        >
          <span
            class="mt-0.5 inline-flex size-4 shrink-0 items-center justify-center rounded-full border"
            :class="POPOVER_DOT_CLASSES[pillStateOf(step, index)]"
            aria-hidden="true"
          >
            <Check v-if="pillStateOf(step, index) === 'done'" class="size-2.5" />
          </span>
          <div class="flex min-w-0 flex-1 flex-col">
            <span
              class="wrap-break-word"
              :class="
                pillStateOf(step, index) === 'done'
                  ? 'line-through text-muted'
                  : pillStateOf(step, index) === 'current'
                    ? 'text-accent'
                    : 'text-ink'
              "
            >
              {{ step.title }}
            </span>
            <span class="text-tiny text-muted">{{ statusTextOf(step) }}</span>
          </div>
        </li>
      </ul>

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
          <span
            class="min-w-0 flex-1 wrap-break-word"
            :class="criterion.done ? 'line-through text-muted' : 'text-ink'"
          >
            {{ criterion.text }}
          </span>
        </label>
      </div>
    </div>
  </div>
  <ConversationTools v-else-if="props.expanded" @new-request="emit('newRequest')" />
</template>
