<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiProgress from '../../ui/UiProgress.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { PLAN_HINT, type BacklogItem, type BacklogState } from './backlogTypes'
import PlanAdjustForm from './PlanAdjustForm.vue'
import { planSummaryLabel, type PlanBreakdown } from './planBreakdown'
import { useItemPlan } from './useItemPlan'
import { useRunItem } from './useRunItem'

const props = defineProps<{
  item: BacklogItem
  state: BacklogState
  breakdown: PlanBreakdown
}>()

const emit = defineEmits<{
  'open-plan': []
}>()

const { t } = useI18n()

const CARD_CLASSES = 'flex flex-col gap-2.5 rounded-md border border-line bg-surface-2 p-3'
const TITLE_CLASSES = 'text-label font-semibold text-ink'
const SUMMARY_CLASSES = 'text-control font-semibold text-ink'
const HINT_CLASSES = 'text-caption text-muted'
const PROGRESS_META_CLASSES = 'text-caption text-muted'
const SECONDARY_BUTTON_CLASSES = `inline-flex h-9 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-md border px-3.5 text-control font-medium transition-colors ${INK_FOCUS_CLASSES}`
const ADJUST_BUTTON_BASE_CLASSES = SECONDARY_BUTTON_CLASSES
const ADJUST_BUTTON_IDLE_CLASSES = 'border-line bg-surface text-ink hover:border-ink/40 hover:bg-hover'
const ADJUST_BUTTON_ACTIVE_CLASSES = 'border-ink-pen bg-accent-soft text-ink-pen'
const VIEW_PLAN_BUTTON_CLASSES = `inline-flex h-8 w-full cursor-pointer items-center justify-center gap-1.5 rounded-md border border-line bg-surface px-3 text-caption font-medium text-ink transition-colors hover:border-ink/40 hover:bg-hover ${INK_FOCUS_CLASSES}`
const ADJUST_ICON_PATH = 'M2.5 4.5h11M2.5 8h11M2.5 11.5h11M5.5 3v3M10.5 6.5v3M7 10v3'
const VIEW_PLAN_ICON_PATH = 'M3 2.5h6l3.5 3.5v7.5a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1v-10a1 1 0 0 1 1-1zM9 2.5V6h3.5M4.5 8.5h5M4.5 11h3.5'

const itemPlan = useItemPlan()
const runItem = useRunItem()
const adjusting = ref(false)
const approving = ref(false)

function approve(andImplement = false): void {
  if (approving.value) return
  approving.value = true
  try {
    itemPlan.accept(props.item.id)
    if (andImplement && runItem.canRun(props.item.id)) {
      void runItem.run(props.item.id)
    }
  } finally {
    approving.value = false
  }
}

function sendAdjust(text: string): void {
  void itemPlan.adjust(props.item.id, text)
  adjusting.value = false
}
</script>

<template>
  <section :class="CARD_CLASSES" data-testid="plan-summary-card">
    <h3 :class="TITLE_CLASSES">{{ t('backlog.modal.planHeading') }}</h3>
    <p :class="SUMMARY_CLASSES">
      {{ planSummaryLabel(breakdown.steps.length, breakdown.estimate) }}
    </p>

    <template v-if="state === 'proposto'">
      <UiProgress :value="100" tone="warn" />
    </template>
    <template v-else-if="breakdown.progress">
      <UiProgress :value="breakdown.progress.percent" tone="ok" />
      <p :class="PROGRESS_META_CLASSES">
        {{ t('backlog.plan.panel.stepsDone', { done: breakdown.progress.done, total: breakdown.progress.total }) }}
      </p>
    </template>

    <p :class="HINT_CLASSES">{{ PLAN_HINT[state] }}</p>

    <div v-if="state === 'proposto'" class="flex flex-wrap items-center gap-2 pt-0.5">
      <UiButton
        variant="approve"
        size="lg"
        :disabled="approving"
        data-testid="plan-accept"
        @press="approve(false)"
      >
        {{ t('backlog.plan.panel.approvePlan') }}
      </UiButton>
      <UiButton
        variant="primary"
        size="lg"
        :disabled="approving || !runItem.canRun(props.item.id)"
        data-testid="plan-accept-and-run"
        @press="approve(true)"
      >
        {{ t('backlog.plan.panel.approveAndRun') }}
      </UiButton>
      <button
        type="button"
        :class="[ADJUST_BUTTON_BASE_CLASSES, adjusting ? ADJUST_BUTTON_ACTIVE_CLASSES : ADJUST_BUTTON_IDLE_CLASSES]"
        :aria-expanded="adjusting"
        data-testid="plan-adjust-toggle"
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

    <div v-if="state === 'proposto' && adjusting" class="flex flex-col gap-1.5 border-l-[1.5px] border-ink-pen pl-3">
      <span class="font-hand text-annotation text-ink-pen">{{ t('backlog.plan.panel.adjustHint') }}</span>
      <PlanAdjustForm @submit="sendAdjust" />
    </div>

    <button
      type="button"
      :class="VIEW_PLAN_BUTTON_CLASSES"
      data-testid="plan-view-full"
      @click="emit('open-plan')"
    >
      <UiIcon :path="VIEW_PLAN_ICON_PATH" :size="13" />
      <span>{{ t('backlog.plan.panel.viewFullPlan') }}</span>
    </button>
  </section>
</template>
