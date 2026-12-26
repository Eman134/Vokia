<script setup lang="ts">
import { computed, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, FolderTree } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import type { AppPage } from '../railNav'
import { useNavigation } from '../useNavigation'
import BranchPicker from './BranchPicker.vue'
import DiffTotals from './DiffTotals.vue'
import PanelMark from './PanelMark.vue'
import { ACTIVE_CLASSES, IDLE_CLASSES, SLIM_BUTTON_CLASSES, WIDE_ROW_CLASSES } from './pagesClasses'
import ProjectPicker from './ProjectPicker.vue'
import { FILES_TARGET, useProjectPages } from './useProjectPages'

const DIFF_PAGE: AppPage = 'diff'
const TASKS_PAGE: AppPage = 'backlog'

// Ilha e rodapé recolhem cada um a sua preferência; sem ícone de recolher, a lista fica sempre completa.
defineProps<{ collapseIcon?: Component; pickerPanelClass: string }>()
const emit = defineEmits<{ collapse: [] }>()

const { t } = useI18n()
const navigation = useNavigation()
const pages = useProjectPages()

const mainPages = computed(() => pages.pages.filter((item) => item.page !== DIFF_PAGE))
const diffPage = computed(() => pages.pages.find((item) => item.page === DIFF_PAGE))
</script>

<template>
  <div class="flex items-center">
    <ProjectPicker v-slot="{ label }" class="flex-1" :trigger-class="`${WIDE_ROW_CLASSES} font-semibold text-ink hover:bg-hover`" :panel-class="pickerPanelClass">
      <span class="min-w-0 flex-1 truncate">{{ label }}</span>
      <UiIcon :icon="ChevronDown" :size="12" class="shrink-0 text-muted" />
    </ProjectPicker>
    <button v-if="collapseIcon" type="button" data-testid="project-pages-collapse" :class="[SLIM_BUTTON_CLASSES, IDLE_CLASSES]" :aria-label="t('pages.collapse')" :title="t('pages.collapse')" @click="emit('collapse')">
      <UiIcon :icon="collapseIcon" :size="14" />
    </button>
  </div>
  <button
    v-for="item in mainPages"
    :key="item.page"
    type="button"
    :data-testid="`project-page-${item.page}`"
    :class="[WIDE_ROW_CLASSES, navigation.page === item.page ? ACTIVE_CLASSES : 'text-ink hover:bg-hover']"
    :aria-pressed="navigation.page === item.page"
    @click="pages.open(item.page)"
  >
    <UiIcon :icon="item.icon" :size="15" class="shrink-0 text-muted" />
    <span class="min-w-0 flex-1 truncate">{{ item.label }}</span>
    <span v-if="item.page === TASKS_PAGE && pages.openTasks > 0" class="shrink-0 text-tiny tabular-nums text-muted">{{ pages.openTasks }}</span>
  </button>
  <span v-if="diffPage || pages.filesAvailable" class="mx-2 my-1 h-px shrink-0 bg-line" aria-hidden="true" />
  <BranchPicker v-if="diffPage && pages.git.branch" :panel-class="pickerPanelClass" />
  <button
    v-if="pages.filesAvailable"
    type="button"
    data-testid="project-pages-files"
    :class="[WIDE_ROW_CLASSES, pages.isFilesOpen ? ACTIVE_CLASSES : 'text-ink hover:bg-hover']"
    :aria-pressed="pages.isFilesOpen"
    @click="pages.open(FILES_TARGET)"
  >
    <UiIcon :icon="FolderTree" :size="15" class="shrink-0 text-muted" />
    <span class="min-w-0 flex-1 truncate">{{ t('sidePanel.files') }}</span>
    <PanelMark />
  </button>
  <button
    v-if="diffPage"
    type="button"
    data-testid="project-page-diff"
    :class="[WIDE_ROW_CLASSES, pages.isDiffOpen ? ACTIVE_CLASSES : 'text-ink hover:bg-hover']"
    :aria-pressed="pages.isDiffOpen"
    @click="pages.open(DIFF_PAGE)"
  >
    <UiIcon :icon="diffPage.icon" :size="15" class="shrink-0 text-muted" />
    <span class="min-w-0 flex-1 truncate">{{ diffPage.label }}</span>
    <DiffTotals />
    <PanelMark />
  </button>
</template>
