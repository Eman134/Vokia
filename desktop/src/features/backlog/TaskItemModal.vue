<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import AttachmentPreviewList from '../attachments/AttachmentPreviewList.vue'
import { extractAttachments } from '../attachments/attachmentBlock'
import { withoutVoiceCall } from '../team/message/voiceCallBlock'
import ContextGraphModal from '../memory/ContextGraphModal.vue'
import { useProjects } from '../projects/useProjects'
import MarkdownText from '../team/MarkdownText.vue'
import { agentName, DEFAULT_RECIPIENT } from '../team/agents'
import { useFeed } from '../team/useFeed'
import { useItemUsageBreakdown } from '../team/useItemUsage'
import AcceptanceCriteria from './AcceptanceCriteria.vue'
import { activityTime } from './activityTime'
import { isUnassigned, PLAN_HINT } from './backlogTypes'
import CardDiffModal from './CardDiffModal.vue'
import { trapFocus } from './dialogFocus'
import LinkedTo from './LinkedTo.vue'
import PlanPanel from './PlanPanel.vue'
import PlanSummaryCard from './PlanSummaryCard.vue'
import TaskBtwDialog from './TaskBtwDialog.vue'
import ReviewDecisionCard from './taskModal/ReviewDecisionCard.vue'
import TaskConfirmDialog from './taskModal/TaskConfirmDialog.vue'
import TaskDetailsSection from './taskModal/TaskDetailsSection.vue'
import TaskModalFooter from './taskModal/TaskModalFooter.vue'
import TaskModalHeader from './taskModal/TaskModalHeader.vue'
import TaskPlanSection from './taskModal/TaskPlanSection.vue'
import TaskQuestions from './taskModal/TaskQuestions.vue'
import { SECTION_HEADING_CLASSES } from './taskModal/taskModalClasses'
import { useTaskConfirm } from './taskModal/useTaskConfirm'
import { useTaskItem } from './taskModal/useTaskItem'
import { useBacklog } from './useBacklog'
import { useItemPlan } from './useItemPlan'

const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'w-215 max-w-full rounded-md border border-line bg-surface shadow-paper'
// O backdrop tem p-4 (2rem no total): o diálogo rola por dentro em vez de passar da janela.
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col overflow-hidden'

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const feed = useFeed()
const navigation = useNavigation()
const projects = useProjects()
const task = useTaskItem(() => backlog.openItem)
const item = task.item
const titleId = useId()
const dialog = ref<HTMLElement>()
const questions = ref<InstanceType<typeof TaskQuestions> | null>(null)
const parentStack = ref<string[]>([])
const btwOpen = ref(false)
const graphModalOpen = ref(false)
const diffModalOpen = ref(false)
let previousFocus: HTMLElement | null = null

const usageBreakdown = useItemUsageBreakdown(() => item.value?.id)
const descriptionContent = computed(() => extractAttachments(item.value?.description ?? ''))
const leaderName = computed(() => agentName(DEFAULT_RECIPIENT))
const btwAgent = computed(() => (item.value && !isUnassigned(item.value) ? item.value.who : DEFAULT_RECIPIENT))
const planText = computed(() => (task.planState.value === 'triagem' ? t('backlog.modal.triagePlanText') : undefined))

const taskGraphContext = computed(() => {
  const current = item.value
  if (!current) return ''
  return [
    `${current.publicId ?? current.id} — ${current.title}`,
    current.description ? t('backlog.modal.graphContextDescription', { text: current.description }) : '',
    current.planNote ? t('backlog.modal.graphContextPlanNote', { text: current.planNote }) : '',
  ]
    .filter(Boolean)
    .join('\n')
})

function focusDialog(): void {
  dialog.value?.focus()
}

function closeModal(): void {
  questions.value?.saveDrafts()
  backlog.close()
}

const confirm = useTaskConfirm(task, closeModal)

function openThread(): void {
  if (!item.value) return
  feed.showScreen({ kind: 'thread', itemId: item.value.id })
  backlog.close()
  navigation.openConversation()
}

function openBtwThread(): void {
  btwOpen.value = false
  openThread()
}

function duplicateItem(): void {
  if (!item.value) return
  const id = item.value.id
  closeModal()
  backlog.duplicate(id)
}

function openConversations(): void {
  closeModal()
  navigation.openConversation()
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
  const parentId = parentStack.value.at(-1)
  if (!parentId) return
  parentStack.value = parentStack.value.slice(0, -1)
  backlog.open(parentId)
}

function reloadBacklog(): void {
  const projectId = projects.selected?.id
  if (projectId) void backlog.load(projectId)
}

watch(
  () => backlog.openId,
  async (id) => {
    confirm.pending.value = null
    if (id === null) {
      parentStack.value = []
      previousFocus?.focus()
      previousFocus = null
      return
    }
    previousFocus ??= document.activeElement instanceof HTMLElement ? document.activeElement : null
    await nextTick()
    focusDialog()
  },
  { immediate: true },
)
</script>

<template>
  <Teleport to="body">
  <div v-if="item" :class="OVERLAY_CLASSES" @click.self="closeModal()">
    <div :class="FRAME_CLASSES">
      <section
        ref="dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        :class="DIALOG_CLASSES"
        @keydown.esc.stop="closeModal()"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <TaskModalHeader
          :key="item.id"
          :item="item"
          :has-parent="parentStack.length > 0"
          :title-id="titleId"
          @back="goBackToParent"
          @btw="btwOpen = true"
          @graph="graphModalOpen = true"
          @confirm="confirm.open"
          @open-conversations="openConversations"
          @duplicate="duplicateItem"
          @close="closeModal()"
          @keep-focus="focusDialog"
        />

        <div class="grid min-h-0 flex-1 grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] overflow-y-auto max-md:grid-cols-[minmax(0,1fr)]">
          <div class="flex min-w-0 flex-col gap-5 border-r border-line px-6 py-5 max-md:border-r-0">
            <section v-if="item.userRequest" data-testid="modal-user-request">
              <h3 class="mb-1" :class="SECTION_HEADING_CLASSES">{{ t('backlog.modal.userRequestHeading') }}</h3>
              <p class="mb-1 text-label text-muted">{{ t('backlog.modal.userRequestHint') }}</p>
              <MarkdownText :text="withoutVoiceCall(item.userRequest)" github-html />
            </section>

            <section v-if="item.description">
              <h3 class="mb-1" :class="SECTION_HEADING_CLASSES">{{ t('backlog.modal.descriptionHeading') }}</h3>
              <MarkdownText v-if="descriptionContent.text" :text="descriptionContent.text" github-html />
              <AttachmentPreviewList
                v-if="descriptionContent.attachments.length > 0"
                :attachments="descriptionContent.attachments"
                :class="descriptionContent.text ? 'mt-2' : ''"
                data-testid="modal-attachments"
              />
            </section>

            <TaskQuestions :key="item.id" ref="questions" :item="item" :leader="leaderName" />

            <TaskPlanSection
              :key="item.id"
              :item="item"
              :leader="leaderName"
              :stage-usage="usageBreakdown.byStage"
              @open-stage="openStage"
            />

            <AcceptanceCriteria
              v-if="item.criteria?.length"
              :criteria="item.criteria"
              @toggle="backlog.toggleCriterion(item.id, $event)"
            />

            <ReviewDecisionCard :item-id="item.id" />

            <section v-if="item.activity?.length">
              <h3 class="mb-1" :class="SECTION_HEADING_CLASSES">{{ t('backlog.modal.activityHeading') }}</h3>
              <ul class="flex flex-col gap-1 text-caption text-muted">
                <li v-for="entry in item.activity" :key="entry.id">
                  <time :title="entry.at">{{ activityTime(entry.at) }}</time> · {{ entry.text }}
                </li>
              </ul>
            </section>
          </div>

          <aside class="flex min-w-0 flex-col gap-4 bg-bg px-5.5 py-5">
            <TaskDetailsSection :key="item.id" :item="item" :usage-by-agent="usageBreakdown.byAgent" />

            <PlanSummaryCard
              v-if="task.breakdown.value && task.hasPlan.value"
              :item="item"
              :state="task.planState.value"
              :breakdown="task.breakdown.value"
              @open-plan="openPlanArtifact()"
            />
            <section v-else-if="task.showsPlanSection.value" class="flex flex-col gap-1">
              <h3 :class="SECTION_HEADING_CLASSES">{{ t('backlog.modal.planHeading') }}</h3>
              <p v-if="planText" class="whitespace-pre-wrap text-control text-ink">{{ planText }}</p>
              <p class="text-caption text-muted">{{ PLAN_HINT[task.planState.value] }}</p>
              <PlanPanel :item="item" simplified />
            </section>

            <LinkedTo
              :item-id="item.id"
              :has-plan="task.hasPlan.value"
              :links="item.links"
              @open-plan="openPlanArtifact()"
              @open-link="openPlanArtifact()"
            />
          </aside>
        </div>

        <TaskModalFooter
          :key="item.id"
          :item="item"
          @open-thread="openThread"
          @open-diff="diffModalOpen = true"
          @confirm="confirm.open"
        />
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

    <TaskConfirmDialog v-if="confirm.meta.value" :meta="confirm.meta.value" @cancel="confirm.close()" @accept="confirm.accept($event)" />

    <CardDiffModal
      v-if="diffModalOpen && projects.selected?.id"
      :open="diffModalOpen"
      :project-id="projects.selected.id"
      :item-id="item.id"
      :item-title="item.title"
      :can-review-actions="task.column.value === 'In review'"
      @close="diffModalOpen = false"
      @returned="reloadBacklog"
      @accepted="reloadBacklog"
      @card-created="reloadBacklog"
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
  </Teleport>
</template>
