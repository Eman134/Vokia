<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import ArtifactMiniPreview from '../../artifacts/preview/ArtifactMiniPreview.vue'
import { useRunItem } from '../../backlog/useRunItem'
import DecisionCard from '../../decisions/DecisionCard.vue'
import { useDecisions } from '../../decisions/useDecisions'
import { agentName } from '../agents'
import AgentPortrait from '../AgentPortrait.vue'
import MessageEntry from '../MessageEntry.vue'
import { PORTRAIT_SIZES } from '../portraitArt'
import type { FeedEntry } from '../timeline'
import { ENDED_PHASES, type LinkedArtifact, type TaskCardSnapshot } from './taskCardApi'
import { durationParts, isStageFinished, PHASE_DOT, PHASE_TONE, stageProgress, type StageProgress } from './taskRunView'
import { useTaskCards } from './useTaskCards'

const props = defineProps<{
  card: TaskCardSnapshot
  projectId: number
  absorbed: readonly FeedEntry[]
}>()
const emit = defineEmits<{ openArtifact: [artifact: LinkedArtifact] }>()

const { t, locale } = useI18n()
const taskCards = useTaskCards()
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
const result = computed(() => [...props.absorbed].reverse().find((entry) => entry.type === 'task-result'))
const details = computed(() => props.absorbed.filter((entry) => entry !== result.value))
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
    <header class="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
      <span
        class="inline-flex h-6 shrink-0 items-center gap-1.5 rounded-sm px-2 text-caption font-semibold"
        :class="PHASE_TONE[card.phase]"
        data-testid="task-run-phase"
      >
        <span class="size-2 rounded-full" :class="PHASE_DOT[card.phase]" aria-hidden="true" />
        {{ t(`taskCard.phase.${card.phase}`) }}
      </span>
      <h3 class="min-w-0 flex-1 truncate text-control font-semibold text-ink">{{ card.title }}</h3>
      <span v-if="card.criteriaTotal > 0" class="text-tiny tabular-nums text-muted">
        {{ t('taskCard.criteria', { done: card.criteriaDone, total: card.criteriaTotal }) }}
      </span>
      <span class="text-tiny tabular-nums text-muted">{{ timeLabel }}</span>
    </header>

    <ul v-if="live && card.active.length > 0" class="flex flex-col gap-1.5" data-testid="task-run-active">
      <li v-for="agent in card.active" :key="`${agent.agent}-${agent.itemId}`" class="flex min-w-0 items-center gap-2 text-caption">
        <AgentPortrait :who="agent.agent" :size="PORTRAIT_SIZES.stack" live animated class="shrink-0" />
        <span class="font-semibold text-ink">{{ agentName(agent.agent) }}</span>
        <span class="truncate text-muted">{{ t(`taskCard.agentState.${agent.state}`) }}</span>
      </li>
    </ul>

    <ol v-if="card.stages.length > 0" class="flex flex-col gap-1" data-testid="task-run-stages">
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
        <span class="shrink-0 text-tiny text-muted">{{ agentName(stage.who) }}</span>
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

    <div v-if="live" class="flex flex-wrap items-center gap-2">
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
      <span v-if="card.phase === 'pausando'" class="text-tiny text-muted">{{ t('taskCard.pausingHint') }}</span>
    </div>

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

    <MessageEntry v-if="result" :entry="result" />

    <section v-if="details.length > 0 || card.milestones.length > 0" class="border-t border-line pt-2">
      <button
        type="button"
        class="flex w-full cursor-pointer items-center gap-1.5 text-left text-caption text-muted hover:text-ink"
        :aria-expanded="detailsOpen"
        data-testid="task-run-details-toggle"
        @click="detailsOpen = !detailsOpen"
      >
        <span class="transition-transform motion-reduce:transition-none" :class="detailsOpen ? 'rotate-90' : ''" aria-hidden="true">›</span>
        {{ t('taskCard.details', { count: details.length + card.milestones.length }) }}
      </button>
      <div v-if="detailsOpen" class="mt-2 flex flex-col gap-2" data-testid="task-run-details">
        <ul v-if="card.milestones.length > 0" class="flex flex-col gap-1">
          <li v-for="milestone in card.milestones" :key="`${milestone.at}-${milestone.text}`" class="flex gap-2 text-tiny text-muted">
            <span class="shrink-0 tabular-nums">
              {{ new Date(milestone.at).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' }) }}
            </span>
            <span class="min-w-0 wrap-break-word">{{ milestone.text }}</span>
          </li>
        </ul>
        <MessageEntry v-for="(entry, index) in details" :key="index" :entry="entry" />
      </div>
    </section>
  </article>
</template>
