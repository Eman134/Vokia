<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjects } from '../projects/useProjects'
import { cachedCardGitStatus, loadCardGitStatus } from './cardDeliveryApi'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiBadge from '../../ui/UiBadge.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiSketchBox from '../../ui/UiSketchBox.vue'
import UiMarker from '../../ui/UiMarker.vue'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useTerminalCanvas } from '../terminal-canvas/useTerminalCanvas'
import { useRoster } from '../team/useRoster'
import { formatItemUsage } from '../team/itemUsage'
import { useItemUsage } from '../team/useItemUsage'
import UserAvatar from '../profile/UserAvatar.vue'
import {
  BADGE_DOT,
  AUTO_CLOSED_LABEL,
  CLOSED_BY_AUTOMATIC,
  COLUMN_CHIP,
  STATE_BADGE,
  STATE_CHIP,
  TRIAGE_STEP_COUNT,
} from './backlogLabels'
import type { ParsedProposal } from './planProposal'
import {
  isUnassigned,
  UNASSIGNED_TEXT,
  type TaskCardAction,
  type BacklogColumn,
  type BacklogItem,
  type BacklogState,
} from './backlogTypes'
import { cardActionFor } from './cardAction'
import { effectiveClosedAt, formatFullClosedAt, formatRelativeClosedAt } from './doneGrouping'
import BacklogPlanActions from './BacklogPlanActions.vue'
import { extractAttachments } from '../attachments/attachmentBlock'

export type CardDensity = 'full' | 'compact'

const props = withDefaults(
  defineProps<{
    item: BacklogItem
    column: BacklogColumn
    state: BacklogState
    planLine?: string
    proposal?: ParsedProposal
    sprintName?: string
    density?: CardDensity
    selectable?: boolean
    selected?: boolean
    queued?: boolean
    dragging?: boolean
    floating?: boolean
  }>(),
  {
    density: 'full',
    selectable: false,
    selected: false,
    queued: false,
    dragging: false,
    floating: false,
  },
)
const emit = defineEmits<{
  open: []
  action: [action: TaskCardAction]
  toggleSelect: [shiftKey: boolean]
}>()

const DONE_SEGMENTS = 1
const DONE_COLUMN: BacklogColumn = 'Done'
const COMPACT_AVATAR_SIZE = 18
const MAX_VISIBLE_TAGS = 3
const CARD_HOVER_CLASSES =
  'transition-[border-color,box-shadow,background-color] duration-200 ease-out hover:border-ink/35 hover:shadow-paper motion-reduce:transition-none'
const FULL_CARD_CLASSES =
  `group relative flex min-w-0 cursor-pointer flex-col gap-1 rounded-sm border border-line bg-surface px-2 py-2 lg:gap-1.5 lg:px-3 lg:py-2.5 ${CARD_HOVER_CLASSES}`
const COMPACT_CARD_CLASSES =
  `group relative flex min-w-0 cursor-pointer select-none flex-col gap-1 rounded-sm border border-line bg-surface px-2 py-1.5 ${CARD_HOVER_CLASSES}`
const COMPACT_EXPAND_CLASSES =
  'grid grid-rows-[0fr] opacity-0 pointer-events-none transition-[grid-template-rows,opacity] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:grid-rows-[1fr] group-hover:opacity-100 group-hover:pointer-events-auto group-focus-within:grid-rows-[1fr] group-focus-within:opacity-100 group-focus-within:pointer-events-auto motion-reduce:transition-none'
const SELECTED_CARD_CLASSES = 'border-accent bg-accent-soft'
const DRAGGING_GHOST_CLASSES = 'opacity-35 border-dashed border-graphite bg-surface-2 pointer-events-none select-none'
const FLOATING_CARD_CLASSES = 'rotate-3 scale-[1.02] shadow-paper ring-1 ring-ink/15 pointer-events-none select-none'
const CHECKBOX_BASE_CLASSES = `size-4.5 shrink-0 cursor-pointer items-center justify-center rounded-sm border transition-colors ${INK_FOCUS_CLASSES}`
const CHECKBOX_ON_CLASSES = 'inline-flex border-accent bg-accent text-accent-ink'
const CHECKBOX_OFF_CLASSES = 'hidden border-line bg-surface text-transparent hover:border-ink group-hover:inline-flex group-focus-within:inline-flex'
const ID_CLASSES = 'shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-bold tracking-wide text-ink'
const TAG_CLASSES = 'max-w-[110px] truncate rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny text-muted'
const { t } = useI18n()
const CHECK_PATH = 'M3.5 8.5 6.5 11.5 12.5 5'
const LIVE_CANVAS_ICON = 'M2 2.5h5v4H2zM9 2.5h5v4H9zM2 9.5h5v4H2zM9 9.5h5v4H9z'

const roster = useRoster()
const projects = useProjects()
const terminalCanvas = useTerminalCanvas()

const gitStatus = computed(() => {
  const projectId = projects.selected?.id
  if (!projectId || !props.item.worktreePath) return null
  return cachedCardGitStatus(projectId, props.item.id)
})

watch(
  () => [projects.selected?.id, props.item.id, props.item.worktreePath] as const,
  ([projectId, itemId, worktreePath]) => {
    if (projectId && worktreePath) {
      void loadCardGitStatus(projectId, itemId)
    }
  },
  { immediate: true },
)
const itemUsage = useItemUsage(() => props.item.id)
const usageText = computed(() => formatItemUsage(itemUsage.value))
const displayId = computed(() => props.item.publicId ?? props.item.id)
const visibleTags = computed(() => props.item.tags.slice(0, MAX_VISIBLE_TAGS))
const extraTagsCount = computed(() => Math.max(0, props.item.tags.length - MAX_VISIBLE_TAGS))
const descriptionContent = computed(() => extractAttachments(props.item.description ?? ''))
const compactDescription = computed(() => descriptionContent.value.text.trim())
const isCompact = computed(() => props.density === 'compact')
const isCompactDone = computed(() => isCompact.value && props.column === DONE_COLUMN)
const closedAtMs = computed(() => (isCompactDone.value ? effectiveClosedAt(props.item) : null))
const relativeClosedAt = computed(() => formatRelativeClosedAt(closedAtMs.value))
const fullClosedAt = computed(() => formatFullClosedAt(closedAtMs.value))

const chip = computed(
  () => COLUMN_CHIP[props.column] ?? { label: STATE_CHIP[props.state], status: STATE_BADGE[props.state] },
)
const isFeature = computed(() => props.item.type === 'feature')
const isAutoClosed = computed(() => props.column === DONE_COLUMN && props.item.closedBy === CLOSED_BY_AUTOMATIC)
const ownerName = computed(() => (isUnassigned(props.item) ? UNASSIGNED_TEXT : (roster.profileOf(props.item.who)?.name ?? props.item.who)))

const action = computed(() => cardActionFor(props.item, props.column, props.state))

const progress = computed(() => {
  const { children, triageStep, criteria } = props.item
  if (props.column === DONE_COLUMN) {
    const hasChildren = children !== undefined && children.total > 0
    const criteriaTotal = criteria?.length ?? 0
    const total = Math.max(hasChildren ? children.total : criteriaTotal, DONE_SEGMENTS)
    const text = hasChildren
      ? t('backlog.microSummary', { total: children.total, done: children.total })
      : criteriaTotal > 0
        ? t('backlog.card.criteriaCount', { total: criteriaTotal, done: criteriaTotal }, criteriaTotal)
        : undefined
    return { total, filled: total, fillClass: 'bg-ok', text, statusText: undefined }
  }
  if (children && children.total > 0) {
    const filled = Math.min(children.done, children.total)
    return {
      total: children.total,
      filled,
      fillClass: 'bg-ok',
      text: t('backlog.microSummary', { total: children.total, done: filled }),
      statusText: undefined,
    }
  }
  if (props.state === 'triagem') {
    return { total: TRIAGE_STEP_COUNT, filled: triageStep ?? 0, fillClass: 'bg-accent', text: undefined, statusText: props.planLine }
  }
  if (props.state === 'gerando') {
    return { total: TRIAGE_STEP_COUNT, filled: 1, fillClass: 'bg-accent', text: undefined, statusText: props.planLine ?? t('backlog.card.generating') }
  }
  if (props.queued) {
    return { total: TRIAGE_STEP_COUNT, filled: 0, fillClass: 'bg-accent', text: undefined, statusText: t('backlog.card.queued') }
  }
  if (criteria && criteria.length > 0) {
    const filled = criteria.filter((criterion) => criterion.done).length
    const total = criteria.length
    return {
      total,
      filled,
      fillClass: 'bg-ok',
      text: t('backlog.card.criteriaCount', { total, done: filled }, total),
      statusText: undefined,
    }
  }
  return undefined
})

const percent = computed(() => {
  if (!progress.value || progress.value.total === 0) return 0
  return Math.round((progress.value.filled / progress.value.total) * 100)
})

function onCardClick(event: MouseEvent): void {
  if (props.selectable && event.shiftKey) {
    emit('toggleSelect', true)
    return
  }
  emit('open')
}

</script>

<template>
  <article
    tabindex="0"
    :data-card-id="item.id"
    :class="[
      isCompact ? COMPACT_CARD_CLASSES : FULL_CARD_CLASSES,
      !item.error && !floating && 'cursor-grab active:cursor-grabbing',
      selected && SELECTED_CARD_CLASSES,
      dragging && DRAGGING_GHOST_CLASSES,
      floating && FLOATING_CARD_CLASSES,
      INK_FOCUS_CLASSES,
    ]"
    @click="onCardClick"
    @keydown.enter.self="emit('open')"
  >
    <UiSketchBox v-if="item.error" tone="danger" class="pointer-events-none absolute inset-0" />
    <div v-if="isCompactDone" class="flex items-center gap-1.5" data-testid="card-done-compact-row">
      <span class="size-2 shrink-0 rounded-full" :class="BADGE_DOT[chip.status]" :title="chip.label" aria-hidden="true" />
      <span class="sr-only">{{ chip.label }}:</span>
      <span :class="ID_CLASSES" data-testid="card-id">{{ displayId }}</span>
      <h3 class="min-w-0 flex-1 truncate text-caption font-bold text-ink" :title="item.title">
        {{ item.title }}
      </h3>
      <span v-if="!floating" class="shrink-0" :title="ownerName">
        <UserAvatar v-if="isUnassigned(item)" :size="COMPACT_AVATAR_SIZE" />
        <AgentPortrait v-else :who="item.who" :size="COMPACT_AVATAR_SIZE" />
      </span>
      <span
        v-if="relativeClosedAt"
        class="shrink-0 text-tiny tabular-nums text-muted"
        :title="fullClosedAt"
        data-testid="card-done-relative-time"
      >
        {{ relativeClosedAt }}
      </span>
    </div>

    <template v-else>
    <header class="flex flex-wrap items-center gap-1.5">
      <span class="size-2 shrink-0 rounded-full" :class="BADGE_DOT[chip.status]" :title="chip.label" aria-hidden="true" />
      <span class="sr-only">{{ chip.label }}:</span>
      <span :class="ID_CLASSES" data-testid="card-id">{{ displayId }}</span>
      <UiMarker v-if="isFeature" tone="blue" class="text-tiny font-semibold">feature</UiMarker>
      <span
        v-if="!isCompact && sprintName"
        class="max-w-[120px] truncate rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny text-muted"
        :title="t('backlog.card.sprintTitle', { name: sprintName })"
        data-testid="card-sprint-badge"
      >
        {{ sprintName }}
      </span>
      <UiBadge v-if="isAutoClosed" status="trabalhando" :label="AUTO_CLOSED_LABEL" />
      <div v-if="!floating" class="ml-auto flex shrink-0 items-center gap-1.5">
        <button
          v-if="selectable"
          type="button"
          role="checkbox"
          :aria-checked="selected"
          :aria-label="t('backlog.card.selectAria', { title: item.title })"
          :class="[CHECKBOX_BASE_CLASSES, selected ? CHECKBOX_ON_CLASSES : CHECKBOX_OFF_CLASSES]"
          data-testid="card-select"
          @click.stop="emit('toggleSelect', $event.shiftKey)"
        >
          <svg viewBox="0 0 16 16" class="size-3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path :d="CHECK_PATH" />
          </svg>
        </button>
        <span class="inline-flex shrink-0 items-center" :title="ownerName">
          <UserAvatar v-if="isUnassigned(item)" :size="COMPACT_AVATAR_SIZE" />
          <AgentPortrait v-else :who="item.who" :size="COMPACT_AVATAR_SIZE" />
        </span>
      </div>
    </header>

    <p v-if="item.parent && !isCompact" class="hidden truncate text-meta text-muted lg:block">↳ {{ item.parent }}</p>
    <h3 class="min-w-0 line-clamp-2 text-caption lg:text-body leading-[1.3] font-bold text-ink" :title="item.title">
      {{ item.title }}
    </h3>
    <div
      v-if="isCompact && compactDescription"
      :class="COMPACT_EXPAND_CLASSES"
      data-testid="card-compact-description"
    >
      <div class="min-h-0 overflow-hidden">
        <p class="line-clamp-3 text-meta leading-[1.35] text-muted">{{ compactDescription }}</p>
      </div>
    </div>
    <div v-if="visibleTags.length > 0 && !isCompact" class="hidden flex-wrap items-center gap-1 lg:flex" data-testid="card-tags">
      <span v-for="tag in visibleTags" :key="tag" :class="TAG_CLASSES" :title="tag">{{ tag }}</span>
      <span v-if="extraTagsCount > 0" class="text-tiny text-muted">+{{ extraTagsCount }}</span>
    </div>
    <p v-if="usageText && !isCompact" class="hidden text-meta text-muted xl:block" data-testid="card-usage">{{ usageText }}</p>
    <div
      v-if="gitStatus && gitStatus.hasWorktree && !isCompact"
      class="flex flex-wrap items-center gap-1.5 text-tiny text-muted"
      data-testid="card-git-status"
      @click.stop
    >
      <span v-if="gitStatus.branch" class="max-w-[140px] truncate rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-ink">
        {{ gitStatus.branch }}
      </span>
      <span
        v-if="gitStatus.additions > 0 || gitStatus.deletions > 0"
        class="rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono"
      >
        <span class="text-ok">+{{ gitStatus.additions }}</span>
        <span class="ml-1 text-danger">-{{ gitStatus.deletions }}</span>
      </span>
      <a
        v-if="gitStatus.prUrl"
        :href="gitStatus.prUrl"
        target="_blank"
        rel="noopener noreferrer"
        class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-ink hover:border-accent"
        :class="{
          'text-danger': gitStatus.ciStatus === 'failed',
          'text-ok': gitStatus.ciStatus === 'passed',
        }"
      >
        PR #{{ gitStatus.prNumber }}
        <template v-if="gitStatus.prState === 'merged'"> · {{ t('delivery.pr.merged') }}</template>
        <template v-else-if="gitStatus.prState === 'closed'"> · {{ t('delivery.pr.closed') }}</template>
        <template v-else-if="gitStatus.ciStatus === 'failed'"> · {{ t('delivery.pr.ciFailed') }}</template>
        <template v-else-if="gitStatus.ciStatus === 'passed'"> · {{ t('delivery.pr.ciPassed') }}</template>
        <template v-else-if="gitStatus.ciStatus === 'running'"> · {{ t('delivery.pr.ciRunning') }}</template>
      </a>
    </div>
    <p v-if="item.error" role="alert" class="text-caption font-semibold text-danger">
      {{ t('backlog.card.readError', { reason: item.error.reason }) }}
    </p>

    <div
      v-if="isCompact && action"
      :class="COMPACT_EXPAND_CLASSES"
      data-testid="card-compact-actions"
    >
      <div class="min-h-0 overflow-hidden">
        <div class="flex items-center gap-1.5 pt-0.5">
          <BacklogPlanActions :action="action" @action="emit('action', $event)" />
        </div>
      </div>
    </div>

    <div v-if="!isCompact && (action || !floating)" class="mt-auto flex items-center gap-1.5 pt-0.5 lg:gap-2">
      <BacklogPlanActions v-if="action" :action="action" class="hidden lg:flex" @action="emit('action', $event)" />
      <button
        v-if="!floating"
        type="button"
        :class="`ml-auto inline-flex h-6.5 cursor-pointer items-center gap-1 rounded-sm border border-line bg-paper px-2 text-tiny font-medium text-muted transition-colors hover:border-ink-pen hover:bg-accent-soft hover:text-ink-pen ${INK_FOCUS_CLASSES}`"
        :title="t('backlog.card.viewInCanvas')"
        data-testid="card-view-in-canvas"
        @click.stop="terminalCanvas.openTaskInCanvas(item.id)"
      >
        <UiIcon :path="LIVE_CANVAS_ICON" :size="12" />
        <span>{{ t('backlog.card.viewInCanvas') }}</span>
      </button>
    </div>

    <div v-if="progress" class="flex flex-col gap-1" data-testid="card-progress">
      <p v-if="progress.text" class="hidden justify-between text-meta text-muted xl:flex">
        <span>{{ progress.text }}</span>
        <span>{{ percent }}%</span>
      </p>
      <p v-else-if="progress.statusText" class="truncate text-tiny text-muted">{{ progress.statusText }}</p>
      <div class="flex gap-0.75">
        <span
          v-for="segment in progress.total"
          :key="segment"
          class="h-1 flex-1 rounded-sm"
          :class="segment <= progress.filled ? progress.fillClass : 'bg-surface-2'"
        />
      </div>
    </div>
    </template>
  </article>
</template>
