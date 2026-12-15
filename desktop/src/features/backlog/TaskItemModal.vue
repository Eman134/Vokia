<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiMarker from '../../ui/UiMarker.vue'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiChip from '../../ui/UiChip.vue'
import {
  AUTO_CLOSED_LABEL,
  BADGE_DOT,
  CLOSED_BY_AUTOMATIC,
  colorVar,
  COLUMN_CHIP,
  DEFAULT_FEATURE_COLOR,
  DONE_COLUMN_NAME,
  FEATURE_COLOR,
  ORIGIN_LABEL,
  REOPEN_LABEL,
  REOPEN_MOTIVE_PLACEHOLDER,
  STATE_BADGE,
} from './backlogLabels'
import { returnTask } from './backlogApi'
import { effectivePlanState } from './cardAction'
import { FIBONACCI_EFFORT_META } from './effort'
import { useFeed } from '../team/useFeed'
import { useDecisions } from '../decisions/useDecisions'
import TaskBtwDialog from './TaskBtwDialog.vue'
import CardDiffModal from './CardDiffModal.vue'
import { openCardPr, checkCardPr, type PrStatusReport } from './cardDeliveryApi'
import { useProjects } from '../projects/useProjects'
import { fetchPlanArtifact, setArtifactCriterion, type PlanArtifactDetail } from '../artifacts/artifactApi'
import ContextGraphModal from '../memory/ContextGraphModal.vue'
import { SUGGESTED_TAGS, TAG_MAX_LENGTH, tagLabel, tagMarkerTone } from './tags'
import {
  COLUMN_LABEL,
  CONVERSATIONS_LABEL,
  DEFAULT_COLUMN,
  isUnassigned,
  MAIN_ACTION_LABEL,
  UNASSIGNED_TEXT,
  MODAL_STATE_CHIP,
  MOVABLE_COLUMNS,
  OTHER_INPUT_LABEL,
  OTHER_OPTION,
  OTHER_PLACEHOLDER,
  PLAN_HINT,
  QUESTIONS_TITLE,
  type BacklogColumn,
  type BacklogItem,
  type BacklogTag,
  type TaskExecutionStyle,
  type WorkspaceMode,
  type TriageQuestion,
} from './backlogTypes'
import AcceptanceCriteria from './AcceptanceCriteria.vue'
import LinkedTo from './LinkedTo.vue'
import PlanBreakdown, { type BreakdownStepPatch } from './PlanBreakdown.vue'
import PlanDocumentEditor from '../artifacts/PlanDocumentEditor.vue'
import { getCardUsageSummary, setCardBudgetAndModel, type CardUsageSummary } from './cardUsageApi'
import { joinTasks, parseProposal, serializeProposal, type ProposalLot } from './planProposal'
import { firstPendingStepId } from './breakdownAccordion'
import PlanPanel from './PlanPanel.vue'
import PlanSummaryCard from './PlanSummaryCard.vue'
import { stagesOf } from '../artifacts/planProgress'
import { breakdownOf } from './planBreakdown'
import { useStageFlow } from './useStageFlow'
import { useBacklog } from './useBacklog'
import { useItemQuestions } from './useItemQuestions'
import { useItemPlan } from './useItemPlan'
import { useRunItem } from './useRunItem'
import { useTriage } from './useTriage'
import { trapFocus } from './dialogFocus'
import { useRoster } from '../team/useRoster'
import { useItemUsage, useItemUsageBreakdown } from '../team/useItemUsage'
import { formatCostUsd, formatThinkingDuration } from '../team/messageUsageFormat'
import AgentPortrait from '../team/AgentPortrait.vue'
import { agentName, DEFAULT_RECIPIENT } from '../team/agents'
import { useNavigation } from '../../shell/useNavigation'
import { extractAttachments } from '../attachments/attachmentBlock'
import AttachmentPreviewList from '../attachments/AttachmentPreviewList.vue'
import MarkdownText from '../team/MarkdownText.vue'
import AgentPicker from '../agents/AgentPicker.vue'
import type { Agent } from '../team/events'
import { activityTime } from './activityTime'
import { effectiveLastActivityAt, openQuestionsCount } from './backlogFilters'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

type PendingConfirm = 'archive' | 'delete' | 'discard-plan' | null

const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'w-215 max-w-full rounded-md border border-line bg-surface shadow-paper'
// O backdrop tem p-4 (2rem no total): o diálogo rola por dentro em vez de passar da janela.
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col overflow-hidden'
const OTHER_INPUT_CLASSES = 'h-9 w-full rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint'
const HEADER_PILL_CLASSES = `inline-flex cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 py-0.5 text-tiny font-medium text-muted hover:text-ink ${INK_FOCUS_CLASSES}`
const POPOVER_CLASSES = 'absolute z-30 mt-1.5 rounded-md border border-line bg-surface p-1 shadow-paper'
const MENU_ITEM_BASE = `flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const MENU_ITEM_CLASSES = `${MENU_ITEM_BASE} text-ink hover:bg-hover`
const MENU_ITEM_DANGER_CLASSES = `${MENU_ITEM_BASE} text-danger hover:bg-danger/10`
const CONFIRM_OVERLAY_CLASSES = 'fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4'
const CONFIRM_FRAME_CLASSES = 'relative w-100 max-w-full rounded-md border border-line bg-surface p-5 shadow-paper'
const { t, locale } = useI18n()

const backlog = useBacklog()
const itemQuestions = useItemQuestions()
const itemPlan = useItemPlan()
const runItem = useRunItem()
const stageFlow = useStageFlow()
const triage = useTriage()
const roster = useRoster()
const navigation = useNavigation()
const feed = useFeed()
const btwOpen = ref(false)
const btwAgent = computed(() => (item.value && !isUnassigned(item.value) ? item.value.who : DEFAULT_RECIPIENT))

function openBtwThread(): void {
  btwOpen.value = false
  openThread()
}
const leaderName = computed(() => agentName(DEFAULT_RECIPIENT))
const reopening = ref(false)
const reopenMotive = ref('')
const requestingReviewChange = ref(false)
const reviewChangeMotive = ref('')
const triageNewStageOnly = ref(true)
const submittingReviewChange = ref(false)
const titleId = useId()
const confirmTitleId = useId()
const dialog = ref<HTMLElement>()
const confirmDialog = ref<HTMLElement>()
const confirmCancelBtn = ref<{ $el: HTMLElement } | null>(null)
const statusMenuRef = ref<HTMLElement>()
const moreMenuRef = ref<HTMLElement>()
const statusMenuOpen = ref(false)
const moreMenuOpen = ref(false)
const pendingConfirm = ref<PendingConfirm>(null)
const stopping = ref(false)
const addingTag = ref(false)
const newTag = ref('')
const expandedMicro = ref(new Set<string>())
const savingMicroStepId = ref<string | null>(null)
const microEditError = ref<string | null>(null)
const parentStack = ref<string[]>([])
const answerDrafts = ref<Record<string, string>>({})
let previousFocus: HTMLElement | null = null
let confirmOrigin: HTMLElement | null = null

const item = computed(() => backlog.openItem)
const pendingQuestions = computed(() =>
  (item.value?.questions ?? []).filter((question) => !question.selected?.trim()),
)
const usage = useItemUsage(() => item.value?.id)
const usageBreakdown = useItemUsageBreakdown(() => item.value?.id)
const descriptionContent = computed(() => extractAttachments(item.value?.description ?? ''))

// O motivo é obrigatório; o líder recebe a task de volta e o card sai de Done.
async function reopen(): Promise<void> {
  const projectId = backlog.loadedProjectId
  const current = item.value
  const motive = reopenMotive.value.trim()
  if (projectId === null || current === null || motive === '') return
  reopenMotive.value = ''
  reopening.value = false
  try {
    await returnTask(projectId, current.id, motive)
  } catch (error) {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  }
}

async function submitReviewChange(): Promise<void> {
  const projectId = backlog.loadedProjectId
  const current = item.value
  const motive = reviewChangeMotive.value.trim()
  if (projectId === null || current === null || motive === '' || submittingReviewChange.value) return
  submittingReviewChange.value = true
  const instruction = triageNewStageOnly.value
    ? `[Nova etapa] Triar apenas esta nova etapa, adicionar ao plano existente (save_item_plan) e executar: ${motive}`
    : motive
  reviewChangeMotive.value = ''
  requestingReviewChange.value = false
  try {
    await returnTask(projectId, current.id, instruction)
  } catch (error) {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  } finally {
    submittingReviewChange.value = false
  }
}

function reopenManual(): void {
  if (!item.value) return
  backlog.moveTo(item.value.id, DEFAULT_COLUMN)
}

const column = computed(() => item.value?.column ?? DEFAULT_COLUMN)
const statusChip = computed(() => COLUMN_CHIP[column.value])
// Só o card concluído pela validação automática pode ser reaberto por aqui; o manual o usuário mesmo moveu.
const autoClosed = computed(() => column.value === DONE_COLUMN_NAME && item.value?.closedBy === CLOSED_BY_AUTOMATIC)
const decisions = useDecisions()
const pendingReviewDecision = computed(() =>
  item.value
    ? (decisions.pending.find(
        (d) => d.itemId === item.value!.id && (d.kind === 'revisao' || d.kind === 'validacao'),
      ) ?? null)
    : null,
)
async function approvePendingReview(): Promise<void> {
  if (!pendingReviewDecision.value) return
  const decision = pendingReviewDecision.value
  const answer = decision.kind === 'revisao' ? t('backlog.modal.reviewApproveLot') : t('decisions.approve')
  await decisions.answer(decision.id, answer, answer)
}
async function returnPendingReview(): Promise<void> {
  if (!pendingReviewDecision.value) return
  const decision = pendingReviewDecision.value
  const motive = reopenMotive.value.trim() || t('backlog.modal.reviewDefaultReturn')
  reopenMotive.value = ''
  await decisions.answer(decision.id, motive, motive)
}
const delegateTargets = computed(() =>
  roster.agents.filter((profile) => profile.id !== (itemPlan.planOf(item.value?.id ?? '').agent ?? DEFAULT_RECIPIENT)),
)
const isActiveRun = computed(() =>
  item.value !== null && (runItem.isRunning(item.value.id) || column.value === 'In progress'),
)
const hasActiveAgentOnItem = computed(
  () => item.value !== null && feed.activeAgentsForItems(new Set([item.value.id])).size > 0,
)
const isActivelyTriaging = computed(
  () =>
    item.value !== null &&
    (triage.isRunning(item.value.id) ||
      triage.isQueued(item.value.id) ||
      (planState.value === 'triagem' && hasActiveAgentOnItem.value)),
)
const isPlanBusy = computed(() => planState.value === 'gerando' || isActivelyTriaging.value)
const canDiscardPlan = computed(() =>
  item.value !== null && (Boolean(item.value.plan) || planState.value === 'proposto' || planState.value === 'vinculado'),
)
const suggestedTags = computed(() =>
  [...new Set([...SUGGESTED_TAGS, ...backlog.items.flatMap((current) => current.tags)])].filter(
    (tag) => !item.value?.tags.includes(tag),
  ),
)
const itemStages = computed(() => (item.value ? stagesOf(backlog.items, item.value.id) : []))
const proposal = computed(() => (item.value ? itemPlan.proposalFor(item.value) : undefined))
const breakdown = computed(() =>
  item.value
    ? breakdownOf(item.value, proposal.value, itemStages.value, stageFlow.value)
    : undefined,
)
const planState = computed(() =>
  item.value ? effectivePlanState(itemPlan.stateFor(item.value), item.value) : 'vazio',
)
const hasOwnProposal = computed(() =>
  item.value !== null && Boolean(itemPlan.planOf(item.value.id).proposal?.trim()),
)
const canEditMicrotasks = computed(() =>
  hasOwnProposal.value &&
  !isActiveRun.value &&
  !isPlanBusy.value &&
  column.value !== DONE_COLUMN_NAME &&
  (planState.value === 'proposto' || planState.value === 'vinculado'),
)

async function saveMicrotaskStep(patch: BreakdownStepPatch): Promise<void> {
  const current = item.value
  const rawProposal = current ? itemPlan.planOf(current.id).proposal : undefined
  if (!current || !rawProposal || savingMicroStepId.value) return

  savingMicroStepId.value = patch.stepId
  microEditError.value = null
  try {
    const parsed = parseProposal(rawProposal)
    const targetIndex = parsed.lots.findIndex((lot) => lot.n === patch.n)
    if (targetIndex === -1) return
    const existing = parsed.lots[targetIndex]!
    const hasScriptBlock =
      patch.script !== undefined &&
      (patch.script.context !== '' ||
        patch.script.files.length > 0 ||
        patch.script.steps.length > 0 ||
        patch.script.done.length > 0 ||
        patch.script.limits.length > 0)
    const nextScript =
      patch.who || hasScriptBlock
        ? {
            ...(existing.script ?? { block: { context: '', files: [], steps: [], done: [], limits: [] } }),
            ...(patch.who ? { who: patch.who } : {}),
            ...(patch.script ? { block: patch.script } : {}),
          }
        : undefined
    if (nextScript && !patch.who) delete nextScript.who
    const nextLot: ProposalLot = {
      ...existing,
      title: patch.title,
      meta: patch.goal,
      tasks: joinTasks(patch.tasks),
      ...(nextScript ? { script: nextScript } : {}),
    }
    const updatedLots = parsed.lots.map((lot, idx) => (idx === targetIndex ? nextLot : lot))
    const serialized = serializeProposal({ ...parsed, lots: updatedLots })
    const fresh = await itemPlan.edit(current.id, serialized, planArtifact.value?.updatedAt)
    planArtifact.value = fresh
  } catch (error) {
    microEditError.value = error instanceof Error ? error.message : String(error)
  } finally {
    savingMicroStepId.value = null
  }
}
const planArtifact = ref<PlanArtifactDetail | null>(null)
const editingFullPlan = ref(false)
const cardUsageSummary = ref<CardUsageSummary | null>(null)
const budgetDraft = ref('')
const modelDraft = ref('')
const savingBudget = ref(false)
const budgetMessage = ref<string | null>(null)
let planArtifactSeq = 0

async function loadCardUsageSummary(): Promise<void> {
  const current = item.value
  const projectId = backlog.loadedProjectId
  if (!current || projectId === null) {
    cardUsageSummary.value = null
    return
  }
  try {
    const summary = await getCardUsageSummary(projectId, current.id)
    if (item.value?.id === current.id) {
      cardUsageSummary.value = summary
      budgetDraft.value = summary.budgetUsd !== null ? String(summary.budgetUsd) : ''
      modelDraft.value = summary.preferredModel ?? ''
      budgetMessage.value = null
    }
  } catch {
    cardUsageSummary.value = null
  }
}

async function saveCardBudgetModel(): Promise<void> {
  const current = item.value
  const projectId = backlog.loadedProjectId
  if (!current || projectId === null || savingBudget.value) return
  const parsedBudget = budgetDraft.value.trim() ? Number(budgetDraft.value.trim()) : null
  const validBudget = parsedBudget !== null && Number.isFinite(parsedBudget) && parsedBudget > 0 ? parsedBudget : null
  const preferredModel = modelDraft.value.trim() || null
  savingBudget.value = true
  budgetMessage.value = null
  try {
    await setCardBudgetAndModel({
      projectId,
      itemId: current.id,
      budgetUsd: validBudget,
      preferredProvider: null,
      preferredModel,
    })
    await loadCardUsageSummary()
    budgetMessage.value = t('backlog.modal.budgetSaved')
  } finally {
    savingBudget.value = false
  }
}

function onFullPlanSaved(fresh: PlanArtifactDetail): void {
  planArtifact.value = fresh
  editingFullPlan.value = false
}

async function loadPlanArtifact(): Promise<void> {
  const current = item.value
  const projectId = backlog.loadedProjectId
  if (!current || projectId === null || (planState.value !== 'proposto' && planState.value !== 'vinculado')) {
    planArtifact.value = null
    return
  }
  const seq = (planArtifactSeq += 1)
  try {
    const fresh = await fetchPlanArtifact(projectId, current.id)
    if (seq === planArtifactSeq && item.value?.id === current.id) {
      planArtifact.value = fresh
    }
  } catch {
    if (seq === planArtifactSeq) planArtifact.value = null
  }
}

watch(
  [() => item.value?.id, planState, () => backlog.items],
  () => {
    void loadPlanArtifact()
    void loadCardUsageSummary()
  },
  { immediate: true },
)

async function togglePlanCriterion(criterionId: string): Promise<void> {
  const projectId = backlog.loadedProjectId
  const current = planArtifact.value
  const target = current?.criteria.find((c) => c.id === criterionId)
  if (projectId === null || !current || !target) return
  const done = !target.done
  target.done = done
  try {
    await setArtifactCriterion(projectId, current.id, criterionId, done)
  } catch {
    target.done = !done
  }
}

// Sem plano ou com a proposta esperando o usuário, o selo só repetiria o que o conteúdo do modal já mostra.
const showStateBadge = computed(() => planState.value !== 'vazio' && planState.value !== 'proposto')
const planText = computed(() => (planState.value === 'triagem' ? t('backlog.modal.triagePlanText') : undefined))

function responsibleLabel(current: BacklogItem): string {
  if (!isUnassigned(current)) return roster.nameOf(current.who)
  return triage.isWithoutLeader(current.id) ? t('backlog.modal.noLeaderText') : UNASSIGNED_TEXT
}

const openTasksCountByAgent = computed<Record<string, number>>(() => {
  const counts: Record<string, number> = {}
  for (const current of backlog.items) {
    if ((current.column ?? DEFAULT_COLUMN) === DONE_COLUMN_NAME) continue
    if (!isUnassigned(current)) {
      counts[current.who] = (counts[current.who] ?? 0) + 1
    }
  }
  return counts
})

function openTasksLabel(count: number): string {
  return t('backlog.modal.openTasksCount', { count }, count)
}

function onAssignOwner(agentId: Agent | null): void {
  if (!item.value || !agentId) return
  backlog.assignOwner(item.value.id, agentId)
}

type ExecutionStyleChoice = 'auto' | TaskExecutionStyle

const executionStyleOptions = computed<readonly { value: ExecutionStyleChoice; label: string }[]>(() => [
  { value: 'auto', label: t('backlog.modal.executionStyleAuto') },
  { value: 'team', label: t('backlog.modal.executionStyleTeam') },
  { value: 'solo', label: t('backlog.modal.executionStyleSolo') },
])

const currentExecutionStyleChoice = computed<ExecutionStyleChoice>(() => item.value?.executionStyle ?? 'auto')

const executionStyleHint = computed(() => {
  if (currentExecutionStyleChoice.value === 'solo') return t('backlog.modal.executionStyleHintSolo')
  if (currentExecutionStyleChoice.value === 'team') return t('backlog.modal.executionStyleHintTeam')
  return t('backlog.modal.executionStyleHintAuto')
})

function onExecutionStyleChange(choice: ExecutionStyleChoice): void {
  if (!item.value || isActiveRun.value) return
  void backlog.setItemExecutionStyle(item.value.id, choice === 'auto' ? null : choice)
}

const SELECT_CLASSES =
  'h-7 w-full cursor-pointer rounded-sm border border-line bg-surface px-2 text-caption text-ink focus:border-ink focus:outline-none disabled:cursor-not-allowed disabled:opacity-60'

const workspaceModeOptions = computed<readonly { value: WorkspaceMode; label: string }[]>(() => [
  { value: 'auto', label: t('backlog.workspace.modeAuto') },
  { value: 'worktree', label: t('backlog.workspace.modeWorktree') },
  { value: 'local', label: t('backlog.workspace.modeLocal') },
])

const currentWorkspaceMode = computed<WorkspaceMode>(() => item.value?.workspaceMode ?? 'auto')

function onWorkspaceModeChange(mode: WorkspaceMode): void {
  if (!item.value || isActiveRun.value) return
  void backlog.setItemWorkspaceMode(item.value.id, mode)
}

function onDelegateTo(agentId: Agent | null): void {
  if (!item.value || !agentId) return
  const style: TaskExecutionStyle = item.value.executionStyle === 'team' ? 'team' : 'solo'
  if (style === 'solo' && item.value.executionStyle !== 'solo') {
    void backlog.setItemExecutionStyle(item.value.id, 'solo')
  }
  void runItem.run(item.value.id, agentId, { executionStyle: style })
}

function onSprintChange(event: Event): void {
  if (!item.value) return
  const target = event.target as HTMLSelectElement
  const sprintId = target.value.trim() || null
  void backlog.setItemSprint(item.value.id, sprintId)
}

function onEffortChange(event: Event): void {
  if (!item.value) return
  const target = event.target as HTMLSelectElement
  const parsed = Number(target.value)
  const effort = target.value.trim() && Number.isFinite(parsed) ? parsed : null
  void backlog.setItemEffort(item.value.id, effort)
}

function formatLastActivity(ms: number | null): string | undefined {
  if (ms === null) return undefined
  return new Date(ms).toLocaleString(locale.value, { dateStyle: 'short', timeStyle: 'short' })
}

const showMoreDetails = ref(false)
const summaryDetails = computed(() => {
  const rows: [string, string | undefined][] = [
    [t('backlog.modal.detailCost'), usage.value.turns > 0 ? (formatCostUsd(usage.value.costUsd) ?? undefined) : undefined],
    [t('backlog.modal.detailTime'), usage.value.workMs > 0 ? (formatThinkingDuration(usage.value.workMs) ?? undefined) : undefined],
  ]
  return rows.filter((row): row is [string, string] => Boolean(row[1]))
})

const secondaryDetails = computed(() => {
  const current = item.value
  if (!current) return []
  const interactionCount = current.interactionCount ?? 0
  const openQuestions = openQuestionsCount(current)
  const interactionsLabel =
    interactionCount > 0 || openQuestions > 0
      ? openQuestions > 0
        ? t('backlog.modal.detailInteractionsOpen', { total: interactionCount, open: openQuestions }, openQuestions)
        : `${interactionCount}`
      : undefined
  const lastActivityLabel = formatLastActivity(effectiveLastActivityAt(current))
  const rows: [string, string | undefined][] = [
    [t('backlog.modal.detailType'), current.type === 'feature' ? t('backlog.modal.detailTypeFeature') : t('backlog.modal.detailTypeTask')],
    [t('backlog.modal.detailOpenedBy'), current.by],
    [t('backlog.modal.detailOrigin'), ORIGIN_LABEL[current.origin]],
    [t('backlog.modal.detailFeature'), current.feature],
    [t('backlog.modal.detailPriority'), current.priority],
    [t('backlog.modal.detailEstimate'), current.estimate],
    [t('backlog.modal.detailInteractions'), interactionsLabel],
    [t('backlog.modal.detailLastActivity'), lastActivityLabel],
  ]
  return rows.filter((row): row is [string, string] => Boolean(row[1]))
})

// O botão acionado sai do DOM com a ação; sem isso o foco cai no body e Esc/Tab deixam de valer.
function addTag(raw: string): void {
  dialog.value?.focus()
  backlog.addTags(item.value!.id, [raw])
}

function removeTag(tag: BacklogTag): void {
  dialog.value?.focus()
  backlog.removeTag(item.value!.id, tag)
}

function submitNewTag(): void {
  addTag(newTag.value)
  newTag.value = ''
}

const hasPendingDecision = computed(() => (item.value ? runItem.hasPendingDecision(item.value.id) : false))

function moveTo(target: BacklogColumn): void {
  statusMenuOpen.value = false
  dialog.value?.focus()
  if (target === 'In progress' && planState.value === 'proposto' && item.value) {
    itemPlan.accept(item.value.id)
  }
  backlog.moveTo(item.value!.id, target)
}

function onMainAction(): void {
  if (!item.value) return
  if (planState.value === 'proposto') {
    itemPlan.accept(item.value.id)
  }
  void runItem.run(item.value.id, undefined, hasPendingDecision.value ? { ignorePendingDecision: true } : undefined)
}

async function stopActiveWork(): Promise<void> {
  if (!item.value || stopping.value) return
  stopping.value = true
  try {
    if (isPlanBusy.value) {
      triage.cancelItem(item.value.id)
      itemPlan.cancel(item.value.id)
    }
    if (isActiveRun.value || isActivelyTriaging.value) {
      await runItem.stop(item.value.id)
    }
  } finally {
    stopping.value = false
  }
}

function openPlanArtifact(): void {
  const current = item.value
  if (!current) return
  const targetId = itemPlan.planOf(current.id).plan?.id ?? current.id
  closeModal()
  navigation.openPlanArtifact(targetId)
}

function openStage(stageId: string): void {
  const currentId = item.value?.id
  if (!currentId) return
  parentStack.value = [...parentStack.value, currentId]
  backlog.open(stageId)
}

function goBackToParent(): void {
  const parentId = parentStack.value[parentStack.value.length - 1]
  if (!parentId) return
  parentStack.value = parentStack.value.slice(0, -1)
  backlog.open(parentId)
}

function isOtherAnswer(question: TriageQuestion): boolean {
  return question.selected !== undefined && !question.options.includes(question.selected)
}

function otherText(question: TriageQuestion): string {
  return answerDrafts.value[question.id] ?? (question.selected === OTHER_OPTION ? '' : (question.selected ?? ''))
}

// O change pode chegar depois do fechamento, quando item.value já é null; closeModal já salvou o texto.
function saveOther(question: TriageQuestion): void {
  const current = item.value
  const text = otherText(question).trim()
  if (current && text !== '') itemQuestions.answer(current.id, question.id, text)
}

// Com texto livre já salvo, "Outro…" só leva o foco ao campo; regravar o marcador apagaria a resposta.
function pickOption(question: TriageQuestion, option: string): void {
  if (option === OTHER_OPTION && isOtherAnswer(question)) {
    dialog.value?.querySelector<HTMLInputElement>(`input[data-other-for="${CSS.escape(question.id)}"]`)?.focus()
    return
  }
  itemQuestions.answer(item.value!.id, question.id, option)
}

const graphModalOpen = ref(false)
const projects = useProjects()
const diffModalOpen = ref(false)
const prOpening = ref(false)
const prReport = ref<PrStatusReport | null>(null)
const prError = ref<string | null>(null)

async function triggerOpenPr() {
  const projectId = projects.selected?.id
  const current = item.value
  if (!projectId || !current || prOpening.value) return
  prOpening.value = true
  prError.value = null
  try {
    prReport.value = await openCardPr(projectId, current.id)
    await backlog.load(projectId)
  } catch (err) {
    prError.value = err instanceof Error ? err.message : String(err)
  } finally {
    prOpening.value = false
  }
}

watch(
  () => [item.value?.id, item.value?.branch, projects.selected?.id] as const,
  async ([itemId, branch, projectId]) => {
    if (!projectId || !itemId || !branch) return
    try {
      prReport.value = await checkCardPr(projectId, itemId)
    } catch {
      // ignora quando não há PR vinculado ainda
    }
  },
  { immediate: true },
)

const taskGraphContext = computed(() => {
  const current = item.value
  if (!current) return ''
  return [
    `${current.publicId ?? current.id} — ${current.title}`,
    current.description ? `\nDescrição:\n${current.description}` : '',
    current.planNote ? `\nNota do plano:\n${current.planNote}` : '',
  ]
    .filter(Boolean)
    .join('\n')
})

function closeMenus(): void {
  statusMenuOpen.value = false
  moreMenuOpen.value = false
}

function onEscape(): void {
  if (statusMenuOpen.value || moreMenuOpen.value) {
    closeMenus()
    dialog.value?.focus()
    return
  }
  closeModal()
}

function closeModal(): void {
  closeMenus()
  item.value?.questions?.filter(isOtherAnswer).forEach((question) => saveOther(question))
  backlog.close()
}

function openThread(): void {
  if (!item.value) return
  feed.showScreen({ kind: 'thread', itemId: item.value.id })
  backlog.close()
  navigation.goTo('conversas')
}

function openConversations(): void {
  closeModal()
  navigation.goTo('conversas')
}

async function copyIdentifier(): Promise<void> {
  closeMenus()
  const current = item.value
  if (!current) return
  const identifier = current.publicId ?? current.id
  try {
    await navigator.clipboard.writeText(identifier)
    feed.notify(t('backlog.modal.idCopied', { id: identifier }))
  } catch {
    feed.notify(t('backlog.modal.idCopyFailed', { id: identifier }))
  }
}

function openInTasks(): void {
  const id = item.value?.id
  if (!id) return
  navigation.openCard(id)
}

async function openConfirm(kind: Exclude<PendingConfirm, null>): Promise<void> {
  closeMenus()
  confirmOrigin = document.activeElement instanceof HTMLElement ? document.activeElement : null
  pendingConfirm.value = kind
  await nextTick()
  confirmCancelBtn.value?.$el.focus()
}

function closeConfirm(): void {
  pendingConfirm.value = null
  confirmOrigin?.focus()
  confirmOrigin = null
}

async function acceptConfirm(): Promise<void> {
  const kind = pendingConfirm.value
  const current = item.value
  closeConfirm()
  if (!kind || !current) return
  if (kind === 'discard-plan') {
    itemPlan.discard(current.id)
    return
  }
  if (isPlanBusy.value) {
    itemPlan.cancel(current.id)
  }
  if (isActiveRun.value) {
    await runItem.stop(current.id)
  }
  if (kind === 'archive') {
    closeModal()
    backlog.archive(current.id)
  } else if (kind === 'delete') {
    const cascade = Boolean(current.plan)
    closeModal()
    backlog.remove(current.id, cascade)
  }
}

const confirmMeta = computed(() => {
  const current = item.value
  switch (pendingConfirm.value) {
    case 'archive':
      return {
        title: t('backlog.modal.archiveLabel'),
        message: t('backlog.modal.archiveMessage'),
        confirmLabel: t('backlog.modal.archiveConfirm'),
        variant: 'primary' as const,
      }
    case 'delete':
      return {
        title: t('backlog.modal.deleteLabel'),
        message: current?.plan ? t('backlog.modal.deleteCascadeMessage') : t('backlog.modal.deleteMessage'),
        confirmLabel: current?.plan ? t('backlog.modal.deleteCascadeConfirm') : t('backlog.modal.deleteConfirm'),
        variant: 'danger' as const,
      }
    case 'discard-plan':
      return {
        title: t('backlog.modal.discardPlanLabel'),
        message: t('backlog.modal.discardPlanMessage'),
        confirmLabel: t('backlog.modal.discardPlanLabel'),
        variant: 'danger' as const,
      }
    default:
      return null
  }
})

function onDocumentPointerDown(event: PointerEvent): void {
  const target = event.target as Node | null
  if (statusMenuOpen.value && statusMenuRef.value && !statusMenuRef.value.contains(target)) {
    statusMenuOpen.value = false
  }
  if (moreMenuOpen.value && moreMenuRef.value && !moreMenuRef.value.contains(target)) {
    moreMenuOpen.value = false
  }
}

watch(
  () => statusMenuOpen.value || moreMenuOpen.value,
  (open) => {
    if (open) {
      document.addEventListener('pointerdown', onDocumentPointerDown)
    } else {
      document.removeEventListener('pointerdown', onDocumentPointerDown)
    }
  },
)

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocumentPointerDown)
})

watch(
  () => backlog.openId,
  async (id) => {
    addingTag.value = false
    newTag.value = ''
    closeMenus()
    pendingConfirm.value = null
    if (id === null) {
      parentStack.value = []
      previousFocus?.focus()
      previousFocus = null
      return
    }
    const firstPending = breakdown.value ? firstPendingStepId(breakdown.value.steps) : undefined
    expandedMicro.value = new Set(firstPending ? [firstPending] : [])
    answerDrafts.value = {}
    previousFocus ??= document.activeElement instanceof HTMLElement ? document.activeElement : null
    await nextTick()
    dialog.value?.focus()
  },
  { immediate: true },
)
</script>

<template>
  <div v-if="item" :class="OVERLAY_CLASSES" @click.self="closeModal()">
    <div :class="FRAME_CLASSES">
      <section
        ref="dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        :class="DIALOG_CLASSES"
        @keydown.esc.stop="onEscape()"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <div class="flex flex-col gap-2 border-b border-line px-6 pt-5 pb-4">
          <header class="flex flex-col gap-2">
            <div class="flex flex-wrap items-center gap-2 text-caption text-muted">
              <UiButton v-if="parentStack.length > 0" variant="quiet" size="sm" data-testid="modal-back-to-parent" @press="goBackToParent">
                {{ t('backlog.modal.backToParent') }}
              </UiButton>
              <span class="font-mono font-semibold text-ink">{{ item.publicId ?? item.id }}</span>
              <span v-if="item.publicId && item.publicId !== item.id" class="font-mono text-tiny text-muted">({{ item.id }})</span>

              <div ref="statusMenuRef" class="relative">
                <button
                  type="button"
                  :disabled="isActiveRun"
                  :aria-expanded="statusMenuOpen"
                  aria-haspopup="menu"
                  data-testid="task-status-picker"
                  :title="isActiveRun ? t('backlog.modal.statusActiveRunTitle') : t('backlog.modal.statusChangeTitle')"
                  class="inline-flex cursor-pointer items-center gap-1.5 rounded-sm border border-line bg-surface-2 px-2 py-0.5 text-tiny font-medium text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-70"
                  @click="statusMenuOpen = !statusMenuOpen; moreMenuOpen = false"
                >
                  <span class="size-2 shrink-0 rounded-full" :class="BADGE_DOT[statusChip?.status ?? 'backlog']" aria-hidden="true" />
                  <span>{{ COLUMN_LABEL[column] }}</span>
                  <svg v-if="!isActiveRun" viewBox="0 0 16 16" class="size-3 text-muted" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="m4.5 6.5 3.5 3.5 3.5-3.5" />
                  </svg>
                </button>
                <div v-if="statusMenuOpen" role="menu" class="w-60" :class="POPOVER_CLASSES">
                  <button
                    v-for="target in MOVABLE_COLUMNS"
                    :key="target"
                    type="button"
                    role="menuitem"
                    :disabled="target === column"
                    :class="MENU_ITEM_CLASSES"
                    @click="moveTo(target)"
                  >
                    <span class="size-2 shrink-0 rounded-full" :class="BADGE_DOT[COLUMN_CHIP[target]?.status ?? 'backlog']" aria-hidden="true" />
                    <span class="flex-1">{{ COLUMN_LABEL[target] }}</span>
                    <span v-if="target === column" class="text-tiny font-semibold text-accent">{{ t('backlog.modal.statusCurrent') }}</span>
                  </button>
                </div>
              </div>

              <UiBadge v-if="item.type === 'feature'" status="backlog" label="feature" />
              <span v-if="item.feature" class="inline-flex items-center gap-1.5">
                <span class="size-2 rounded-full" :style="{ backgroundColor: colorVar(FEATURE_COLOR[item.feature] ?? DEFAULT_FEATURE_COLOR) }" />
                {{ item.feature }}
              </span>
              <UiBadge v-if="autoClosed" status="trabalhando" :label="AUTO_CLOSED_LABEL" />

              <div class="ml-auto flex items-center gap-1.5">
                <UiBadge v-if="showStateBadge" :status="STATE_BADGE[planState]" :label="MODAL_STATE_CHIP[planState]" />
                <button
                  type="button"
                  :class="HEADER_PILL_CLASSES"
                  :title="t('backlog.modal.btwTitle')"
                  data-testid="task-quick-btw"
                  @click="btwOpen = true"
                >
                  <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M2.5 3.5h11v7.5h-6l-3 2.5v-2.5h-2z" />
                  </svg>
                  <span>{{ t('backlog.modal.btwButton') }}</span>
                </button>
                <button
                  type="button"
                  :class="HEADER_PILL_CLASSES"
                  :title="t('backlog.modal.graphTitle')"
                  data-testid="modal-open-task-graph"
                  @click="graphModalOpen = true"
                >
                  <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <circle cx="3.5" cy="4" r="1.5" />
                    <circle cx="12.5" cy="4" r="1.5" />
                    <circle cx="8" cy="12" r="1.5" />
                    <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
                  </svg>
                  <span>{{ t('backlog.modal.graphButton') }}</span>
                </button>
                <button
                  v-if="navigation.page !== 'backlog'"
                  type="button"
                  :class="HEADER_PILL_CLASSES"
                  :title="t('backlog.modal.tasksTitle')"
                  data-testid="modal-open-external-tasks"
                  @click="openInTasks()"
                >
                  <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M6 3H3.5A1.5 1.5 0 0 0 2 4.5v8A1.5 1.5 0 0 0 3.5 14h8a1.5 1.5 0 0 0 1.5-1.5V10" />
                    <path d="M9.5 2H14v4.5" />
                    <path d="M14 2L7.5 8.5" />
                  </svg>
                  <span>{{ t('backlog.modal.tasksButton') }}</span>
                </button>

                <div ref="moreMenuRef" class="relative">
                  <button
                    type="button"
                    :aria-expanded="moreMenuOpen"
                    aria-haspopup="menu"
                    :aria-label="t('backlog.modal.moreActionsAria')"
                    :title="t('backlog.modal.moreActionsTitle')"
                    data-testid="task-more-actions"
                    :class="HEADER_PILL_CLASSES"
                    @click="moreMenuOpen = !moreMenuOpen; statusMenuOpen = false"
                  >
                    <svg viewBox="0 0 16 16" class="size-3.5" fill="currentColor" aria-hidden="true">
                      <circle cx="3.5" cy="8" r="1.2" />
                      <circle cx="8" cy="8" r="1.2" />
                      <circle cx="12.5" cy="8" r="1.2" />
                    </svg>
                  </button>
                  <div v-if="moreMenuOpen" role="menu" class="right-0 w-52" :class="POPOVER_CLASSES">
                    <button type="button" role="menuitem" data-testid="task-copy-id" :class="MENU_ITEM_CLASSES" @click="copyIdentifier()">
                      {{ t('backlog.modal.copyId') }}
                    </button>
                    <button type="button" role="menuitem" :class="MENU_ITEM_CLASSES" @click="openConversations()">
                      {{ CONVERSATIONS_LABEL }}
                    </button>
                    <button
                      v-if="canDiscardPlan"
                      type="button"
                      role="menuitem"
                      :class="MENU_ITEM_CLASSES"
                      @click="openConfirm('discard-plan')"
                    >
                      {{ t('backlog.modal.discardPlanLabel') }}
                    </button>
                    <div class="my-1 border-t border-line" />
                    <button type="button" role="menuitem" :class="MENU_ITEM_CLASSES" @click="openConfirm('archive')">
                      <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 text-muted" aria-hidden="true">
                        <rect x="1.8" y="2.5" width="12.4" height="3.2" rx="0.8" />
                        <path d="M3 5.7v7.1c0 .5.4.9.9.9h8.2c.5 0 .9-.4.9-.9V5.7" />
                        <path d="M6.3 8.8h3.4" />
                      </svg>
                      <span>{{ t('backlog.modal.archiveLabel') }}</span>
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      :class="MENU_ITEM_DANGER_CLASSES"
                      @click="openConfirm('delete')"
                    >
                      <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0" aria-hidden="true">
                        <path d="M2.5 4.2h11" />
                        <path d="M5.8 4.2V2.9c0-.4.3-.7.7-.7h3c.4 0 .7.3.7.7v1.3" />
                        <path d="M4.2 4.2l.6 8.8c0 .5.4.8.9.8h4.6c.5 0 .9-.3.9-.8l.6-8.8" />
                        <path d="M6.7 7v4.2M9.3 7v4.2" />
                      </svg>
                      <span>{{ t('backlog.modal.deleteLabel') }}</span>
                    </button>
                  </div>
                </div>

                <UiCloseButton @press="closeModal()" />
              </div>
            </div>
            <h2 :id="titleId" class="wrap-break-word text-section text-ink">{{ item.title }}</h2>
          </header>

          <section class="flex flex-wrap items-center gap-1.5" :aria-label="t('backlog.modal.tagsAria')">
            <UiMarker
              v-for="tag in item.tags"
              :key="tag"
              :tone="tagMarkerTone(tag)"
              class="inline-flex items-center gap-1 text-meta whitespace-nowrap"
            >
              {{ tagLabel(tag) }}
              <button type="button" :aria-label="t('backlog.modal.removeTagAria', { tag: tagLabel(tag) })" @click="removeTag(tag)">×</button>
            </UiMarker>
            <UiChip kind="add" :label="t('backlog.modal.addTagChip')" @press="addingTag = !addingTag" />
          </section>
          <div v-if="addingTag" class="flex flex-wrap items-center gap-1.5">
            <UiChip
              v-for="tag in suggestedTags"
              :key="tag"
              kind="add"
              :label="`+ ${tagLabel(tag)}`"
              @press="addTag(tag)"
            />
            <input
              v-model="newTag"
              :maxlength="TAG_MAX_LENGTH"
              :aria-label="t('backlog.modal.newTagLabel')"
              :placeholder="t('backlog.modal.newTagLabel')"
              class="h-7 rounded-sm border border-line bg-surface px-2.5 text-label text-ink placeholder:text-faint"
              @keydown.enter.prevent="submitNewTag"
            />
          </div>
        </div>

        <div class="grid min-h-0 flex-1 grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] overflow-y-auto max-md:grid-cols-[minmax(0,1fr)]">
          <div class="flex min-w-0 flex-col gap-5 border-r border-line px-6 py-5 max-md:border-r-0">
            <section v-if="item.userRequest" data-testid="modal-user-request">
              <h3 class="mb-1 text-label font-semibold text-ink">{{ t('backlog.modal.userRequestHeading') }}</h3>
              <p class="mb-1 text-label text-muted">{{ t('backlog.modal.userRequestHint') }}</p>
              <MarkdownText :text="item.userRequest" />
            </section>

            <section v-if="item.description">
              <h3 class="mb-1 text-label font-semibold text-ink">{{ t('backlog.modal.descriptionHeading') }}</h3>
              <MarkdownText v-if="descriptionContent.text" :text="descriptionContent.text" />
              <AttachmentPreviewList
                v-if="descriptionContent.attachments.length > 0"
                :attachments="descriptionContent.attachments"
                :class="descriptionContent.text ? 'mt-2' : ''"
                data-testid="modal-attachments"
              />
            </section>

            <section v-if="pendingQuestions.length" class="flex flex-col gap-3">
              <h3 class="text-label font-semibold text-ink">{{ QUESTIONS_TITLE(leaderName) }}</h3>
              <div v-for="question in pendingQuestions" :key="question.id" class="flex flex-col gap-1.5">
                <MarkdownText :text="question.text" tasks class="text-control text-ink" />
                <MarkdownText v-if="question.detail" :text="question.detail" />
                <div class="flex flex-wrap gap-1.5">
                  <UiChip
                    v-for="option in [...question.options, OTHER_OPTION]"
                    :key="option"
                    :label="option"
                    :selected="question.selected === option || (option === OTHER_OPTION && isOtherAnswer(question))"
                    @press="pickOption(question, option)"
                  />
                </div>
                <input
                  v-if="isOtherAnswer(question)"
                  :data-other-for="question.id"
                  :value="otherText(question)"
                  :aria-label="OTHER_INPUT_LABEL"
                  :placeholder="OTHER_PLACEHOLDER(leaderName)"
                  :class="OTHER_INPUT_CLASSES"
                  @input="answerDrafts[question.id] = ($event.target as HTMLInputElement).value"
                  @change="saveOther(question)"
                />
              </div>
            </section>

            <div v-if="canEditMicrotasks && planArtifact && !editingFullPlan" class="flex justify-end">
              <UiButton
                variant="quiet"
                size="sm"
                data-testid="card-edit-full-plan"
                @click="editingFullPlan = true"
              >
                {{ t('backlog.modal.editFullPlan') }}
              </UiButton>
            </div>

            <PlanDocumentEditor
              v-if="editingFullPlan && planArtifact"
              :item="item"
              :artifact="planArtifact"
              :stages="backlog.items.filter((entry) => entry.parent === item?.id)"
              @close="editingFullPlan = false"
              @saved="onFullPlanSaved"
            />

            <PlanBreakdown
              v-else-if="breakdown && breakdown.steps.length > 0"
              v-model:expanded="expandedMicro"
              :breakdown="breakdown"
              :leader="leaderName"
              :project-id="projects.selected?.id"
              :item-id="item.id"
              :stage-usage="usageBreakdown.byStage"
              :editable="canEditMicrotasks"
              :saving-step-id="savingMicroStepId"
              :edit-error="microEditError"
              @open-stage="openStage"
              @save-step="saveMicrotaskStep"
            />

            <AcceptanceCriteria
              v-if="planArtifact?.criteria.length"
              :title="t('backlog.plan.planCriteriaTitle')"
              :criteria="planArtifact.criteria"
              data-testid="plan-criteria-in-card"
              @toggle="togglePlanCriterion"
            />

            <AcceptanceCriteria
              v-if="item.criteria?.length"
              :criteria="item.criteria"
              @toggle="backlog.toggleCriterion(item.id, $event)"
            />

            <section
              v-if="pendingReviewDecision"
              class="flex flex-col gap-2 rounded-md border border-line bg-surface-2 p-3"
              data-testid="card-review-result"
            >
              <div class="flex items-center justify-between gap-2">
                <h3 class="text-label font-semibold text-ink">{{ t('backlog.modal.reviewResultHeading') }}</h3>
                <span class="text-tiny text-muted">{{ pendingReviewDecision.title }}</span>
              </div>
              <MarkdownText v-if="pendingReviewDecision.detail" :text="pendingReviewDecision.detail" tasks class="text-caption text-ink" />
              <div class="flex flex-wrap items-center gap-2 pt-1">
                <UiButton variant="approve" size="sm" data-testid="card-review-approve" @press="void approvePendingReview()">
                  {{ t('decisions.approve') }}
                </UiButton>
                <UiButton variant="quiet" size="sm" data-testid="card-review-return" @press="void returnPendingReview()">
                  {{ t('backlog.modal.returnAction') }}
                </UiButton>
              </div>
            </section>

            <section v-if="item.activity?.length">
              <h3 class="mb-1 text-label font-semibold text-ink">{{ t('backlog.modal.activityHeading') }}</h3>
              <ul class="flex flex-col gap-1 text-caption text-muted">
                <li v-for="entry in item.activity" :key="entry.id">
                  <time :title="entry.at">{{ activityTime(entry.at) }}</time> · {{ entry.text }}
                </li>
              </ul>
            </section>
          </div>

          <aside class="flex min-w-0 flex-col gap-4 bg-bg px-5.5 py-5">
            <section>
              <h3 class="mb-1.5 text-label font-semibold text-ink">{{ t('backlog.modal.detailsHeading') }}</h3>
              <dl class="grid grid-cols-[auto_1fr] items-center gap-x-4 gap-y-1.5 text-caption">
                <dt class="text-muted">{{ t('backlog.modal.responsibleLabel') }}</dt>
                <dd class="min-w-0">
                  <AgentPicker
                    :model-value="isUnassigned(item) ? null : item.who"
                    :placeholder="responsibleLabel(item)"
                    :counts="openTasksCountByAgent"
                    :count-label="openTasksLabel"
                    :disabled="isActiveRun || roster.agents.length === 0"
                    busy-first
                    floating="fixed"
                    trigger-variant="compact"
                    trigger-class="w-full rounded-sm! px-2! text-caption! font-normal! disabled:opacity-60!"
                    :label="t('backlog.modal.changeOwnerLabel')"
                    test-id="task-owner-picker"
                    @select="onAssignOwner"
                  />
                </dd>
                <dt class="text-muted">{{ t('backlog.modal.executionStyleLabel') }}</dt>
                <dd class="min-w-0">
                  <select
                    :value="currentExecutionStyleChoice"
                    :disabled="isActiveRun"
                    :aria-label="t('backlog.modal.executionStyleLabel')"
                    :title="executionStyleHint"
                    data-testid="task-execution-style"
                    :class="SELECT_CLASSES"
                    @change="onExecutionStyleChange(($event.target as HTMLSelectElement).value as ExecutionStyleChoice)"
                  >
                    <option v-for="opt in executionStyleOptions" :key="opt.value" :value="opt.value">
                      {{ opt.label }}
                    </option>
                  </select>
                </dd>
                <dt class="text-muted">{{ t('backlog.modal.workspaceLabel') }}</dt>
                <dd class="flex min-w-0 flex-col gap-1">
                  <select
                    :value="currentWorkspaceMode"
                    :disabled="isActiveRun"
                    :aria-label="t('backlog.modal.workspaceLabel')"
                    data-testid="task-workspace-mode"
                    :class="SELECT_CLASSES"
                    @change="onWorkspaceModeChange(($event.target as HTMLSelectElement).value as WorkspaceMode)"
                  >
                    <option v-for="opt in workspaceModeOptions" :key="opt.value" :value="opt.value">
                      {{ opt.label }}
                    </option>
                  </select>
                  <p
                    v-if="item.branch"
                    class="truncate font-mono text-tiny text-muted"
                    :title="item.worktreePath ?? undefined"
                    data-testid="task-workspace-branch"
                  >
                    {{ t('backlog.modal.workspaceBranch', { branch: item.branch }) }}
                  </p>
                </dd>
                <dt class="text-muted">{{ t('backlog.modal.sprintLabel') }}</dt>
                <dd class="min-w-0">
                  <select
                    :value="item.sprintId ?? ''"
                    :disabled="backlog.sprints.length === 0 && !item.sprintId"
                    :aria-label="t('backlog.modal.selectSprintAria')"
                    data-testid="task-sprint-picker"
                    class="h-7 w-full cursor-pointer rounded-sm border border-line bg-surface px-2 text-caption text-ink focus:border-ink focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
                    @change="onSprintChange"
                  >
                    <option value="">{{ t('backlog.sprintNone') }}</option>
                    <option v-for="sprint in backlog.sprints" :key="sprint.id" :value="sprint.id">
                      {{ sprint.name }}
                    </option>
                  </select>
                </dd>
                <dt class="text-muted">{{ t('backlog.modal.effortLabel') }}</dt>
                <dd class="min-w-0">
                  <select
                    :value="item.effort ?? ''"
                    :aria-label="t('backlog.modal.selectEffortAria')"
                    data-testid="task-effort-picker"
                    class="h-7 w-full cursor-pointer rounded-sm border border-line bg-surface px-2 text-caption text-ink focus:border-ink focus:outline-none"
                    @change="onEffortChange"
                  >
                    <option value="">{{ t('backlog.modal.effortUndefined') }}</option>
                    <option v-for="opt in FIBONACCI_EFFORT_META" :key="opt.level" :value="opt.level">
                      {{ t('backlog.modal.effortOption', { level: opt.level, label: opt.label, human: opt.humanLabel }) }}
                    </option>
                  </select>
                </dd>
                <template v-for="[label, value] in summaryDetails" :key="label">
                  <dt class="text-muted">{{ label }}</dt>
                  <dd class="wrap-break-word text-ink">{{ value }}</dd>
                </template>
                <template v-if="showMoreDetails">
                  <template v-for="[label, value] in secondaryDetails" :key="label">
                    <dt class="text-muted">{{ label }}</dt>
                    <dd class="wrap-break-word text-ink">{{ value }}</dd>
                  </template>
                </template>
              </dl>
              <button
                v-if="secondaryDetails.length > 0 || usageBreakdown.byAgent.length > 0 || cardUsageSummary !== null"
                type="button"
                class="mt-2 inline-flex cursor-pointer items-center gap-1 text-tiny font-medium text-muted transition-colors hover:text-ink"
                :aria-expanded="showMoreDetails"
                data-testid="task-details-more-toggle"
                @click="showMoreDetails = !showMoreDetails"
              >
                <span aria-hidden="true">{{ showMoreDetails ? '▾' : '▸' }}</span>
                <span>{{ showMoreDetails ? t('backlog.modal.lessDetails') : t('backlog.modal.moreDetails') }}</span>
              </button>
              <div
                v-if="showMoreDetails && cardUsageSummary"
                class="mt-2 flex flex-col gap-2 border-t border-line/60 pt-2 text-tiny"
                data-testid="task-card-budget-telemetry"
              >
                <div class="flex flex-wrap items-center justify-between gap-2 text-muted">
                  <span>{{ t('backlog.modal.tokensSummary') }}</span>
                  <span class="font-mono text-ink tabular-nums">
                    {{ cardUsageSummary.inputTokens.toLocaleString() }} in · {{ cardUsageSummary.outputTokens.toLocaleString() }} out ({{ cardUsageSummary.turns }}t)
                  </span>
                </div>
                <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                  <label class="flex flex-col gap-0.5 text-muted">
                    <span>{{ t('backlog.modal.budgetLabel') }}</span>
                    <input
                      v-model="budgetDraft"
                      type="number"
                      step="0.1"
                      min="0"
                      class="h-7 rounded-sm border border-line bg-surface px-2 text-caption text-ink outline-none focus:border-accent"
                      :placeholder="t('backlog.modal.budgetPlaceholder')"
                    />
                  </label>
                  <label class="flex flex-col gap-0.5 text-muted">
                    <span>{{ t('backlog.modal.handoffModelLabel') }}</span>
                    <input
                      v-model="modelDraft"
                      type="text"
                      class="h-7 rounded-sm border border-line bg-surface px-2 text-caption text-ink outline-none focus:border-accent"
                      :placeholder="t('backlog.modal.handoffModelPlaceholder')"
                    />
                  </label>
                </div>
                <div class="flex items-center justify-between gap-2">
                  <span v-if="budgetMessage" class="text-ok">{{ budgetMessage }}</span>
                  <span v-else />
                  <UiButton
                    variant="quiet"
                    size="sm"
                    :disabled="savingBudget"
                    @click="saveCardBudgetModel"
                  >
                    {{ t('backlog.modal.saveBudgetAndModel') }}
                  </UiButton>
                </div>
              </div>
              <div
                v-if="showMoreDetails && usageBreakdown.byAgent.length > 0"
                class="mt-2 flex flex-col gap-1.5 border-t border-line/60 pt-2"
                data-testid="task-time-by-agent"
              >
                <span class="text-tiny font-semibold text-muted">{{ t('backlog.modal.timeByAgent') }}</span>
                <ul class="flex flex-col gap-1">
                  <li
                    v-for="entry in usageBreakdown.byAgent"
                    :key="entry.agent"
                    class="flex items-center justify-between gap-2 text-caption"
                  >
                    <span class="flex min-w-0 items-center gap-1.5 text-ink">
                      <AgentPortrait :who="entry.agent" :size="16" />
                      <span class="truncate">{{ roster.nameOf(entry.agent) }}</span>
                    </span>
                    <span class="shrink-0 font-mono text-tiny text-muted tabular-nums">
                      {{
                        [
                          entry.workMs > 0 ? formatThinkingDuration(entry.workMs) : null,
                          entry.costUsd > 0 ? formatCostUsd(entry.costUsd) : null,
                        ]
                          .filter(Boolean)
                          .join(' · ')
                      }}
                    </span>
                  </li>
                </ul>
              </div>
            </section>

            <PlanSummaryCard
              v-if="breakdown && (planState === 'proposto' || planState === 'vinculado')"
              :item="item"
              :state="planState"
              :breakdown="breakdown"
              @open-plan="openPlanArtifact()"
            />
            <section v-else class="flex flex-col gap-1">
              <h3 class="text-label font-semibold text-ink">{{ t('backlog.modal.planHeading') }}</h3>
              <p v-if="planText" class="whitespace-pre-wrap text-control text-ink">{{ planText }}</p>
              <p class="text-caption text-muted">{{ PLAN_HINT[planState] }}</p>
              <PlanPanel :item="item" simplified />
            </section>

            <LinkedTo
              :item-id="item.id"
              :has-plan="planState === 'proposto' || planState === 'vinculado'"
              :links="item.links"
              @open-plan="openPlanArtifact()"
              @open-link="openPlanArtifact()"
            />
          </aside>
        </div>

        <footer class="flex flex-wrap items-center gap-3 border-t border-line px-6 py-3.5">
          <div class="flex min-w-0 items-center gap-3">
            <UiButton variant="quiet" size="sm" @press="openThread">
              {{ t('backlog.modal.openThread') }}
            </UiButton>
            <span v-if="isActiveRun" class="inline-flex items-center gap-1.5 text-caption text-ink">
              <span class="size-2 motion-safe:animate-pulse rounded-full bg-accent" aria-hidden="true" />
              {{ t('backlog.modal.runningStatus') }}
            </span>
            <span v-else-if="isPlanBusy" class="inline-flex items-center gap-1.5 text-caption text-ink">
              <span class="size-2 motion-safe:animate-pulse rounded-full bg-accent" aria-hidden="true" />
              {{ planState === 'triagem' ? t('backlog.modal.triageStatus') : t('backlog.modal.writingPlanStatus') }}
            </span>
            <span v-else-if="column === 'In review'" class="inline-flex items-center gap-1.5 text-caption text-muted">
              <span class="size-2 rounded-full bg-warn" aria-hidden="true" />
              {{ t('backlog.modal.inReviewStatus') }}
            </span>
          </div>

          <div class="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-2">
            <template v-if="isActiveRun">
              <UiButton
                variant="danger"
                size="lg"
                :disabled="stopping"
                data-testid="stop-item"
                @press="stopActiveWork"
              >
                {{ stopping ? t('backlog.modal.stopping') : t('backlog.modal.stopRun') }}
              </UiButton>
            </template>

            <template v-else-if="isPlanBusy">
              <UiButton
                variant="danger"
                size="lg"
                :disabled="stopping"
                data-testid="cancel-plan"
                @press="stopActiveWork"
              >
                {{ planState === 'triagem' ? t('backlog.modal.stopTriage') : t('backlog.modal.cancelPlan') }}
              </UiButton>
            </template>

            <template v-else-if="column === 'In review'">
              <template v-if="requestingReviewChange">
                <div class="flex flex-wrap items-center justify-end gap-2">
                  <input
                    v-model="reviewChangeMotive"
                    :aria-label="t('backlog.modal.requestChangePlaceholder')"
                    :placeholder="t('backlog.modal.requestChangePlaceholder')"
                    :class="OTHER_INPUT_CLASSES"
                    data-testid="review-change-input"
                    @keydown.enter.prevent="submitReviewChange"
                  />
                  <label class="inline-flex cursor-pointer items-center gap-1.5 text-caption text-ink">
                    <input
                      v-model="triageNewStageOnly"
                      type="checkbox"
                      class="size-3.5 accent-accent"
                      data-testid="review-triage-new-stage"
                    />
                    <span>{{ t('backlog.modal.triageNewStageOnly') }}</span>
                  </label>
                  <UiButton
                    variant="quiet"
                    size="sm"
                    @press="requestingReviewChange = false"
                  >
                    {{ t('common.cancel') }}
                  </UiButton>
                  <UiButton
                    variant="primary"
                    size="lg"
                    :disabled="reviewChangeMotive.trim() === '' || submittingReviewChange"
                    data-testid="review-send-change"
                    @press="submitReviewChange"
                  >
                    {{ t('backlog.modal.sendChangeAndResume') }}
                  </UiButton>
                </div>
              </template>
              <template v-else>
                <UiButton
                  variant="quiet"
                  size="lg"
                  :disabled="!item.worktreePath"
                  :title="item.worktreePath ? t('delivery.diff.openButton') : t('delivery.diff.noWorktreeReason')"
                  data-testid="open-card-diff"
                  @press="diffModalOpen = true"
                >
                  {{ t('delivery.diff.openButton') }}
                </UiButton>
                <UiButton
                  variant="quiet"
                  size="lg"
                  data-testid="return-to-ready"
                  @press="requestingReviewChange = true"
                >
                  {{ t('backlog.modal.requestChangeAction') }}
                </UiButton>
                <UiButton
                  variant="approve"
                  size="lg"
                  data-testid="complete-item"
                  @press="moveTo(DONE_COLUMN_NAME)"
                >
                  {{ t('backlog.modal.completeAction') }}
                </UiButton>
              </template>
            </template>

            <template v-else-if="column === DONE_COLUMN_NAME">
              <UiButton
                v-if="item.branch && !prReport?.prUrl"
                variant="primary"
                size="lg"
                :disabled="prOpening || (prReport !== null && (!prReport.ghAvailable || !prReport.ghAuthenticated))"
                :title="prReport?.ghReason ?? t('delivery.pr.openButton')"
                data-testid="open-card-pr"
                @press="void triggerOpenPr()"
              >
                {{ prOpening ? t('delivery.pr.opening') : t('delivery.pr.openButton') }}
              </UiButton>
              <a
                v-if="prReport?.prUrl"
                :href="prReport.prUrl"
                target="_blank"
                rel="noopener noreferrer"
                class="inline-flex items-center gap-1 rounded-md border border-line bg-surface-2 px-2.5 py-1 text-caption text-ink hover:border-accent"
              >
                PR #{{ prReport.prNumber }} · {{ prReport.ciStatus }}
              </a>
              <span v-if="prError" class="text-caption text-danger">{{ prError }}</span>
              <template v-if="autoClosed">
                <input
                  v-if="reopening"
                  v-model="reopenMotive"
                  :aria-label="REOPEN_MOTIVE_PLACEHOLDER"
                  :placeholder="REOPEN_MOTIVE_PLACEHOLDER"
                  :class="OTHER_INPUT_CLASSES"
                  @keydown.enter.prevent="reopen"
                />
                <UiButton v-if="!reopening" variant="quiet" size="lg" @press="reopening = true">
                  {{ REOPEN_LABEL }}
                </UiButton>
                <UiButton v-else variant="primary" size="lg" :disabled="reopenMotive.trim() === ''" @press="reopen">
                  {{ REOPEN_LABEL }}
                </UiButton>
              </template>
              <UiButton v-else variant="quiet" size="lg" @press="reopenManual">
                {{ REOPEN_LABEL }}
              </UiButton>
            </template>

            <template v-else>
              <UiButton
                v-if="planState === 'proposto'"
                variant="quiet"
                size="lg"
                @press="openConfirm('discard-plan')"
              >
                {{ t('backlog.modal.discardProposal') }}
              </UiButton>
              <AgentPicker
                v-if="runItem.canRun(item.id) && delegateTargets.length > 0"
                :agents="delegateTargets"
                :counts="openTasksCountByAgent"
                :count-label="openTasksLabel"
                :disabled="!runItem.canRun(item.id)"
                busy-first
                placement="top"
                align="end"
                floating="fixed"
                trigger-variant="compact"
                :placeholder="`${t('backlog.modal.delegateTo')}…`"
                :label="t('backlog.modal.delegateTo')"
                :show-check="false"
                test-id="task-delegate-picker"
                @select="onDelegateTo"
              />
              <UiButton
                variant="primary"
                size="lg"
                data-testid="run-item"
                :disabled="!runItem.canRun(item.id)"
                :title="hasPendingDecision ? t('backlog.modal.pendingDecisionTitle') : undefined"
                @press="onMainAction"
              >
                {{ hasPendingDecision ? t('backlog.modal.continueAnyway') : planState === 'proposto' ? t('backlog.modal.approveAndStart') : MAIN_ACTION_LABEL }}
              </UiButton>
            </template>
          </div>
        </footer>
      </section>
    </div>

    <TaskBtwDialog
      v-if="btwOpen"
      :item-id="item.id"
      :code="item.publicId ?? item.id"
      :title="item.title"
      :agent="btwAgent"
      @close="btwOpen = false"
      @open-thread="openBtwThread"
    />

    <Teleport to="body">
      <div
        v-if="confirmMeta"
        :class="CONFIRM_OVERLAY_CLASSES"
        @click.stop="($event.target === $event.currentTarget) && closeConfirm()"
        @pointerdown.stop
        @mousedown.stop
      >
        <div :class="CONFIRM_FRAME_CLASSES">
          <UiCloseButton class="absolute right-3 top-3 z-10" @press="closeConfirm()" />
          <section
            ref="confirmDialog"
            role="dialog"
            aria-modal="true"
            :aria-labelledby="confirmTitleId"
            tabindex="-1"
            class="flex flex-col gap-4"
            @keydown.esc.stop="closeConfirm()"
            @keydown.tab="trapFocus($event, confirmDialog)"
          >
            <h3 :id="confirmTitleId" class="text-balance text-control font-bold text-ink">{{ confirmMeta.title }}</h3>
            <p class="text-pretty text-caption text-muted">{{ confirmMeta.message }}</p>
            <div class="flex justify-end gap-2">
              <UiButton ref="confirmCancelBtn" variant="quiet" size="lg" @press="closeConfirm()">
                {{ t('common.cancel') }}
              </UiButton>
              <UiButton :variant="confirmMeta.variant" size="lg" @press="acceptConfirm()">
                {{ confirmMeta.confirmLabel }}
              </UiButton>
            </div>
          </section>
        </div>
      </div>
    </Teleport>

    <CardDiffModal
      v-if="diffModalOpen && projects.selected?.id"
      :open="diffModalOpen"
      :project-id="projects.selected.id"
      :item-id="item.id"
      :item-title="item.title"
      :can-review-actions="column === 'In review'"
      @close="diffModalOpen = false"
      @returned="projects.selected?.id && void backlog.load(projects.selected.id)"
      @accepted="projects.selected?.id && void backlog.load(projects.selected.id)"
      @card-created="projects.selected?.id && void backlog.load(projects.selected.id)"
    />

    <ContextGraphModal
      v-if="graphModalOpen"
      :open="graphModalOpen"
      :project-id="projects.selected?.id"
      :title="t('backlog.modal.graphModalTitle', { code: item.publicId ?? item.id })"
      :query="item.id"
      :context-text="taskGraphContext"
      :card-id="item.id"
      :agent="item.who"
      :meta-summary="item.title"
      @close="graphModalOpen = false"
    />
  </div>
</template>
