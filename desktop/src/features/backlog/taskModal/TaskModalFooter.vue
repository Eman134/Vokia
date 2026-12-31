<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import AgentPicker from '../../agents/AgentPicker.vue'
import { DEFAULT_RECIPIENT } from '../../team/agents'
import type { Agent } from '../../team/events'
import { useRoster } from '../../team/useRoster'
import { DONE_COLUMN_NAME } from '../backlogLabels'
import { MAIN_ACTION_LABEL, type BacklogItem, type TaskExecutionStyle } from '../backlogTypes'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { useRunItem } from '../useRunItem'
import { useTriage } from '../useTriage'
import DoneActions from './DoneActions.vue'
import ReviewActions from './ReviewActions.vue'
import { useAgentTaskLoad } from './useAgentTaskLoad'
import type { TaskConfirmKind } from './useTaskConfirm'
import { useTaskItem } from './useTaskItem'

const STATUS_CLASSES = 'inline-flex items-center gap-1.5 text-caption'
const STATUS_GLYPH_SIZE = 13

const props = defineProps<{ item: BacklogItem }>()
const emit = defineEmits<{ openThread: []; openDiff: []; confirm: [kind: TaskConfirmKind] }>()

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const runItem = useRunItem()
const triage = useTriage()
const roster = useRoster()
const agentLoad = useAgentTaskLoad()
const task = useTaskItem(() => props.item)
const stopping = ref(false)

const isTriage = computed(() => task.planState.value === 'triagem')
const hasPendingDecision = computed(() => runItem.hasPendingDecision(props.item.id))
const canRun = computed(() => runItem.canRun(props.item.id))
const delegateTargets = computed(() => {
  const planner = itemPlan.planOf(props.item.id).agent ?? DEFAULT_RECIPIENT
  return roster.agents.filter((profile) => profile.id !== planner)
})
const mainActionLabel = computed(() => {
  if (hasPendingDecision.value) return t('backlog.modal.continueAnyway')
  return task.planState.value === 'proposto' ? t('backlog.modal.approveAndStart') : MAIN_ACTION_LABEL
})

async function stopActiveWork(): Promise<void> {
  if (stopping.value) return
  stopping.value = true
  try {
    if (task.isPlanBusy.value) {
      triage.cancelItem(props.item.id)
      itemPlan.cancel(props.item.id)
    }
    if (task.isActiveRun.value || task.isActivelyTriaging.value) await runItem.stop(props.item.id)
  } finally {
    stopping.value = false
  }
}

// Delegar sem o modo "time" escolhido executa sozinho e grava essa escolha no card.
function delegateTo(agentId: Agent | null): void {
  if (!agentId) return
  const style: TaskExecutionStyle = props.item.executionStyle === 'team' ? 'team' : 'solo'
  if (style === 'solo' && props.item.executionStyle !== 'solo') void backlog.setItemExecutionStyle(props.item.id, 'solo')
  void runItem.run(props.item.id, agentId, { executionStyle: style })
}

function runMainAction(): void {
  if (task.planState.value === 'proposto') itemPlan.accept(props.item.id)
  void runItem.run(props.item.id, undefined, hasPendingDecision.value ? { ignorePendingDecision: true } : undefined)
}
</script>

<template>
  <footer class="flex flex-wrap items-center gap-3 border-t border-line px-6 py-3.5">
    <div class="flex min-w-0 items-center gap-3">
      <UiButton variant="quiet" size="sm" @press="emit('openThread')">{{ t('backlog.modal.openThread') }}</UiButton>
      <span v-if="task.isActiveRun.value" :class="STATUS_CLASSES" class="text-ink">
        <UiStateGlyph state="exec" tone="accent" :size="STATUS_GLYPH_SIZE" />
        {{ t('backlog.modal.runningStatus') }}
      </span>
      <span v-else-if="task.isPlanBusy.value" :class="STATUS_CLASSES" class="text-ink">
        <UiStateGlyph :state="isTriage ? 'triage' : 'genplan'" tone="accent" :size="STATUS_GLYPH_SIZE" />
        {{ isTriage ? t('backlog.modal.triageStatus') : t('backlog.modal.writingPlanStatus') }}
      </span>
      <span v-else-if="task.column.value === 'In review'" :class="STATUS_CLASSES" class="text-muted">
        <span class="size-2 rounded-full bg-warn" aria-hidden="true" />
        {{ t('backlog.modal.inReviewStatus') }}
      </span>
    </div>

    <div class="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-2">
      <UiButton v-if="task.isActiveRun.value" variant="danger" size="lg" :disabled="stopping" data-testid="stop-item" @press="stopActiveWork">
        {{ stopping ? t('backlog.modal.stopping') : t('backlog.modal.stopRun') }}
      </UiButton>
      <UiButton v-else-if="task.isPlanBusy.value" variant="danger" size="lg" :disabled="stopping" data-testid="cancel-plan" @press="stopActiveWork">
        {{ isTriage ? t('backlog.modal.stopTriage') : t('backlog.modal.cancelPlan') }}
      </UiButton>
      <ReviewActions v-else-if="task.column.value === 'In review'" :item="item" @open-diff="emit('openDiff')" />
      <DoneActions v-else-if="task.column.value === DONE_COLUMN_NAME" :item="item" />
      <template v-else>
        <UiButton v-if="task.planState.value === 'proposto'" variant="quiet" size="lg" @press="emit('confirm', 'discard-plan')">
          {{ t('backlog.modal.discardProposal') }}
        </UiButton>
        <AgentPicker
          v-if="canRun && delegateTargets.length > 0"
          :agents="delegateTargets"
          :counts="agentLoad.counts.value"
          :count-label="agentLoad.countLabel"
          busy-first
          placement="top"
          align="end"
          floating="fixed"
          trigger-variant="compact"
          :placeholder="`${t('backlog.modal.delegateTo')}…`"
          :label="t('backlog.modal.delegateTo')"
          :show-check="false"
          test-id="task-delegate-picker"
          @select="delegateTo"
        />
        <UiButton
          variant="primary"
          size="lg"
          data-testid="run-item"
          :disabled="!canRun"
          :title="hasPendingDecision ? t('backlog.modal.pendingDecisionTitle') : undefined"
          @press="runMainAction"
        >
          {{ mainActionLabel }}
        </UiButton>
      </template>
    </div>
  </footer>
</template>
