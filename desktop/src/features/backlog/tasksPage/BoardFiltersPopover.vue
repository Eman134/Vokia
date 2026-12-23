<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { TOOLBAR_BUTTON_CLASSES } from '../../../ui/handDrawn'
import UiSegmented from '../../../ui/UiSegmented.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import {
  INTERACTION_FILTER_OPTIONS,
  SPRINT_ALL_FILTER,
  SPRINT_NONE_FILTER,
  TIME_FILTER_OPTIONS,
} from '../backlogFilters'
import { useBacklog } from '../useBacklog'
import { CLEAR_BUTTON_CLASSES, FILTER_SELECT_CLASSES, STROKE_ICON_ATTRS } from './tasksPageClasses'
import { ALL_FILTER_VALUE, UNASSIGNED_FILTER_VALUE, type BoardFilters } from './useBoardFilters'

const props = defineProps<{ filters: BoardFilters }>()

const { t } = useI18n()
const backlog = useBacklog()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)

function clearAndClose(): void {
  props.filters.clear()
  menu.close()
}
</script>

<template>
  <div ref="root" class="relative" @keydown.escape="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      :class="[TOOLBAR_BUTTON_CLASSES, filters.activeCount.value > 0 && 'border-accent/50 bg-accent-soft/40 text-ink']"
      :aria-label="t('backlog.page.filters')"
      :aria-expanded="menu.open.value"
      data-testid="backlog-filters-toggle"
      @click="menu.toggle"
    >
      <svg viewBox="0 0 16 16" class="size-3.5 shrink-0" stroke-width="1.5" v-bind="STROKE_ICON_ATTRS">
        <path d="M2 3h12l-4.5 5.2v4l-3 1.3V8.2L2 3Z" />
      </svg>
      <span>{{ t('backlog.page.filters') }}</span>
      <span v-if="filters.activeCount.value > 0" class="rounded-full bg-accent px-1.5 text-tiny font-semibold text-accent-ink">
        {{ filters.activeCount.value }}
      </span>
    </button>
    <div
      v-if="menu.open.value"
      class="absolute left-0 top-full z-30 mt-1.5 flex w-68 max-w-[calc(100vw-2rem)] flex-col gap-2 rounded-md border border-line bg-surface p-3 shadow-paper"
    >
      <UiSegmented
        v-if="filters.featureOptions.value.length > 1"
        v-model="filters.feature.value"
        :options="filters.featureOptions.value"
        :label="t('backlog.page.filterFeatureLabel')"
        wrap
      />
      <select v-model="filters.owner.value" :class="FILTER_SELECT_CLASSES" :aria-label="t('backlog.page.filterOwnerAria')" data-testid="filter-owner">
        <option :value="ALL_FILTER_VALUE">{{ t('backlog.page.ownerAll') }}</option>
        <option :value="UNASSIGNED_FILTER_VALUE">{{ t('backlog.page.ownerUnassigned') }}</option>
        <option v-for="owner in filters.ownerOptions.value" :key="owner.value" :value="owner.value">{{ owner.label }}</option>
      </select>
      <select
        v-if="filters.tagOptions.value.length > 0"
        v-model="filters.tag.value"
        :class="FILTER_SELECT_CLASSES"
        :aria-label="t('backlog.page.filterTagAria')"
        data-testid="filter-tag"
      >
        <option :value="ALL_FILTER_VALUE">{{ t('backlog.page.tagAll') }}</option>
        <option v-for="tag in filters.tagOptions.value" :key="tag" :value="tag">{{ tag }}</option>
      </select>
      <select v-model="filters.type.value" :class="FILTER_SELECT_CLASSES" :aria-label="t('backlog.page.filterTypeAria')" data-testid="filter-type">
        <option :value="ALL_FILTER_VALUE">{{ t('backlog.page.typeAll') }}</option>
        <option value="task">{{ t('backlog.page.typeTasks') }}</option>
        <option value="feature">{{ t('backlog.page.typeFeatures') }}</option>
      </select>
      <select v-model="filters.sprint.value" :class="FILTER_SELECT_CLASSES" :aria-label="t('backlog.page.filterSprintAria')" data-testid="filter-sprint">
        <option :value="SPRINT_ALL_FILTER">{{ t('backlog.sprintAll') }}</option>
        <option :value="SPRINT_NONE_FILTER">{{ t('backlog.sprintNone') }}</option>
        <option v-for="sprint in backlog.sprints" :key="sprint.id" :value="sprint.id">{{ sprint.name }}</option>
      </select>
      <select v-model="filters.time.value" :class="FILTER_SELECT_CLASSES" :aria-label="t('backlog.page.filterTimeAria')" data-testid="filter-time">
        <option v-for="option in TIME_FILTER_OPTIONS" :key="option.value" :value="option.value">{{ option.label }}</option>
      </select>
      <select
        v-model="filters.interaction.value"
        :class="FILTER_SELECT_CLASSES"
        :aria-label="t('backlog.page.filterInteractionsAria')"
        data-testid="filter-interactions"
      >
        <option v-for="option in INTERACTION_FILTER_OPTIONS" :key="option.value" :value="option.value">{{ option.label }}</option>
      </select>
      <button v-if="filters.hasActive.value" type="button" :class="[CLEAR_BUTTON_CLASSES, 'h-7 px-2']" @click="clearAndClose">
        {{ t('backlog.page.clearFilters') }}
      </button>
    </div>
  </div>
</template>
