<script setup lang="ts">
import { Check, ChevronDown, Filter, Flag, SlidersHorizontal, X } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import UiProgress from '../../../ui/UiProgress.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { SPRINT_ALL_FILTER, SPRINT_NONE_FILTER } from '../backlogFilters'
import { milestoneDueStatus, milestoneProgressPercent } from '../milestones/milestoneDates'
import { useBacklog } from '../useBacklog'

const props = defineProps<{ milestoneFilter: string }>()
const emit = defineEmits<{
  'update:milestoneFilter': [value: string]
  openManager: []
}>()

const MENU_ITEM_CLASSES = `flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left text-caption text-ink hover:bg-hover ${INK_FOCUS_CLASSES}`
const STRIP_BTN_CLASSES = `inline-flex h-6 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 text-tiny font-medium text-ink transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const backlog = useBacklog()
const menuRoot = ref<HTMLElement>()
const menuTrigger = ref<HTMLElement>()
const menu = usePopoverMenu(menuRoot, menuTrigger)

const isFilteredToSpecific = computed(
  () => props.milestoneFilter !== SPRINT_ALL_FILTER && props.milestoneFilter !== SPRINT_NONE_FILTER,
)

const milestone = computed(() =>
  isFilteredToSpecific.value ? (backlog.sprintById(props.milestoneFilter) ?? null) : backlog.activeSprint,
)

const percent = computed(() => (milestone.value ? milestoneProgressPercent(milestone.value) : 0))
const dueStatus = computed(() => (milestone.value ? milestoneDueStatus(milestone.value) : null))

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

function selectFilter(value: string): void {
  emit('update:milestoneFilter', value)
  menu.close()
}

function toggleFilterCurrent(): void {
  if (!milestone.value) return
  if (props.milestoneFilter === milestone.value.id) {
    emit('update:milestoneFilter', SPRINT_ALL_FILTER)
  } else {
    emit('update:milestoneFilter', milestone.value.id)
  }
}
</script>

<template>
  <div
    v-if="milestone"
    class="flex flex-wrap items-center gap-2.5 rounded-md border border-line bg-surface px-3 py-1.5 text-caption"
    data-testid="sprint-progress-strip"
  >
    <div ref="menuRoot" class="relative">
      <button
        ref="menuTrigger"
        type="button"
        :aria-label="t('backlog.sprints.switcherAria')"
        :aria-expanded="menu.open.value"
        :class="`inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-1 py-0.5 font-semibold text-ink hover:bg-hover ${INK_FOCUS_CLASSES}`"
        data-testid="milestone-strip-switcher"
        @click="menu.toggle"
      >
        <UiIcon :icon="Flag" :size="13" class="shrink-0 text-accent" />
        <span class="max-w-52 truncate">{{ milestone.name }}</span>
        <UiIcon :icon="ChevronDown" :size="12" class="shrink-0 text-muted" />
      </button>

      <div
        v-if="menu.open.value"
        class="absolute left-0 top-full z-30 mt-1.5 flex w-64 max-w-[calc(100vw-2rem)] flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
      >
        <button type="button" :class="MENU_ITEM_CLASSES" @click="selectFilter(SPRINT_ALL_FILTER)">
          <span class="truncate">{{ t('backlog.sprintAll') }}</span>
          <UiIcon v-if="milestoneFilter === SPRINT_ALL_FILTER" :icon="Check" :size="13" class="shrink-0 text-accent" />
        </button>
        <button type="button" :class="MENU_ITEM_CLASSES" @click="selectFilter(SPRINT_NONE_FILTER)">
          <span class="truncate">{{ t('backlog.sprintNone') }}</span>
          <UiIcon v-if="milestoneFilter === SPRINT_NONE_FILTER" :icon="Check" :size="13" class="shrink-0 text-accent" />
        </button>
        <div v-if="backlog.sprints.length > 0" class="my-1 border-t border-line" />
        <div class="flex max-h-56 flex-col gap-0.5 overflow-y-auto">
          <button
            v-for="entry in backlog.sprints"
            :key="entry.id"
            type="button"
            :class="MENU_ITEM_CLASSES"
            @click="selectFilter(entry.id)"
          >
            <span class="flex min-w-0 items-center gap-1.5">
              <span
                class="size-1.5 shrink-0 rounded-full"
                :class="entry.status === 'ativa' ? 'bg-ok' : entry.status === 'planejada' ? 'bg-accent' : 'bg-faint'"
              />
              <span class="truncate">{{ entry.name }}</span>
            </span>
            <span class="flex shrink-0 items-center gap-1.5 text-tiny text-muted tabular-nums">
              <span>{{ entry.doneItems }}/{{ entry.totalItems }}</span>
              <UiIcon v-if="milestoneFilter === entry.id" :icon="Check" :size="13" class="text-accent" />
            </span>
          </button>
        </div>
      </div>
    </div>

    <span v-if="dueLabel" class="shrink-0 rounded-sm px-1.5 py-0.5 text-tiny tabular-nums" :class="dueChipClass">
      {{ dueLabel }}
    </span>

    <span
      v-if="milestone.goal"
      class="hidden min-w-0 flex-1 truncate text-muted md:block"
      :title="milestone.goal"
    >
      {{ milestone.goal }}
    </span>

    <div class="ml-auto flex flex-wrap items-center gap-2">
      <div class="flex items-center gap-2">
        <UiProgress :value="percent" tone="ok" class="w-24" />
        <span class="text-tiny text-muted tabular-nums">{{ milestone.doneItems }}/{{ milestone.totalItems }} ({{ percent }}%)</span>
      </div>

      <button
        type="button"
        :class="[
          STRIP_BTN_CLASSES,
          milestoneFilter === milestone.id && 'border-accent/50 bg-accent-soft text-accent',
        ]"
        :aria-label="milestoneFilter === milestone.id ? t('backlog.sprints.clearBoardFilter') : t('backlog.sprints.filterBoard')"
        data-testid="milestone-strip-filter-toggle"
        @click="toggleFilterCurrent()"
      >
        <UiIcon :icon="milestoneFilter === milestone.id ? X : Filter" :size="11" />
        <span>{{ milestoneFilter === milestone.id ? t('backlog.sprints.filteringBoard') : t('backlog.sprints.filterBoard') }}</span>
      </button>

      <button
        type="button"
        :class="STRIP_BTN_CLASSES"
        data-testid="milestone-strip-manage"
        @click="emit('openManager')"
      >
        <UiIcon :icon="SlidersHorizontal" :size="11" class="text-muted" />
        <span class="hidden sm:inline">{{ t('backlog.sprints.manageButton') }}</span>
      </button>
    </div>
  </div>
</template>
