<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import ArtifactMiniPreview from '../../artifacts/preview/ArtifactMiniPreview.vue'
import { useRunItem } from '../../backlog/useRunItem'
import DecisionCard from '../../decisions/DecisionCard.vue'
import { useDecisions } from '../../decisions/useDecisions'
import type { SentRunCard } from '../conversation/useThreadRunCards'
import { timeFormatterFor } from '../message/useMessageMeta'
import { ENDED_PHASES, type LinkedArtifact } from './taskCardApi'
import TaskRunSteps from './TaskRunSteps.vue'
import { doneStages, durationParts, hasCardContent, hasFaceContent, hasRunControls, PHASE_DOT, shownPhase } from './taskRunView'
import { useTaskCards } from './useTaskCards'

const props = defineProps<{ sent: SentRunCard; projectId: number }>()
const emit = defineEmits<{ openArtifact: [artifact: LinkedArtifact]; showCurrent: [] }>()

const DOCUMENT_ICON_PATH = 'M4.5 2h4.7l3.3 3.3V14h-8z M9.2 2v3.3h3.3'
const DOCUMENT_ICON_SIZE = 14
const CARD_CLASSES = 'border-line bg-surface shadow-paper'
const FROZEN_CARD_CLASSES = 'border-dashed border-line bg-transparent'
const SECTION_LABEL_CLASSES = 'text-small font-medium text-muted'

const { t, locale } = useI18n()
const navigation = useNavigation()
const taskCards = useTaskCards()
const decisions = useDecisions()
const runItem = useRunItem()
const detailsOpen = ref(false)

const card = computed(() => props.sent.card)
const frozen = computed(() => props.sent.next !== undefined)
// O card atual acompanha o estado da task; o congelado mostra o que foi guardado no envio dele.
const face = computed(() => (frozen.value ? props.sent.update.face : card.value))
const phase = computed(() => shownPhase(face.value.phase, props.sent.update.moment))
const itemId = computed(() => card.value.execution.itemId)
const live = computed(() => !frozen.value && !ENDED_PHASES.has(card.value.phase))
const controls = computed(() => !frozen.value && hasRunControls(card.value))
const paused = computed(() => card.value.execution.pauseRequested)
const busy = computed(() => taskCards.isBusy(props.projectId, itemId.value))
const executionItems = computed(() => new Set([itemId.value, ...card.value.stages.map((stage) => stage.id)]))
const pendingCards = computed(() =>
  live.value ? decisions.cards.filter((entry) => entry.itemId !== null && executionItems.value.has(entry.itemId)) : [],
)
const awaitsReview = computed(() => live.value && phase.value === 'revisao' && pendingCards.value.length === 0)
const hasContent = computed(() =>
  frozen.value
    ? hasFaceContent(face.value)
    : hasCardContent(card.value, pendingCards.value.length + Number(awaitsReview.value)),
)
const progress = computed(() => {
  const { stages, criteriaDone, criteriaTotal } = face.value
  if (stages.length > 0) return t('taskCard.stagesCount', { done: doneStages(face.value), total: stages.length })
  return criteriaTotal > 0 ? t('taskCard.criteria', { done: criteriaDone, total: criteriaTotal }) : ''
})
const duration = computed(() => {
  const { startedAt, endedAt } = card.value.execution
  return frozen.value || endedAt === null ? '' : t('taskCard.tookTime', durationParts(startedAt, endedAt))
})
const frozenAt = computed(() =>
  props.sent.next ? t('taskCard.frozenAt', { time: formatTime(props.sent.next.sentAt) }) : '',
)

function formatTime(at: number): string {
  return timeFormatterFor(locale.value).format(at)
}

function togglePause(): void {
  const action = paused.value ? taskCards.resume : taskCards.pause
  void action(props.projectId, itemId.value)
}
</script>

<template>
  <article
    v-if="hasContent"
    class="flex w-full min-w-0 max-w-xl flex-col gap-2 rounded-md border px-3.5 pt-2.5 pb-1.5"
    :class="frozen ? FROZEN_CARD_CLASSES : CARD_CLASSES"
    :aria-label="t('taskCard.aria', { title: face.title })"
    data-testid="task-run-card"
    :data-phase="phase"
    :data-frozen="frozen"
    :data-execution="card.execution.id"
  >
    <header class="flex min-w-0 items-center justify-between gap-3">
      <button
        type="button"
        class="flex min-w-0 cursor-pointer items-center gap-1.5 rounded-sm text-left text-control hover:text-accent"
        :class="[INK_FOCUS_CLASSES, frozen ? 'text-muted' : 'font-semibold text-ink']"
        :title="t('taskCard.openCard')"
        @click="navigation.openCard(itemId)"
      >
        <UiIcon class="shrink-0" :path="DOCUMENT_ICON_PATH" :size="DOCUMENT_ICON_SIZE" />
        <span class="truncate">{{ face.title }}</span>
      </button>
      <span class="inline-flex shrink-0 items-center gap-1.5 text-small text-muted" data-testid="task-run-phase">
        <span class="size-2 rounded-full" :class="frozen ? 'bg-faint' : PHASE_DOT[phase]" aria-hidden="true" />
        {{ t(`taskCard.phase.${phase}`) }}
      </span>
    </header>

    <TaskRunSteps :face="face" :frozen="frozen" />

    <p v-if="!frozen && card.execution.error" class="wrap-break-word text-caption text-danger" data-testid="task-run-error">
      {{ card.execution.error }}
    </p>

    <section v-if="pendingCards.length > 0" class="flex flex-col gap-2" data-testid="task-run-actions">
      <p :class="SECTION_LABEL_CLASSES">{{ t('taskCard.actionNeeded') }}</p>
      <ul class="flex flex-col gap-2">
        <DecisionCard v-for="decision in pendingCards" :key="decision.key" :card="decision" compact />
      </ul>
    </section>

    <UiButton v-if="awaitsReview" class="self-start" variant="primary" size="sm" data-testid="task-run-review" @press="navigation.openCard(itemId)">
      {{ t('taskCard.reviewDelivery') }}
    </UiButton>

    <section v-if="!frozen && card.artifacts.length > 0" class="flex flex-col gap-1.5" data-testid="task-run-deliverables">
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

    <section v-if="!frozen && card.milestones.length > 0">
      <button
        type="button"
        class="flex w-full cursor-pointer items-center gap-1.5 text-left text-small text-muted hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        :aria-expanded="detailsOpen"
        data-testid="task-run-details-toggle"
        @click="detailsOpen = !detailsOpen"
      >
        {{ t('taskCard.turnsHeading', { count: card.milestones.length }) }}
        <span aria-hidden="true">{{ detailsOpen ? '▾' : '▸' }}</span>
      </button>
      <ul v-if="detailsOpen" class="mt-1.5 flex flex-col gap-1" data-testid="task-run-details">
        <li v-for="milestone in card.milestones" :key="`${milestone.at}-${milestone.text}`" class="flex gap-2 text-small text-muted">
          <span class="shrink-0 tabular-nums">{{ formatTime(milestone.at) }}</span>
          <span class="min-w-0 wrap-break-word">{{ milestone.text }}</span>
        </li>
      </ul>
    </section>

    <footer class="flex min-h-9 min-w-0 flex-wrap items-center gap-x-3 border-t border-line pt-1 text-small tabular-nums text-muted">
      <span v-if="progress" data-testid="task-run-progress">{{ progress }}</span>
      <span v-if="duration">{{ duration }}</span>
      <span class="flex-1" />
      <template v-if="frozen">
        <span data-testid="task-run-frozen-at">{{ frozenAt }}</span>
        <UiButton variant="quiet" size="sm" data-testid="task-run-show-current" @press="emit('showCurrent')">
          {{ t('taskCard.showCurrent') }}
        </UiButton>
      </template>
      <template v-else-if="controls">
        <UiButton
          :variant="paused ? 'primary' : 'quiet'"
          size="sm"
          :disabled="busy"
          :title="paused ? undefined : t('taskCard.pauseAfterStep')"
          data-testid="task-run-pause"
          @press="togglePause"
        >
          {{ paused ? t('taskCard.resume') : t('taskCard.pause') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" class="enabled:hover:text-danger" data-testid="task-run-stop" @press="runItem.stop(itemId)">
          {{ t('taskCard.stop') }}
        </UiButton>
      </template>
    </footer>
  </article>
</template>
