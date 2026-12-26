<script setup lang="ts">
import { Calendar, CheckCircle2, ChevronDown, ChevronRight, Eye, Flag, Pause, Play, RotateCcw } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../../ui/UiBadge.vue'
import UiButton from '../../../ui/UiButton.vue'
import UiDeleteButton from '../../../ui/UiDeleteButton.vue'
import UiEditButton from '../../../ui/UiEditButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiProgress from '../../../ui/UiProgress.vue'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { Sprint, SprintStatus } from '../backlogTypes'
import MilestoneCardsDrawer from './MilestoneCardsDrawer.vue'
import { formatMilestoneDateRange, milestoneDueStatus, milestoneProgressPercent } from './milestoneDates'

const props = defineProps<{
  milestone: Sprint
  hasOtherActive: boolean
  busy: boolean
  expandedCards: boolean
  closing: boolean
  deleting: boolean
  moveTargetId: string
  moveTargetOptions: readonly Sprint[]
}>()

const emit = defineEmits<{
  toggleCards: []
  viewOnBoard: []
  activate: []
  pause: []
  reopen: []
  edit: []
  startClose: []
  cancelClose: []
  confirmClose: []
  'update:moveTargetId': [value: string]
  startDelete: []
  cancelDelete: []
  confirmDelete: []
}>()

const CARD_CLASSES = 'flex flex-col gap-2.5 rounded-md border border-line bg-bg p-3.5 transition-colors'
const ACTION_BUTTON_CLASSES = `inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 text-caption text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-45 ${INK_FOCUS_CLASSES}`

const STATUS_BADGE_KIND: Record<SprintStatus, 'trabalhando' | 'backlog' | 'livre'> = {
  ativa: 'trabalhando',
  planejada: 'backlog',
  encerrada: 'livre',
}

const { t, locale } = useI18n()

const statusLabel = computed(() => {
  if (props.milestone.status === 'ativa') return t('backlog.sprints.statusActive')
  if (props.milestone.status === 'planejada') return t('backlog.sprints.statusPlanned')
  return t('backlog.sprints.statusClosed')
})

const dateRange = computed(() =>
  formatMilestoneDateRange(props.milestone, locale.value, {
    fromDate: (date) => t('backlog.sprints.fromDate', { date }),
    untilDate: (date) => t('backlog.sprints.untilDate', { date }),
  }),
)

const dueStatus = computed(() => milestoneDueStatus(props.milestone))

const dueLabel = computed(() => {
  if (!dueStatus.value) return null
  if (dueStatus.value.kind === 'dueToday') return t('backlog.sprints.dueToday')
  if (dueStatus.value.kind === 'overdue') return t('backlog.sprints.overdue', { count: dueStatus.value.days })
  return t('backlog.sprints.daysLeft', { count: dueStatus.value.days }, dueStatus.value.days)
})

const dueChipClass = computed(() => {
  if (!dueStatus.value) return ''
  if (dueStatus.value.tone === 'danger') return 'bg-mark-pink/45 text-danger font-medium'
  if (dueStatus.value.tone === 'warn') return 'bg-warn-soft text-warn-text font-medium'
  return 'bg-surface-2 text-muted'
})

const percent = computed(() => milestoneProgressPercent(props.milestone))
const pendingCount = computed(() => Math.max(0, props.milestone.totalItems - props.milestone.doneItems))
</script>

<template>
  <article
    :class="[CARD_CLASSES, milestone.status === 'ativa' && 'border-accent/45']"
    :data-testid="`sprint-row-${milestone.id}`"
  >
    <div class="flex flex-wrap items-start justify-between gap-2">
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <UiIcon
            :icon="Flag"
            :size="14"
            class="shrink-0"
            :class="milestone.status === 'ativa' ? 'text-accent' : 'text-muted'"
          />
          <span class="text-body font-semibold text-ink">{{ milestone.name }}</span>
          <UiBadge :status="STATUS_BADGE_KIND[milestone.status]" :label="statusLabel" />
          <span v-if="dateRange" class="inline-flex items-center gap-1 text-tiny text-muted tabular-nums">
            <UiIcon :icon="Calendar" :size="11" class="shrink-0" />
            {{ dateRange }}
          </span>
          <span v-if="dueLabel" class="rounded-sm px-1.5 py-0.5 text-tiny tabular-nums" :class="dueChipClass">
            {{ dueLabel }}
          </span>
        </div>
        <p v-if="milestone.goal" class="mt-1 text-caption text-muted">{{ milestone.goal }}</p>
      </div>

      <div class="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          :disabled="busy"
          :class="ACTION_BUTTON_CLASSES"
          data-testid="milestone-view-board-btn"
          @click="emit('viewOnBoard')"
        >
          <UiIcon :icon="Eye" :size="12" class="text-muted" />
          <span>{{ t('backlog.sprints.viewOnBoard') }}</span>
        </button>

        <button
          v-if="milestone.status === 'planejada'"
          type="button"
          :disabled="busy"
          :class="ACTION_BUTTON_CLASSES"
          data-testid="sprint-activate-btn"
          @click="emit('activate')"
        >
          <UiIcon :icon="Play" :size="12" class="text-ok" />
          <span>{{ hasOtherActive ? t('backlog.sprints.switchActive') : t('backlog.sprints.activate') }}</span>
        </button>

        <button
          v-if="milestone.status === 'ativa'"
          type="button"
          :disabled="busy"
          :class="ACTION_BUTTON_CLASSES"
          data-testid="milestone-pause-btn"
          @click="emit('pause')"
        >
          <UiIcon :icon="Pause" :size="12" class="text-muted" />
          <span>{{ t('backlog.sprints.pause') }}</span>
        </button>

        <button
          v-if="milestone.status !== 'encerrada'"
          type="button"
          :disabled="busy"
          :class="ACTION_BUTTON_CLASSES"
          data-testid="sprint-close-btn"
          @click="emit('startClose')"
        >
          <UiIcon :icon="CheckCircle2" :size="12" class="text-ok" />
          <span>{{ t('backlog.sprints.close') }}</span>
        </button>

        <button
          v-if="milestone.status === 'encerrada'"
          type="button"
          :disabled="busy"
          :class="ACTION_BUTTON_CLASSES"
          data-testid="milestone-reopen-btn"
          @click="emit('reopen')"
        >
          <UiIcon :icon="RotateCcw" :size="12" class="text-muted" />
          <span>{{ t('backlog.sprints.reopen') }}</span>
        </button>

        <UiEditButton
          v-if="milestone.status !== 'encerrada'"
          :disabled="busy"
          @press="emit('edit')"
        />
        <UiDeleteButton
          :disabled="busy"
          data-testid="sprint-delete-btn"
          @press="emit('startDelete')"
        />
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <UiProgress :value="percent" tone="ok" pencil class="min-w-28 flex-1" />
      <span class="text-tiny text-muted tabular-nums">
        {{ milestone.doneItems }}/{{ milestone.totalItems }} ({{ percent }}%)
      </span>
      <span v-if="pendingCount > 0 && milestone.status !== 'encerrada'" class="text-tiny text-faint tabular-nums">
        · {{ t('backlog.sprints.pendingCount', { count: pendingCount }, pendingCount) }}
      </span>
      <button
        type="button"
        :aria-expanded="expandedCards"
        :class="`ml-auto inline-flex h-6 cursor-pointer items-center gap-1 rounded-sm px-1.5 text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        data-testid="milestone-cards-toggle"
        @click="emit('toggleCards')"
      >
        <UiIcon :icon="expandedCards ? ChevronDown : ChevronRight" :size="12" />
        <span>{{ t('backlog.sprints.cardsToggle', { count: milestone.totalItems }, milestone.totalItems) }}</span>
      </button>
    </div>

    <MilestoneCardsDrawer v-if="expandedCards" :milestone="milestone" :busy="busy" />

    <div v-if="closing" class="mt-1 flex flex-col gap-2.5 rounded-sm border border-line bg-surface p-3">
      <p class="text-caption font-medium text-ink">
        {{ t('backlog.sprints.closePrompt', { name: milestone.name }) }}
      </p>
      <template v-if="pendingCount > 0">
        <p class="text-tiny text-muted">
          {{ t('backlog.sprints.closePendingHint', { count: pendingCount }, pendingCount) }}
        </p>
        <select
          :value="moveTargetId"
          class="h-8 cursor-pointer rounded-md border border-line bg-surface px-2 text-caption text-ink"
          :aria-label="t('backlog.sprints.movePendingAria')"
          @change="emit('update:moveTargetId', ($event.target as HTMLSelectElement).value)"
        >
          <option value="">{{ t('backlog.sprints.leaveUnassigned') }}</option>
          <option v-for="target in moveTargetOptions" :key="target.id" :value="target.id">
            {{ t('backlog.sprints.moveTo', { name: target.name }) }}
          </option>
        </select>
      </template>
      <div class="flex justify-end gap-2">
        <UiButton type="button" variant="quiet" size="sm" :disabled="busy" @press="emit('cancelClose')">
          {{ t('common.cancel') }}
        </UiButton>
        <UiButton type="button" variant="primary" size="sm" :disabled="busy" @press="emit('confirmClose')">
          {{ t('backlog.sprints.confirmClose') }}
        </UiButton>
      </div>
    </div>

    <div v-if="deleting" class="mt-1 flex flex-wrap items-center justify-between gap-2 rounded-sm border border-line bg-surface p-3">
      <span class="text-caption text-ink">{{ t('backlog.sprints.deletePrompt') }}</span>
      <div class="flex gap-2">
        <UiButton type="button" variant="quiet" size="sm" :disabled="busy" @press="emit('cancelDelete')">
          {{ t('common.cancel') }}
        </UiButton>
        <UiButton type="button" variant="danger" size="sm" :disabled="busy" @press="emit('confirmDelete')">
          {{ t('backlog.sprints.confirmDelete') }}
        </UiButton>
      </div>
    </div>
  </article>
</template>
