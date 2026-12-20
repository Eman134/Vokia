<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { TOOLBAR_BUTTON_CLASSES } from '../../../ui/handDrawn'
import UiCreateButton from '../../../ui/UiCreateButton.vue'
import { useProjects } from '../../projects/useProjects'
import { useBacklog } from '../useBacklog'
import BoardFiltersPopover from './BoardFiltersPopover.vue'
import { CLEAR_BUTTON_CLASSES, FILTER_ROW_CLASSES, SEARCH_INPUT_CLASSES, STROKE_ICON_ATTRS } from './tasksPageClasses'
import type { BoardFilters } from './useBoardFilters'

defineProps<{ filters: BoardFilters }>()
const emit = defineEmits<{ openArchived: []; openSprints: []; openImport: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const projects = useProjects()
const searchInput = ref<HTMLInputElement | null>(null)

defineExpose({ focusSearch: () => searchInput.value?.focus() })
</script>

<template>
  <div :class="FILTER_ROW_CLASSES">
    <div v-if="filters.topLevelItems.value.length > 0" class="flex min-w-0 flex-1 flex-wrap items-center gap-2">
      <input
        ref="searchInput"
        v-model="filters.searchQuery.value"
        type="search"
        :class="SEARCH_INPUT_CLASSES"
        :placeholder="t('backlog.page.searchPlaceholder')"
        :aria-label="t('backlog.page.searchAria')"
        data-testid="backlog-search"
      />
      <BoardFiltersPopover :filters="filters" />
      <button
        v-if="filters.hasActive.value"
        type="button"
        :class="[CLEAR_BUTTON_CLASSES, 'h-8 px-2.5']"
        data-testid="backlog-clear-filters"
        @click="filters.clear"
      >
        {{ t('backlog.page.clear') }}
      </button>
      <span class="text-tiny text-muted tabular-nums">
        {{ t('backlog.page.countOf', { visible: filters.visibleItems.value.length, total: filters.topLevelItems.value.length }) }}
      </span>
    </div>

    <div class="ml-auto flex shrink-0 flex-wrap items-center gap-1.5">
      <button
        type="button"
        :disabled="!projects.selected"
        :class="TOOLBAR_BUTTON_CLASSES"
        :title="t('backlog.page.importButton')"
        :aria-label="t('backlog.page.importButton')"
        data-testid="open-import-issues"
        @click="emit('openImport')"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" stroke-width="1.6" class="shrink-0 text-muted" v-bind="STROKE_ICON_ATTRS">
          <path d="M8 2v8" />
          <path d="m4.8 7.2 3.2 3.2 3.2-3.2" />
          <path d="M2.5 11.5v1.2c0 .5.4.9.9.9h9.2c.5 0 .9-.4.9-.9v-1.2" />
        </svg>
        <span class="@max-[34rem]:hidden">{{ t('backlog.page.importButton') }}</span>
      </button>
      <button
        type="button"
        :disabled="!projects.selected"
        :class="TOOLBAR_BUTTON_CLASSES"
        :title="t('backlog.page.archivedButton')"
        :aria-label="t('backlog.page.archivedButton')"
        data-testid="open-archived-items"
        @click="emit('openArchived')"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" stroke-width="1.6" class="shrink-0 text-muted" v-bind="STROKE_ICON_ATTRS">
          <rect x="1.8" y="2.5" width="12.4" height="3.2" rx="0.8" />
          <path d="M3 5.7v7.1c0 .5.4.9.9.9h8.2c.5 0 .9-.4.9-.9V5.7" />
          <path d="M6.3 8.8h3.4" />
        </svg>
        <span class="@max-[34rem]:hidden">{{ t('backlog.page.archivedButton') }}</span>
      </button>
      <button
        type="button"
        :disabled="!projects.selected"
        :class="TOOLBAR_BUTTON_CLASSES"
        :title="t('backlog.sprintsButton')"
        :aria-label="t('backlog.sprintsButton')"
        data-testid="open-sprint-manager"
        @click="emit('openSprints')"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" stroke-width="1.6" class="shrink-0 text-muted" v-bind="STROKE_ICON_ATTRS">
          <path d="M2.5 5.2 8 2.4l5.5 2.8L8 8Z" />
          <path d="M2.5 8.2 8 11l5.5-2.8" />
          <path d="M2.5 11.2 8 14l5.5-2.8" />
        </svg>
        <span class="@max-[34rem]:hidden">{{ t('backlog.sprintsButton') }}</span>
      </button>
      <UiCreateButton :disabled="!projects.selected" @press="backlog.startRequest()">
        {{ t('backlog.newRequest') }}
      </UiCreateButton>
    </div>
  </div>
</template>
