<script lang="ts">
import type { ScriptBlock } from './backlogTypes'

export interface BreakdownStepPatch {
  stepId: string
  n: number
  title: string
  who?: string
  goal: string
  tasks: string[]
  script?: ScriptBlock
}
</script>

<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from '../team/AgentPortrait.vue'
import MarkdownText from '../team/MarkdownText.vue'
import { useRoster } from '../team/useRoster'
import type { ModelTier } from '../team/teamApi'
import { useStepRoutes } from '../routing/useStepRoutes'
import { formatItemUsage, type ItemUsage } from '../team/itemUsage'
import { showsStepStatus, toggleStep } from './breakdownAccordion'
import { FLOW_STATE_LABEL, MICRO_STATUS_BADGE } from './backlogLabels'
import { MICRO_EXPLANATION, MICRO_SUMMARY } from './backlogTypes'
import MicroTaskScript, { isScriptValid } from './MicroTaskScript.vue'
import { finishedSteps, type BreakdownStep, type PlanBreakdown } from './planBreakdown'

interface StepEditDraft {
  title: string
  who: string
  goal: string
  tasks: string
  scriptOpen: boolean
  hasScript: boolean
  context: string
  files: string
  steps: string
  done: string
  limits: string
}

const props = defineProps<{
  breakdown: PlanBreakdown
  leader: string
  projectId?: number
  itemId?: string
  stageUsage?: Readonly<Record<string, ItemUsage>>
  editable?: boolean
  savingStepId?: string | null
  editError?: string | null
}>()

const emit = defineEmits<{
  'open-stage': [stageId: string]
  'save-step': [patch: BreakdownStepPatch]
}>()

const { t } = useI18n()
const expanded = defineModel<Set<string>>('expanded', { required: true })
const listRoot = ref<HTMLElement>()
const roster = useRoster()
const stepRoutes = useStepRoutes()

const AUTO_ROUTE_VALUE = 'auto'
const TIER_VALUES: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const EFFORT_VALUES = ['low', 'medium', 'high', 'xhigh', 'max'] as const

const tierOptions = computed(() => [
  { label: t('routing.tier.auto'), value: AUTO_ROUTE_VALUE },
  ...TIER_VALUES.map((value) => ({ label: t(`routing.tier.${value}`), value })),
])

const effortOptions = computed(() => [
  { label: t('routing.tier.auto'), value: AUTO_ROUTE_VALUE },
  ...EFFORT_VALUES.map((value) => ({ label: t(`economy.config.effort.${value}`), value })),
])

function stepRouteOf(agent?: string) {
  if (props.projectId === undefined || !props.itemId || !agent) return undefined
  return stepRoutes.routeFor(props.projectId, props.itemId, agent)
}

function stepTierOf(agent?: string): string {
  const route = stepRouteOf(agent)
  if (!route || !stepRoutes.isOverridden(route) || route.tier === null) return AUTO_ROUTE_VALUE
  return route.tier
}

function stepEffortOf(agent?: string): string {
  const route = stepRouteOf(agent)
  if (!route || !stepRoutes.isOverridden(route) || route.effort === null) return AUTO_ROUTE_VALUE
  return route.effort
}

function onStepTierChange(agent: string, value: string): void {
  if (props.projectId === undefined || !props.itemId) return
  void stepRoutes.setAgentOverride(props.projectId, props.itemId, agent, {
    tier: value === AUTO_ROUTE_VALUE ? null : (value as ModelTier),
  })
}

function onStepEffortChange(agent: string, value: string): void {
  if (props.projectId === undefined || !props.itemId) return
  void stepRoutes.setAgentOverride(props.projectId, props.itemId, agent, {
    effort: value === AUTO_ROUTE_VALUE ? null : value,
  })
}

const editingStepId = ref<string | null>(null)
const draft = ref<StepEditDraft | null>(null)
const localError = ref<string | null>(null)
const titleInputRef = ref<HTMLInputElement | HTMLInputElement[] | null>(null)

const MICRO_PORTRAIT_SIZE = 20
const LIST_SEPARATOR = ','
const LIST_JOINER = ', '
const LINE_SEPARATOR = '\n'
const EDIT_ICON_PATH = 'M11.5 2.5a1.4 1.4 0 0 1 2 2L5.5 12.5l-3 .75.75-3z'
const HEADER_TITLE_CLASSES = 'text-label font-semibold text-muted'
const ROW_CARD_CLASSES = 'group flex flex-col gap-2 rounded-md border border-line p-3'
const ROW_BUTTON_CLASSES =
  'flex min-w-0 flex-1 cursor-pointer flex-wrap items-center gap-2 text-left text-control text-ink hover:opacity-80 focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent'
const BADGES_WRAP_CLASSES = 'ml-auto flex flex-wrap items-center gap-2 max-md:w-full max-md:pl-5'
const EDIT_BUTTON_CLASSES = `inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 py-0.5 text-tiny font-medium text-muted opacity-0 transition-opacity hover:border-ink/40 hover:bg-hover hover:text-ink group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 max-md:opacity-100 ${INK_FOCUS_CLASSES}`
const FALLBACK_PANEL_CLASSES = 'flex flex-col gap-2 rounded-md bg-surface-2 p-3 text-caption'
const FIELD_LABEL_CLASSES = 'text-tiny font-medium text-muted'
const INPUT_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface px-2.5 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const TEXTAREA_CLASSES = `w-full min-w-0 rounded-md border border-line bg-surface px-2.5 py-1.5 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

const doneCount = computed(() => finishedSteps(props.breakdown))
const hasAnyValidScript = computed(() =>
  props.breakdown.steps.some((step) => step.script !== undefined && isScriptValid(step.script)),
)

function canEditStep(step: BreakdownStep): boolean {
  return props.editable === true && step.status !== 'em andamento'
}

function linesOf(text: string): string[] {
  return text
    .split(LINE_SEPARATOR)
    .map((line) => line.trim())
    .filter((line) => line !== '')
}

function listOf(text: string): string[] {
  return text
    .split(LIST_SEPARATOR)
    .map((value) => value.trim())
    .filter((value) => value !== '')
}

function whoOptions(currentWho: string): { value: string; label: string }[] {
  const options = [
    { value: '', label: t('backlog.plan.breakdown.editWhoNone') },
    ...roster.agents.map((agent) => ({ value: agent.id, label: agent.name })),
  ]
  const trimmed = currentWho.trim()
  return trimmed === '' || options.some((option) => option.value === trimmed)
    ? options
    : [...options, { value: trimmed, label: trimmed }]
}

async function startEdit(step: BreakdownStep): Promise<void> {
  if (!canEditStep(step)) return
  localError.value = null
  editingStepId.value = step.id
  draft.value = {
    title: step.title,
    who: step.who ?? '',
    goal: step.goal,
    tasks: step.tasks.join(LINE_SEPARATOR),
    scriptOpen: false,
    hasScript: step.script !== undefined,
    context: step.script?.context ?? '',
    files: step.script?.files.join(LIST_JOINER) ?? '',
    steps: step.script?.steps.join(LINE_SEPARATOR) ?? '',
    done: step.script?.done.join(LINE_SEPARATOR) ?? '',
    limits: step.script?.limits.join(LINE_SEPARATOR) ?? '',
  }
  await nextTick()
  const el = Array.isArray(titleInputRef.value) ? titleInputRef.value[0] : titleInputRef.value
  el?.focus()
}

function cancelEdit(): void {
  if (props.savingStepId) return
  editingStepId.value = null
  draft.value = null
  localError.value = null
}

function submitEdit(step: BreakdownStep): void {
  if (!draft.value || props.savingStepId) return
  const title = draft.value.title.trim()
  if (title === '') {
    localError.value = t('backlog.plan.breakdown.editTitleRequired')
    return
  }
  localError.value = null
  const who = draft.value.who.trim() || undefined
  const block: ScriptBlock = {
    context: draft.value.context.trim(),
    files: listOf(draft.value.files),
    steps: linesOf(draft.value.steps),
    done: linesOf(draft.value.done),
    limits: linesOf(draft.value.limits),
  }
  const hasScriptContent =
    draft.value.hasScript ||
    block.context !== '' ||
    [block.files, block.steps, block.done, block.limits].some((list) => list.length > 0)

  emit('save-step', {
    stepId: step.id,
    n: step.n,
    title,
    ...(who ? { who } : {}),
    goal: draft.value.goal.trim(),
    tasks: linesOf(draft.value.tasks),
    ...(hasScriptContent ? { script: block } : {}),
  })
}

watch(
  () => props.savingStepId,
  (current, previous) => {
    if (previous && !current && !props.editError && editingStepId.value === previous) {
      editingStepId.value = null
      draft.value = null
      localError.value = null
    }
  },
)

watch(
  () => props.editable,
  (isEditable) => {
    if (!isEditable) {
      editingStepId.value = null
      draft.value = null
      localError.value = null
    }
  },
)

function panelId(stepId: string): string {
  return `breakdown-step-${stepId}`
}

function toggle(stepId: string): void {
  expanded.value = toggleStep(expanded.value, stepId)
}

function tasksMarkdown(tasks: readonly string[]): string {
  return tasks.map((task) => `- ${task}`).join('\n')
}

function onRowKeydown(event: KeyboardEvent): void {
  if (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement) return
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp' && event.key !== 'Home' && event.key !== 'End') return
  const buttons = Array.from(listRoot.value?.querySelectorAll<HTMLButtonElement>('[data-breakdown-row]') ?? [])
  if (buttons.length === 0) return
  const currentIndex = buttons.indexOf(event.currentTarget as HTMLButtonElement)
  if (currentIndex === -1) return

  event.preventDefault()
  let nextIndex = currentIndex
  if (event.key === 'ArrowDown') nextIndex = (currentIndex + 1) % buttons.length
  else if (event.key === 'ArrowUp') nextIndex = (currentIndex - 1 + buttons.length) % buttons.length
  else if (event.key === 'Home') nextIndex = 0
  else if (event.key === 'End') nextIndex = buttons.length - 1
  buttons[nextIndex]?.focus()
}
</script>

<template>
  <section ref="listRoot" class="flex flex-col gap-2" data-testid="plan-breakdown">
    <div class="flex items-baseline justify-between gap-2">
      <h3 :class="HEADER_TITLE_CLASSES">{{ t('backlog.plan.breakdown.title') }}</h3>
      <span class="text-caption text-muted">{{ MICRO_SUMMARY(breakdown.steps.length, doneCount) }}</span>
    </div>

    <div v-for="step in breakdown.steps" :key="step.id" :class="ROW_CARD_CLASSES">
      <div class="flex w-full flex-wrap items-center gap-2">
        <button
          type="button"
          data-breakdown-row
          class="flex shrink-0 cursor-pointer items-center text-control text-ink hover:opacity-80 focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent"
          :aria-expanded="expanded.has(step.id)"
          :aria-controls="panelId(step.id)"
          :aria-label="`${step.id} ${step.title}`"
          @click="toggle(step.id)"
          @keydown="onRowKeydown"
        >
          <span aria-hidden="true">{{ expanded.has(step.id) ? '▾' : '▸' }}</span>
        </button>

        <button
          type="button"
          :class="ROW_BUTTON_CLASSES"
          @click="toggle(step.id)"
        >
          <span class="min-w-0 flex-1 wrap-break-word font-medium">{{ step.title }}</span>
          <span :class="BADGES_WRAP_CLASSES">
            <AgentPortrait v-if="step.who" :who="step.who" :size="MICRO_PORTRAIT_SIZE" />
            <span v-if="step.who" class="text-tiny text-muted" data-testid="breakdown-who">{{ roster.nameOf(step.who) }}</span>
            <span
              v-if="stageUsage?.[step.id] && formatItemUsage(stageUsage[step.id]!)"
              class="rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-muted tabular-nums"
              data-testid="breakdown-usage"
            >
              {{ formatItemUsage(stageUsage[step.id]!) }}
            </span>
            <span v-if="step.layer" class="text-tiny text-muted" data-testid="breakdown-layer">{{ step.layer }}</span>
            <span v-if="step.edge" class="text-tiny text-muted" data-testid="breakdown-edge">{{ step.edge }}</span>
            <UiBadge
              v-if="showsStepStatus(step)"
              :status="MICRO_STATUS_BADGE[step.status]"
              :label="step.flowState ? FLOW_STATE_LABEL[step.flowState] : step.status"
            />
          </span>
        </button>

        <button
          v-if="canEditStep(step) && editingStepId !== step.id"
          type="button"
          :class="EDIT_BUTTON_CLASSES"
          :aria-label="t('backlog.plan.breakdown.editStep', { title: step.title })"
          :title="t('backlog.plan.breakdown.editStep', { title: step.title })"
          :data-testid="`breakdown-edit-${step.id}`"
          @click.stop="startEdit(step)"
        >
          <UiIcon :path="EDIT_ICON_PATH" :size="12" />
          <span>{{ t('backlog.plan.breakdown.editLabel') }}</span>
        </button>
      </div>

      <form
        v-if="editingStepId === step.id && draft"
        class="flex flex-col gap-2.5 border-t border-line/70 pt-2.5"
        :data-testid="`breakdown-edit-form-${step.id}`"
        @submit.prevent="submitEdit(step)"
        @keydown.esc.stop="cancelEdit"
      >
        <div class="grid gap-2 sm:grid-cols-[1fr_11rem]">
          <label class="flex flex-col gap-1">
            <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editTitleLabel') }}</span>
            <input
              ref="titleInputRef"
              v-model="draft.title"
              type="text"
              :class="INPUT_CLASSES"
              data-testid="breakdown-edit-title"
            />
          </label>
          <label class="flex flex-col gap-1">
            <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editWhoLabel') }}</span>
            <select
              v-model="draft.who"
              :class="`${INPUT_CLASSES} cursor-pointer`"
              data-testid="breakdown-edit-who"
            >
              <option v-for="opt in whoOptions(draft.who)" :key="opt.value" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
          </label>
        </div>

        <label class="flex flex-col gap-1">
          <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editGoalLabel') }}</span>
          <input
            v-model="draft.goal"
            type="text"
            :class="INPUT_CLASSES"
            data-testid="breakdown-edit-goal"
          />
        </label>

        <label class="flex flex-col gap-1">
          <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editTasksLabel') }}</span>
          <textarea
            v-model="draft.tasks"
            rows="3"
            :class="TEXTAREA_CLASSES"
            data-testid="breakdown-edit-tasks"
          />
        </label>

        <div v-if="draft.hasScript" class="flex flex-col gap-2">
          <button
            type="button"
            class="self-start cursor-pointer text-tiny font-medium text-muted hover:text-ink"
            @click="draft.scriptOpen = !draft.scriptOpen"
          >
            {{ draft.scriptOpen ? '▾' : '▸' }} {{ t('backlog.plan.breakdown.editScriptToggle') }}
          </button>
          <div v-if="draft.scriptOpen" class="flex flex-col gap-2 rounded-md bg-surface-2 p-2.5">
            <label class="flex flex-col gap-1">
              <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editContextLabel') }}</span>
              <textarea v-model="draft.context" rows="2" :class="TEXTAREA_CLASSES" />
            </label>
            <label class="flex flex-col gap-1">
              <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editFilesLabel') }}</span>
              <input v-model="draft.files" type="text" :class="INPUT_CLASSES" />
            </label>
            <label class="flex flex-col gap-1">
              <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editStepsLabel') }}</span>
              <textarea v-model="draft.steps" rows="2" :class="TEXTAREA_CLASSES" />
            </label>
            <label class="flex flex-col gap-1">
              <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editDoneLabel') }}</span>
              <textarea v-model="draft.done" rows="2" :class="TEXTAREA_CLASSES" />
            </label>
            <label class="flex flex-col gap-1">
              <span :class="FIELD_LABEL_CLASSES">{{ t('backlog.plan.breakdown.editLimitsLabel') }}</span>
              <textarea v-model="draft.limits" rows="2" :class="TEXTAREA_CLASSES" />
            </label>
          </div>
        </div>

        <p v-if="localError || editError" role="alert" class="text-caption font-medium text-danger">
          {{ localError || editError }}
        </p>

        <div class="flex flex-wrap items-center justify-end gap-2">
          <UiButton
            variant="quiet"
            size="sm"
            :disabled="savingStepId === step.id"
            @press="cancelEdit"
          >
            {{ t('common.cancel') }}
          </UiButton>
          <UiButton
            variant="primary"
            size="sm"
            :disabled="savingStepId === step.id"
            data-testid="breakdown-edit-save"
            @press="submitEdit(step)"
          >
            {{ t('backlog.plan.breakdown.editSave') }}
          </UiButton>
        </div>
      </form>

      <div v-show="editingStepId !== step.id && expanded.has(step.id)" :id="panelId(step.id)" class="flex flex-col gap-2">
        <MicroTaskScript
          v-if="step.script && isScriptValid(step.script)"
          :script="step.script"
          :who="step.who"
          :leader="leader"
        />
        <div v-else :class="FALLBACK_PANEL_CLASSES">
          <div v-if="step.tasks.length" class="flex flex-col gap-1">
            <h4 class="font-semibold text-ink">{{ t('backlog.plan.breakdown.tasksHeading') }}</h4>
            <MarkdownText :text="tasksMarkdown(step.tasks)" class="text-caption text-muted" />
          </div>
          <div v-if="step.goal" class="flex flex-col gap-1">
            <h4 class="font-semibold text-ink">{{ t('backlog.plan.breakdown.doneHeading') }}</h4>
            <MarkdownText :text="step.goal" class="text-caption text-muted" />
          </div>
        </div>

        <div
          v-if="projectId !== undefined && itemId && step.who"
          class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line/70 bg-surface-2/50 px-2.5 py-2"
          :data-testid="`breakdown-step-routing-${step.id}`"
        >
          <div class="flex min-w-0 items-center gap-2">
            <span class="text-tiny font-medium text-muted">{{ t('backlog.plan.breakdown.stepRoutingLabel') }}</span>
            <code
              v-if="stepRouteOf(step.who)?.model"
              class="rounded-sm bg-surface px-1.5 py-0.5 text-[11px] text-ink"
            >
              {{ stepRouteOf(step.who)?.model }}
            </code>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <select
              :value="stepTierOf(step.who)"
              :aria-label="t('backlog.plan.breakdown.stepModelLabel')"
              class="h-7 cursor-pointer rounded-sm border border-line bg-surface px-2 text-tiny text-ink focus:border-ink focus:outline-none"
              :data-testid="`step-route-select-${step.who}`"
              @change="onStepTierChange(step.who!, ($event.target as HTMLSelectElement).value)"
            >
              <option v-for="opt in tierOptions" :key="opt.value" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
            <select
              :value="stepEffortOf(step.who)"
              :aria-label="t('backlog.plan.breakdown.stepEffortLabel')"
              class="h-7 cursor-pointer rounded-sm border border-line bg-surface px-2 text-tiny text-ink focus:border-ink focus:outline-none"
              :data-testid="`step-route-effort-${step.who}`"
              @change="onStepEffortChange(step.who!, ($event.target as HTMLSelectElement).value)"
            >
              <option v-for="opt in effortOptions" :key="opt.value" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
          </div>
        </div>
      </div>
    </div>

    <p v-if="hasAnyValidScript" class="text-caption text-muted">{{ MICRO_EXPLANATION(leader) }}</p>
  </section>
</template>
