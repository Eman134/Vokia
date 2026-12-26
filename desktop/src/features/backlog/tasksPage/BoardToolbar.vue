<script setup lang="ts">
import { Archive, Download, Flag } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { TOOLBAR_BUTTON_CLASSES } from '../../../ui/handDrawn'
import UiCreateButton from '../../../ui/UiCreateButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { useProjects } from '../../projects/useProjects'
import { useBacklog } from '../useBacklog'
import BoardFiltersPopover from './BoardFiltersPopover.vue'
import { CLEAR_BUTTON_CLASSES, FILTER_ROW_CLASSES, SEARCH_INPUT_CLASSES } from './tasksPageClasses'
import type { BoardFilters } from './useBoardFilters'

defineProps<{ filters: BoardFilters }>()
const emit = defineEmits<{ openArchived: []; openSprints: []; openImport: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const projects = useProjects()
const searchInput = ref<HTMLInputElement | null>(null)
const openMilestonesCount = computed(() => backlog.sprints.filter((sprint) => sprint.status !== 'encerrada').length)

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
      <UiTooltip :text="t('backlog.page.importButton')">
        <button
          type="button"
          :disabled="!projects.selected"
          :class="`${TOOLBAR_BUTTON_CLASSES} @max-3xl:px-2`"
          :aria-label="t('backlog.page.importButton')"
          data-testid="open-import-issues"
          @click="emit('openImport')"
        >
          <UiIcon :icon="Download" :size="14" class="shrink-0 text-muted" />
          <span class="@max-3xl:hidden">{{ t('backlog.page.importButton') }}</span>
        </button>
      </UiTooltip>
      <UiTooltip :text="t('backlog.page.archivedButton')">
        <button
          type="button"
          :disabled="!projects.selected"
          :class="`${TOOLBAR_BUTTON_CLASSES} @max-3xl:px-2`"
          :aria-label="t('backlog.page.archivedButton')"
          data-testid="open-archived-items"
          @click="emit('openArchived')"
        >
          <UiIcon :icon="Archive" :size="14" class="shrink-0 text-muted" />
          <span class="@max-3xl:hidden">{{ t('backlog.page.archivedButton') }}</span>
        </button>
      </UiTooltip>
      <UiTooltip :text="t('backlog.sprintsButton')">
        <button
          type="button"
          :disabled="!projects.selected"
          :class="`${TOOLBAR_BUTTON_CLASSES} @max-3xl:px-2`"
          :aria-label="t('backlog.sprintsButton')"
          data-testid="open-sprint-manager"
          @click="emit('openSprints')"
        >
          <UiIcon :icon="Flag" :size="14" class="shrink-0 text-muted" />
          <span class="@max-3xl:hidden">{{ t('backlog.sprintsButton') }}</span>
          <span
            v-if="openMilestonesCount > 0"
            class="rounded-full bg-surface-2 px-1.5 text-tiny font-semibold text-muted tabular-nums"
          >
            {{ openMilestonesCount }}
          </span>
        </button>
      </UiTooltip>
      <UiCreateButton :disabled="!projects.selected" @press="backlog.startRequest()">
        {{ t('backlog.newRequest') }}
      </UiCreateButton>
    </div>
  </div>
</template>
