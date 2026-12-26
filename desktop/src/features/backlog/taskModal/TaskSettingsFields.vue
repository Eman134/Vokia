<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPicker from '../../agents/AgentPicker.vue'
import type { Agent } from '../../team/events'
import { useRoster } from '../../team/useRoster'
import {
  isUnassigned,
  UNASSIGNED_TEXT,
  type BacklogItem,
  type TaskExecutionStyle,
  type WorkspaceMode,
} from '../backlogTypes'
import { FIBONACCI_EFFORT_META } from '../effort'
import { useBacklog } from '../useBacklog'
import { useTriage } from '../useTriage'
import CardWorkspaceDialog from './CardWorkspaceDialog.vue'
import { SELECT_CLASSES } from './taskModalClasses'
import { useAgentTaskLoad } from './useAgentTaskLoad'
import { useTaskItem } from './useTaskItem'

type ExecutionStyleChoice = 'auto' | TaskExecutionStyle

const OWNER_TRIGGER_CLASSES = 'w-full rounded-sm! px-2! text-caption! font-normal! disabled:opacity-60!'

const props = defineProps<{ item: BacklogItem }>()

const { t } = useI18n()
const backlog = useBacklog()
const roster = useRoster()
const triage = useTriage()
const agentLoad = useAgentTaskLoad()
const task = useTaskItem(() => props.item)
const workspaceDialogOpen = ref(false)

const ownerPlaceholder = computed(() => {
  if (!isUnassigned(props.item)) return roster.nameOf(props.item.who)
  return triage.isWithoutLeader(props.item.id) ? t('backlog.modal.noLeaderText') : UNASSIGNED_TEXT
})

const executionStyleOptions = computed<readonly { value: ExecutionStyleChoice; label: string }[]>(() => [
  { value: 'auto', label: t('backlog.modal.executionStyleAuto') },
  { value: 'team', label: t('backlog.modal.executionStyleTeam') },
  { value: 'solo', label: t('backlog.modal.executionStyleSolo') },
])
const executionStyle = computed<ExecutionStyleChoice>(() => props.item.executionStyle ?? 'auto')
const EXECUTION_STYLE_HINT_KEY: Record<ExecutionStyleChoice, string> = {
  auto: 'backlog.modal.executionStyleHintAuto',
  team: 'backlog.modal.executionStyleHintTeam',
  solo: 'backlog.modal.executionStyleHintSolo',
}

const workspaceModeOptions = computed<readonly { value: WorkspaceMode; label: string }[]>(() => [
  { value: 'auto', label: t('backlog.workspace.modeAuto') },
  { value: 'worktree', label: t('backlog.workspace.modeWorktree') },
  { value: 'local', label: t('backlog.workspace.modeLocal') },
])

const milestoneOptions = computed(() =>
  backlog.sprints.filter((entry) => entry.status !== 'encerrada' || entry.id === props.item.sprintId),
)

function assignOwner(agentId: Agent | null): void {
  if (agentId) backlog.assignOwner(props.item.id, agentId)
}

function changeExecutionStyle(event: Event): void {
  if (task.isActiveRun.value) return
  const choice = (event.target as HTMLSelectElement).value as ExecutionStyleChoice
  void backlog.setItemExecutionStyle(props.item.id, choice === 'auto' ? null : choice)
}

function changeWorkspaceMode(event: Event): void {
  if (task.isActiveRun.value) return
  void backlog.setItemWorkspaceMode(props.item.id, (event.target as HTMLSelectElement).value as WorkspaceMode)
}

function changeSprint(event: Event): void {
  const sprintId = (event.target as HTMLSelectElement).value.trim() || null
  void backlog.setItemSprint(props.item.id, sprintId)
}

function changeEffort(event: Event): void {
  const raw = (event.target as HTMLSelectElement).value
  const parsed = Number(raw)
  void backlog.setItemEffort(props.item.id, raw.trim() && Number.isFinite(parsed) ? parsed : null)
}
</script>

<template>
  <dt class="text-muted">{{ t('backlog.modal.responsibleLabel') }}</dt>
  <dd class="min-w-0">
    <AgentPicker
      :model-value="isUnassigned(item) ? null : item.who"
      :placeholder="ownerPlaceholder"
      :counts="agentLoad.counts.value"
      :count-label="agentLoad.countLabel"
      :disabled="task.isActiveRun.value || roster.agents.length === 0"
      busy-first
      floating="fixed"
      trigger-variant="compact"
      :trigger-class="OWNER_TRIGGER_CLASSES"
      :label="t('backlog.modal.changeOwnerLabel')"
      test-id="task-owner-picker"
      @select="assignOwner"
    />
  </dd>
  <dt class="text-muted">{{ t('backlog.modal.executionStyleLabel') }}</dt>
  <dd class="min-w-0">
    <select
      :value="executionStyle"
      :disabled="task.isActiveRun.value"
      :aria-label="t('backlog.modal.executionStyleLabel')"
      :title="t(EXECUTION_STYLE_HINT_KEY[executionStyle])"
      data-testid="task-execution-style"
      :class="SELECT_CLASSES"
      @change="changeExecutionStyle"
    >
      <option v-for="opt in executionStyleOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
    </select>
  </dd>
  <dt class="text-muted">{{ t('backlog.modal.workspaceLabel') }}</dt>
  <dd class="flex min-w-0 flex-col gap-1">
    <select
      :value="item.workspaceMode ?? 'auto'"
      :disabled="task.isActiveRun.value"
      :aria-label="t('backlog.modal.workspaceLabel')"
      data-testid="task-workspace-mode"
      :class="SELECT_CLASSES"
      @change="changeWorkspaceMode"
    >
      <option v-for="opt in workspaceModeOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
    </select>
    <p
      v-if="item.branch"
      class="truncate font-mono text-tiny text-muted"
      :title="item.worktreePath ?? undefined"
      data-testid="task-workspace-branch"
    >
      {{ t('backlog.modal.workspaceBranch', { branch: item.branch }) }}
    </p>
    <button
      v-if="!item.worktreePath && !task.isActiveRun.value"
      type="button"
      class="w-fit cursor-pointer text-tiny text-muted underline decoration-dotted underline-offset-2 hover:text-ink"
      data-testid="task-workspace-prepare"
      @click="workspaceDialogOpen = true"
    >
      {{ t('backlog.workspace.prepareButton') }}
    </button>
    <CardWorkspaceDialog v-if="workspaceDialogOpen" :item-id="item.id" @close="workspaceDialogOpen = false" />
  </dd>
  <dt class="text-muted">{{ t('backlog.modal.sprintLabel') }}</dt>
  <dd class="min-w-0">
    <select
      :value="item.sprintId ?? ''"
      :disabled="milestoneOptions.length === 0 && !item.sprintId"
      :aria-label="t('backlog.modal.selectSprintAria')"
      data-testid="task-sprint-picker"
      :class="SELECT_CLASSES"
      @change="changeSprint"
    >
      <option value="">{{ t('backlog.sprintNone') }}</option>
      <option
        v-for="milestone in milestoneOptions"
        :key="milestone.id"
        :value="milestone.id"
        :disabled="milestone.status === 'encerrada'"
      >
        {{ milestone.name }}
      </option>
    </select>
  </dd>
  <dt class="text-muted">{{ t('backlog.modal.effortLabel') }}</dt>
  <dd class="min-w-0">
    <select
      :value="item.effort ?? ''"
      :aria-label="t('backlog.modal.selectEffortAria')"
      data-testid="task-effort-picker"
      :class="SELECT_CLASSES"
      @change="changeEffort"
    >
      <option value="">{{ t('backlog.modal.effortUndefined') }}</option>
      <option v-for="opt in FIBONACCI_EFFORT_META" :key="opt.level" :value="opt.level">
        {{ t('backlog.modal.effortOption', { level: opt.level, label: opt.label, human: opt.humanLabel }) }}
      </option>
    </select>
  </dd>
</template>
