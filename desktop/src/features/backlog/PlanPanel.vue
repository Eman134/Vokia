<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiMarker from '../../ui/UiMarker.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from '../team/AgentPortrait.vue'
import MarkdownText from '../team/MarkdownText.vue'
import type { Agent } from '../team/events'
import { useRoster } from '../team/useRoster'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { useConnection } from '../team/useConnection'
import { useDecisions } from '../decisions/useDecisions'
import { COLUMN_LABEL, DEFAULT_COLUMN, UNLINKABLE_COLUMNS, type TaskCardAction, type BacklogItem, type TaskExecutionStyle } from './backlogTypes'
import BacklogPlanActions from './BacklogPlanActions.vue'
import { useBacklog } from './useBacklog'
import { useRunItem } from './useRunItem'
import { parseProposal } from './planProposal'
import PlanAdjustForm from './PlanAdjustForm.vue'
import PlanAgentCast from './PlanAgentCast.vue'
import PlanDepthCards, { DEPTH_LABELS, DETAIL_LEVEL_LABELS } from './PlanDepthCards.vue'
import PlanDraftSheet from './PlanDraftSheet.vue'
import PlanLinkPicker from './PlanLinkPicker.vue'
import PlanNoteField from './PlanNoteField.vue'
import PlanSlotPicker from './PlanSlotPicker.vue'
import { tagLabel, tagMarkerTone } from './tags'
import {
  DEFAULT_DEPTH,
  DEFAULT_DETAIL_LEVEL,
  NO_PLAN_TEXT,
  PLAN_TAB_BY_ACTION,
  PLAN_STEPS,
  REVIEWED_PLAN_META,
  useItemPlan,
  type PlanDepth,
  type PlanDetailLevel,
} from './useItemPlan'

// simplified: modo do modal de item, sem pedido de plano; o Triar leva ao fluxo completo do PlanDialog.
const props = defineProps<{ item: BacklogItem; simplified?: boolean }>()

const { t } = useI18n()

const SIMPLIFIED_FRAME = 'rounded-md border border-line p-3'
const TRIAGE_ACTION = { label: 'Triar', id: 'triar' } as const
const SLOT_PORTRAIT_SIZE = 20
const ADJUST_BUTTON_BASE_CLASSES = `inline-flex h-9 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border px-3.5 text-control font-medium transition-colors ${INK_FOCUS_CLASSES}`
const ADJUST_BUTTON_IDLE_CLASSES = 'border-line bg-surface text-ink hover:border-ink/40 hover:bg-hover'
const ADJUST_BUTTON_ACTIVE_CLASSES = 'border-ink-pen bg-accent-soft text-ink-pen'
const ADJUST_ICON_PATH = 'M2.5 4.5h11M2.5 8h11M2.5 11.5h11M5.5 3v3M10.5 6.5v3M7 10v3'

const lotsLabel = (count: number, estimate: string): string => {
  const base = t('backlog.plan.panel.proposedLots', { count }, count)
  return estimate ? `${base}, ${estimate}` : base
}

const backlog = useBacklog()
const itemPlan = useItemPlan()
const runItem = useRunItem()

function acceptAndRun(itemId: string): void {
  itemPlan.accept(itemId)
  void runItem.run(itemId)
}
const connection = useConnection()

const roster = useRoster()
const decisions = useDecisions()
const agent = ref<Agent>(DEFAULT_RECIPIENT)
const depth = ref<PlanDepth>(DEFAULT_DEPTH)
const detailLevel = ref<PlanDetailLevel>(DEFAULT_DETAIL_LEVEL)
type ExecutionStyleChoice = 'auto' | TaskExecutionStyle
const executionStyle = ref<ExecutionStyleChoice>(props.item.executionStyle ?? 'auto')
const EXECUTION_STYLE_OPTIONS = computed<readonly { label: string; value: ExecutionStyleChoice }[]>(() => [
  { label: t('backlog.modal.executionStyleAuto'), value: 'auto' },
  { label: t('backlog.modal.executionStyleTeam'), value: 'team' },
  { label: t('backlog.modal.executionStyleSolo'), value: 'solo' },
])
const executionStyleHint = computed(() => {
  if (executionStyle.value === 'solo') return t('backlog.modal.executionStyleHintSolo')
  if (executionStyle.value === 'team') return t('backlog.modal.executionStyleHintTeam')
  return t('backlog.modal.executionStyleHintAuto')
})
const DETAIL_LEVEL_OPTIONS = computed<readonly { label: string; value: PlanDetailLevel }[]>(() => [
  { label: DETAIL_LEVEL_LABELS.basico, value: 'basico' },
  { label: DETAIL_LEVEL_LABELS.medio, value: 'medio' },
  { label: DETAIL_LEVEL_LABELS.detalhado, value: 'detalhado' },
])
const note = ref(props.item.planNote ?? '')
const adjusting = ref(false)

const current = computed(() => itemPlan.planOf(props.item.id))
const canUnlink = computed(() => UNLINKABLE_COLUMNS.includes(props.item.column ?? DEFAULT_COLUMN))
const agentName = computed(() => roster.profileOf(current.value.agent ?? agent.value)?.name ?? '')
const chosenAgentName = computed(() => roster.profileOf(agent.value)?.name ?? agent.value)
const blockedReason = computed(() => (connection.checking ? t('backlog.plan.panel.checkingReason') : null))
const requestBlocked = computed(() => blockedReason.value !== null)
const parsed = computed(() => parseProposal(current.value.proposal ?? ''))
const pendingQuestion = computed(() => itemPlan.hasPendingQuestion(props.item.id))

function requestPlan(): void {
  if (requestBlocked.value) return
  const chosenStyle: TaskExecutionStyle | null = executionStyle.value === 'auto' ? null : executionStyle.value
  void itemPlan.request(props.item.id, agent.value, depth.value, note.value, detailLevel.value, chosenStyle)
}


function sendAdjust(text: string): void {
  void itemPlan.adjust(props.item.id, text)
  adjusting.value = false
}

// Mesmas ações do card: o card não abre com o modal do item aberto, então ele fecha antes.
function onCardAction(action: TaskCardAction): void {
  if (action === 'iniciar') return
  backlog.close()
  itemPlan.openDialog(props.item.id, PLAN_TAB_BY_ACTION[action])
}
</script>

<template>
  <div class="flex flex-col gap-3" :class="simplified && SIMPLIFIED_FRAME" data-testid="plan-panel">
    <template v-if="current.state === 'vazio' && simplified">
      <p class="text-control text-ink">{{ NO_PLAN_TEXT }}</p>
      <p v-if="current.error" class="text-small text-danger">{{ current.error }}</p>
      <BacklogPlanActions :action="TRIAGE_ACTION" @action="onCardAction" />
    </template>

    <template v-else-if="current.state === 'vazio'">
      <p v-if="current.error" class="text-small text-danger">{{ current.error }}</p>

      <PlanLinkPicker v-if="itemPlan.dialogTab === 'vincular'" :item-id="item.id" @request="itemPlan.openDialog(item.id, 'pedir')" />

      <template v-else>
        <p class="text-section leading-[2] text-ink" data-testid="plan-sentence">
          {{ t('backlog.plan.panel.askPrefix') }}
          <PlanSlotPicker :label="t('backlog.plan.panel.agentSlotLabel')" data-testid="plan-agent-slot">
            <template #value>
              <AgentPortrait :who="agent" :size="SLOT_PORTRAIT_SIZE" />
              {{ chosenAgentName }}
            </template>
            <template #default="{ close }">
              <PlanAgentCast v-model="agent" @chosen="close" />
            </template>
          </PlanSlotPicker>
          {{ t('backlog.plan.panel.aPlanPrefix') }}
          <PlanSlotPicker :label="t('backlog.plan.panel.depthSlotLabel')" data-testid="plan-depth-slot">
            <template #value>{{ DEPTH_LABELS[depth] }}</template>
            <template #default="{ close }">
              <PlanDepthCards v-model="depth" @chosen="close" />
            </template>
          </PlanSlotPicker>.
        </p>
        <div class="flex flex-wrap items-center gap-2" data-testid="plan-detail-level">
          <span class="text-caption font-medium text-muted">{{ t('backlog.plan.panel.detailLevelHeading') }}</span>
          <UiSegmented
            v-model="detailLevel"
            :options="DETAIL_LEVEL_OPTIONS"
            :label="t('backlog.plan.panel.detailLevelAria')"
            wrap
          />
        </div>
        <div class="flex flex-col gap-1" data-testid="plan-execution-style">
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-caption font-medium text-muted">{{ t('backlog.plan.panel.executionStyleHeading') }}</span>
            <UiSegmented
              v-model="executionStyle"
              :options="EXECUTION_STYLE_OPTIONS"
              :label="t('backlog.plan.panel.executionStyleAria')"
              wrap
            />
          </div>
          <p class="text-tiny text-muted">{{ executionStyleHint }}</p>
        </div>
        <PlanNoteField v-model="note" :agent-name="chosenAgentName" @submit="requestPlan" />
        <UiButton class="self-start" variant="primary" size="lg" :disabled="requestBlocked" @press="requestPlan">
          {{ t('backlog.plan.panel.requestPlan') }}
        </UiButton>
        <p v-if="blockedReason" class="text-caption text-muted" role="status">{{ blockedReason }}</p>
      </template>
    </template>

    <template v-else-if="current.state === 'gerando'">
      <PlanDraftSheet
        v-if="!simplified"
        :agent-name="agentName"
        :interim="current.interim"
        :pending-question="pendingQuestion"
        @answer="decisions.setOpen(true)"
      />
      <template v-else>
        <p class="text-control font-medium text-ink">{{ t('backlog.plan.panel.writingPlan', { agent: agentName }) }}</p>
        <ol class="flex flex-col gap-1 text-caption text-muted">
          <li v-for="(step, index) in PLAN_STEPS" :key="step">
            {{ index < PLAN_STEPS.length - 1 ? '✓' : '…' }} {{ step }}
          </li>
        </ol>
        <p v-if="current.interim" class="whitespace-pre-wrap text-caption text-muted">{{ current.interim }}</p>
        <template v-if="pendingQuestion">
          <p class="text-control text-ink">{{ t('backlog.plan.panel.pendingQuestion') }}</p>
          <UiButton class="self-start" variant="approve" size="sm" @press="decisions.setOpen(true)">{{ t('decisions.answer') }}</UiButton>
        </template>
      </template>
      <div class="flex flex-wrap gap-2">
        <UiButton
          v-if="current.interim && !pendingQuestion"
          variant="quiet"
          size="sm"
          @press="itemPlan.promoteInterim(item.id)"
        >
          {{ t('backlog.plan.panel.useLastReply') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" @press="itemPlan.cancel(item.id)">{{ t('common.cancel') }}</UiButton>
      </div>
    </template>

    <template v-else-if="current.state === 'proposto' && !simplified">
      <template v-if="parsed.lots.length">
        <p class="text-label font-semibold text-ink">
          {{ agentName }} {{ lotsLabel(parsed.lots.length, parsed.estimate) }}
        </p>
        <ol class="flex flex-col gap-1.5">
          <li v-for="lot in parsed.lots" :key="lot.n" class="text-control text-ink">
            <b>{{ lot.n }}. {{ lot.title }}</b>
            <span v-if="lot.meta" class="block text-caption text-muted">{{ lot.meta }}</span>
            <p v-if="lot.tasks" class="text-caption text-muted">{{ lot.tasks }}</p>
          </li>
        </ol>
        <p v-if="parsed.risk" class="text-caption text-ink">{{ t('backlog.plan.panel.riskPrefix', { risk: parsed.risk }) }}</p>
        <div v-if="parsed.tags.length" class="flex flex-wrap items-center gap-1.5">
          <span class="text-caption text-muted">{{ t('backlog.plan.panel.suggestedTags') }}</span>
          <UiMarker v-for="tag in parsed.tags" :key="tag" :tone="tagMarkerTone(tag)" class="text-meta">{{ tagLabel(tag) }}</UiMarker>
        </div>
        <MarkdownText v-if="parsed.summary" :text="parsed.summary" class="text-caption! text-muted!" />
      </template>
      <template v-else>
        <p class="text-label font-semibold text-ink">{{ t('backlog.plan.panel.proposalFrom', { agent: agentName }) }}</p>
        <MarkdownText v-if="current.proposal" :text="current.proposal" />
      </template>
      <div class="flex flex-wrap gap-2">
        <UiButton variant="approve" size="lg" @press="itemPlan.accept(item.id)">{{ t('backlog.plan.panel.approvePlan') }}</UiButton>
        <UiButton variant="primary" size="lg" @press="acceptAndRun(item.id)">{{ t('backlog.plan.panel.approveAndRun') }}</UiButton>
        <button
          type="button"
          :class="[ADJUST_BUTTON_BASE_CLASSES, adjusting ? ADJUST_BUTTON_ACTIVE_CLASSES : ADJUST_BUTTON_IDLE_CLASSES]"
          :aria-expanded="adjusting"
          @click="adjusting = !adjusting"
        >
          <UiIcon :path="ADJUST_ICON_PATH" :size="14" />
          <span>{{ t('backlog.plan.panel.adjust') }}</span>
        </button>
        <UiConfirm
          :label="t('backlog.plan.panel.discard')"
          :message="t('backlog.plan.panel.discardMessage')"
          :confirm-label="t('backlog.plan.panel.discardConfirm')"
          @confirm="itemPlan.discard(item.id)"
        />
      </div>
      <div v-if="adjusting" class="flex flex-col gap-1.5 border-l-[1.5px] border-ink-pen pl-3">
        <span class="font-hand text-annotation text-ink-pen">{{ t('backlog.plan.panel.adjustHint') }}</span>
        <PlanAdjustForm @submit="sendAdjust" />
        <p v-if="item.planNote" class="line-clamp-2 text-meta text-muted">{{ t('backlog.plan.panel.noteContextPrefix') }} {{ item.planNote }}</p>
      </div>
    </template>

    <template v-else>
      <p class="text-control font-medium text-ink">{{ current.plan?.name }}</p>
      <p class="text-caption text-muted">{{ current.plan?.meta }}</p>
      <p v-if="current.plan?.meta !== REVIEWED_PLAN_META && (props.item.column ?? DEFAULT_COLUMN) === DEFAULT_COLUMN" class="text-caption text-muted">{{ t('backlog.plan.panel.unreviewedHint', { ready: COLUMN_LABEL.Ready }) }}</p>
      <UiButton v-if="canUnlink" class="self-start" variant="quiet" size="sm" @press="itemPlan.unlink(item.id)">{{ t('backlog.plan.panel.unlink') }}</UiButton>
    </template>
  </div>
</template>
