<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import ArtifactMiniPreview from '../../artifacts/preview/ArtifactMiniPreview.vue'
import { useBacklog } from '../../backlog/useBacklog'
import { useRunItem } from '../../backlog/useRunItem'
import DecisionCard from '../../decisions/DecisionCard.vue'
import { useDecisions } from '../../decisions/useDecisions'
import { agentName } from '../agents'
import AgentPortrait from '../AgentPortrait.vue'
import { PORTRAIT_SIZES } from '../portraitArt'
import type { FeedEntry } from '../timeline'
import { ENDED_PHASES, type LinkedArtifact, type TaskCardSnapshot } from './taskCardApi'
import { doneStages, durationParts, isStageFinished, PHASE_DOT, PHASE_TONE, stageProgress, type StageProgress } from './taskRunView'
import { useTaskCards } from './useTaskCards'

const props = defineProps<{
  card: TaskCardSnapshot
  projectId: number
  absorbed: readonly FeedEntry[]
}>()
const emit = defineEmits<{ openArtifact: [artifact: LinkedArtifact] }>()

const { t, locale } = useI18n()
const taskCards = useTaskCards()
const backlog = useBacklog()
const decisions = useDecisions()
const runItem = useRunItem()
const detailsOpen = ref(false)

const SECTION_LABEL_CLASSES = 'text-tiny font-semibold uppercase tracking-wide text-muted'
const STAGE_DOT_CLASSES: Record<StageProgress, string> = {
  done: 'border-ok bg-ok',
  review: 'border-ok bg-ok-soft',
  running: 'border-accent bg-surface ring-2 ring-accent/30',
  waiting: 'border-warn bg-warn-soft',
  pending: 'border-line bg-surface',
}

const itemId = computed(() => props.card.execution.itemId)
const live = computed(() => !ENDED_PHASES.has(props.card.phase))
const paused = computed(() => props.card.execution.pauseRequested)
const busy = computed(() => taskCards.isBusy(props.projectId, itemId.value))
const executionItems = computed(() => new Set([itemId.value, ...props.card.stages.map((stage) => stage.id)]))
const pendingCards = computed(() =>
  live.value ? decisions.cards.filter((card) => card.itemId !== null && executionItems.value.has(card.itemId)) : [],
)
const backlogItem = computed(() => backlog.items.find((entry) => entry.id === itemId.value))
const criteriaList = computed(() => backlogItem.value?.criteria ?? [])
const stagesDoneCount = computed(() => doneStages(props.card))
const timeLabel = computed(() => {
  const { startedAt, endedAt } = props.card.execution
  const started = new Date(startedAt).toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit' })
  if (endedAt === null) return t('taskCard.startedAt', { time: started })
  return t('taskCard.tookTime', durationParts(startedAt, endedAt))
})

function toggleGate(stageId: string, enabled: boolean): void {
  void taskCards.setReviewGate(props.projectId, itemId.value, stageId, enabled)
}

function togglePause(): void {
  const action = paused.value ? taskCards.resume : taskCards.pause
  void action(props.projectId, itemId.value)
}
</script>

<template>
  <article
    class="flex min-w-0 flex-col gap-3 rounded-md border border-line bg-surface px-3.5 py-3 shadow-paper"
    :aria-label="t('taskCard.aria', { title: card.title })"
    data-testid="task-run-card"
    :data-phase="card.phase"
    :data-execution="card.execution.id"
  >
    <header class="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-2">
      <div class="flex min-w-0 flex-1 flex-wrap items-center gap-2">
        <span
          class="inline-flex h-6 shrink-0 items-center gap-1.5 rounded-full px-2.5 text-tiny font-semibold"
          :class="PHASE_TONE[card.phase]"
          data-testid="task-run-phase"
        >
          <span class="size-2 rounded-full" :class="PHASE_DOT[card.phase]" aria-hidden="true" />
          {{ t(`taskCard.phase.${card.phase}`) }}
        </span>
        <h3 class="min-w-0 flex-1 truncate text-control font-semibold text-ink">{{ card.title }}</h3>
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-2">
        <span
          v-if="card.criteriaTotal > 0"
          class="rounded-full border border-line bg-surface-2/80 px-2 py-0.5 text-tiny font-medium tabular-nums text-ink"
        >
          {{ t('taskCard.criteria', { done: card.criteriaDone, total: card.criteriaTotal }) }}
        </span>
        <span
          v-if="card.stages.length > 0"
          class="rounded-full border border-line bg-surface-2/80 px-2 py-0.5 text-tiny font-medium tabular-nums text-ink"
        >
          {{ t('taskCard.stagesCount', { done: stagesDoneCount, total: card.stages.length }) }}
        </span>
        <span class="text-tiny tabular-nums text-muted">{{ timeLabel }}</span>
        <template v-if="live">
          <UiButton
            :variant="paused ? 'primary' : 'quiet'"
            size="sm"
            :disabled="busy"
            data-testid="task-run-pause"
            @press="togglePause"
          >
            {{ paused ? t('taskCard.resume') : t('taskCard.pauseAfterStep') }}
          </UiButton>
          <UiButton variant="danger" size="sm" data-testid="task-run-stop" @press="runItem.stop(itemId)">
            {{ t('taskCard.stop') }}
          </UiButton>
        </template>
      </div>
    </header>

    <p v-if="live && card.phase === 'pausando'" class="text-tiny text-muted">{{ t('taskCard.pausingHint') }}</p>

    <ul v-if="live && card.active.length > 0" class="flex flex-wrap items-center gap-3 rounded-md bg-surface-2/50 px-2.5 py-1.5" data-testid="task-run-active">
      <li v-for="agent in card.active" :key="`${agent.agent}-${agent.itemId}`" class="flex min-w-0 items-center gap-1.5 text-caption">
        <AgentPortrait :who="agent.agent" :size="PORTRAIT_SIZES.stack" live animated class="shrink-0" />
        <span class="font-semibold text-ink">{{ agentName(agent.agent) }}</span>
        <span class="truncate text-muted">{{ t(`taskCard.agentState.${agent.state}`) }}</span>
      </li>
    </ul>

    <section v-if="criteriaList.length > 0" class="flex flex-col gap-1.5 rounded-md border border-line/70 bg-surface-2/35 px-3 py-2" data-testid="task-run-criteria">
      <p :class="SECTION_LABEL_CLASSES">{{ t('taskCard.criteriaHeading') }}</p>
      <ul class="flex flex-col gap-1">
        <li
          v-for="criterion in criteriaList"
          :key="criterion.id"
          class="flex min-w-0 items-start gap-2 text-caption"
        >
          <span
            class="mt-0.5 inline-flex size-3.5 shrink-0 items-center justify-center rounded-full border text-[10px]"
            :class="
              criterion.done
                ? 'border-ok bg-ok text-bg'
                : criterion.blocked
                  ? 'border-warn bg-warn-soft text-warn-text font-bold'
                  : 'border-line bg-surface text-transparent'
            "
            aria-hidden="true"
          >
            {{ criterion.done ? '✓' : criterion.blocked ? '!' : '' }}
          </span>
          <span class="min-w-0 flex-1 wrap-break-word">
            <span :class="criterion.done ? 'text-muted line-through' : 'text-ink'">
              {{ criterion.text }}
            </span>
            <span
              v-if="criterion.blocked"
              class="ml-1.5 inline-flex items-center rounded-sm bg-warn-soft px-1.5 py-0.5 text-[10px] font-semibold text-warn-text"
            >
              {{ t('taskCard.criterionBlocked') }}
            </span>
            <span v-if="criterion.blocked && criterion.blockedReason" class="mt-0.5 block text-tiny text-muted">
              {{ criterion.blockedReason }}
            </span>
          </span>
        </li>
      </ul>
    </section>

    <ol v-if="card.stages.length > 0" class="flex flex-col gap-1 rounded-md border border-line/70 bg-surface-2/35 px-2.5 py-2" data-testid="task-run-stages">
      <li
        v-for="stage in card.stages"
        :key="stage.id"
        class="flex min-w-0 items-center gap-2.5 rounded-sm px-1 py-0.5"
        :data-stage-progress="stageProgress(stage)"
      >
        <span class="size-3 shrink-0 rounded-full border-2" :class="STAGE_DOT_CLASSES[stageProgress(stage)]" aria-hidden="true" />
        <span
          class="min-w-0 flex-1 truncate text-caption"
          :class="isStageFinished(stage) ? 'text-muted line-through' : 'text-ink'"
        >
          {{ stage.title }}
        </span>
        <span class="inline-flex shrink-0 items-center gap-1 text-tiny text-muted">
          <AgentPortrait :who="stage.who" :size="14" class="shrink-0" />
          {{ agentName(stage.who) }}
        </span>
        <span
          v-if="stageProgress(stage) === 'waiting'"
          class="shrink-0 rounded-sm bg-warn-soft px-1.5 text-tiny font-semibold text-warn-text"
        >
          {{ t('taskCard.stageWaiting') }}
        </span>
        <span
          v-else-if="stageProgress(stage) === 'review'"
          class="shrink-0 rounded-sm bg-ok-soft px-1.5 text-tiny font-semibold text-ok"
          data-testid="task-run-stage-review"
        >
          {{ t('backlog.columns.inReview') }}
        </span>
        <UiSwitch
          v-if="live && !isStageFinished(stage)"
          :model-value="stage.reviewGate"
          :label="t('taskCard.reviewGate', { title: stage.title })"
          :disabled="busy"
          data-testid="task-run-review-gate"
          @update:model-value="toggleGate(stage.id, $event)"
        />
        <span v-else-if="stage.reviewGate" class="shrink-0 text-tiny text-muted">{{ t('taskCard.reviewGateOn') }}</span>
      </li>
    </ol>

    <section v-if="pendingCards.length > 0" class="flex flex-col gap-2" data-testid="task-run-actions">
      <p :class="SECTION_LABEL_CLASSES">{{ t('taskCard.actionNeeded') }}</p>
      <ul class="flex flex-col gap-2">
        <DecisionCard v-for="decision in pendingCards" :key="decision.key" :card="decision" compact />
      </ul>
    </section>

    <section v-if="card.artifacts.length > 0" class="flex flex-col gap-2" data-testid="task-run-deliverables">
      <p :class="SECTION_LABEL_CLASSES">{{ t('taskCard.deliverables', { count: card.artifacts.length }) }}</p>
      <div class="flex gap-2 overflow-x-auto pb-1">
        <ArtifactMiniPreview
          v-for="artifact in card.artifacts"
          :key="artifact.id"
          :artifact="artifact"
          class="shrink-0"
          @open="emit('openArtifact', $event)"
        />
      </div>
    </section>

    <section v-if="card.milestones.length > 0" class="border-t border-line pt-2">
      <button
        type="button"
        class="flex w-full cursor-pointer items-center gap-1.5 text-left text-caption text-muted hover:text-ink"
        :aria-expanded="detailsOpen"
        data-testid="task-run-details-toggle"
        @click="detailsOpen = !detailsOpen"
      >
        <span class="transition-transform motion-reduce:transition-none" :class="detailsOpen ? 'rotate-90' : ''" aria-hidden="true">›</span>
        {{ t('taskCard.turnsHeading', { count: card.milestones.length }) }}
      </button>
      <div v-if="detailsOpen" class="mt-2 flex flex-col gap-1" data-testid="task-run-details">
        <ul class="flex flex-col gap-1">
          <li v-for="milestone in card.milestones" :key="`${milestone.at}-${milestone.text}`" class="flex gap-2 text-tiny text-muted">
            <span class="shrink-0 tabular-nums">
              {{ new Date(milestone.at).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' }) }}
            </span>
            <span class="min-w-0 wrap-break-word">{{ milestone.text }}</span>
          </li>
        </ul>
      </div>
    </section>
  </article>
</template>
