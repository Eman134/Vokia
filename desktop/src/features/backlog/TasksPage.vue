<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiNotice from '../../ui/UiNotice.vue'
import { useNavigation } from '../../shell/useNavigation'
import { useProjects } from '../projects/useProjects'
import { fileBasename } from '../workspaceTree/filePresentation'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import ArchivedItemsModal from './ArchivedItemsModal.vue'
import { DEFAULT_COLUMN, type BacklogColumn, type TaskCardAction } from './backlogTypes'
import BatchTriageBar from './BatchTriageBar.vue'
import ImportIssuesDialog from './ImportIssuesDialog.vue'
import MilestoneManagerModal from './milestones/MilestoneManagerModal.vue'
import { COLUMN_META } from './tasksPageCopy'
import BoardColumn from './tasksPage/BoardColumn.vue'
import BoardShortcutsDialog from './tasksPage/BoardShortcutsDialog.vue'
import BoardToolbar from './tasksPage/BoardToolbar.vue'
import { columnOf, DONE_COLUMN } from './tasksPage/boardColumns'
import { applyDrop } from './tasksPage/boardDrop'
import { defaultColumnSort, sortCards } from './tasksPage/columnSort'
import DoneCollapsedStrip from './tasksPage/DoneCollapsedStrip.vue'
import DragPreview from './tasksPage/DragPreview.vue'
import EmptyBoardGuide from './tasksPage/EmptyBoardGuide.vue'
import MilestoneProgressStrip from './tasksPage/MilestoneProgressStrip.vue'
import {
  BOARD_AREA_CLASSES,
  DIVIDER_SEED_OFFSET,
  DIVIDER_SEED_STEP,
  DROP_ALLOWED_CLASSES,
  DROP_REFUSED_CLASSES,
  GRID_COLLAPSED_CLASSES,
  GRID_EXPANDED_CLASSES,
  GRID_SCROLL_CLASSES,
  PAGE_CLASSES,
} from './tasksPage/tasksPageClasses'
import { useBoardFileDrop } from './tasksPage/useBoardFileDrop'
import { useBoardFilters } from './tasksPage/useBoardFilters'
import { useBoardShortcuts } from './tasksPage/useBoardShortcuts'
import { useCardDrag } from './tasksPage/useCardDrag'
import { useDoneColumn } from './tasksPage/useDoneColumn'
import { useEscapeChain } from './tasksPage/useEscapeChain'
import { useTriageSelection } from './tasksPage/useTriageSelection'
import { useBacklog } from './useBacklog'
import { PLAN_TAB_BY_ACTION, useItemPlan } from './useItemPlan'
import { useRunItem } from './useRunItem'
import { useTriage } from './useTriage'

const { t, locale } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const runItem = useRunItem()
const triage = useTriage()
const navigation = useNavigation()
const projects = useProjects()
const workspaceTree = useWorkspaceTree()

const toolbar = ref<InstanceType<typeof BoardToolbar> | null>(null)
const batchBar = ref<InstanceType<typeof BatchTriageBar> | null>(null)
const dismissedError = ref(false)
const sprintManagerOpen = ref(false)
const archivedModalOpen = ref(false)
const importModalOpen = ref(false)
const columnSort = ref(defaultColumnSort())

const filters = useBoardFilters()
const done = useDoneColumn()
const fileDrop = useBoardFileDrop()

const columns = computed(() =>
  COLUMN_META.map((column) => ({
    meta: column,
    cards: sortCards(
      filters.visibleItems.value.filter((item) => columnOf(item) === column.name),
      columnSort.value[column.name],
      locale.value,
    ),
  })),
)
const cardsOf = (name: BacklogColumn) => columns.value.find((column) => column.meta.name === name)?.cards ?? []
const backlogCards = computed(() => cardsOf(DEFAULT_COLUMN))

const selection = useTriageSelection(backlogCards)
const drag = useCardDrag((item, target) =>
  applyDrop(item, target, {
    hasActiveFilters: filters.hasActive.value,
    columnOrder: (name) => cardsOf(name).map((card) => card.id),
    resetSort: (name) => (columnSort.value[name] = 'default'),
  }),
)
const shortcuts = useBoardShortcuts({ visibleItems: filters.visibleItems, focusSearch: () => toolbar.value?.focusSearch() })

useEscapeChain([
  { isOpen: () => shortcuts.helpOpen.value, close: () => (shortcuts.helpOpen.value = false) },
  { isOpen: drag.isActive, close: drag.cancel },
  {
    isOpen: () => selection.selection.value.selected.size > 0 && shortcuts.boardInFront(),
    close: () => {
      batchBar.value?.restoreFocusIfInside()
      selection.clear()
    },
  },
])

const isEmptyBoard = computed(
  () => !backlog.loading && !backlog.loadError && backlog.items.length === 0 && Boolean(projects.selected?.name),
)

function dividerSeed(index: number): number | null {
  return index > 0 ? index * DIVIDER_SEED_STEP + DIVIDER_SEED_OFFSET : null
}

function dropClasses(name: BacklogColumn): string | false {
  if (!drag.isHovering(name)) return false
  return drag.columnAccepts(name) ? DROP_ALLOWED_CLASSES : DROP_REFUSED_CLASSES
}

function openCard(itemId: string): void {
  itemPlan.closeDialog()
  backlog.open(itemId)
}

// O click que encerra um arrasto não abre o card.
function onCardOpen(itemId: string): void {
  if (!drag.consumesClick()) openCard(itemId)
}

function onCardAction(itemId: string, action: TaskCardAction): void {
  if (backlog.openId !== null) return
  if (action === 'iniciar') void runItem.run(itemId)
  else if (action === 'revisar') backlog.open(itemId)
  else itemPlan.openDialog(itemId, PLAN_TAB_BY_ACTION[action])
}

async function assignSelectedMilestone(milestoneId: string | null): Promise<void> {
  const ids = [...selection.selection.value.selected]
  if (ids.length === 0) return
  const ok = await backlog.setItemsSprint(ids, milestoneId)
  if (ok) selection.clear()
}

// Card pedido por outra tela (busca global, notificação) abre assim que o backlog o tiver carregado.
function tryOpenPendingCard(): void {
  const cardId = navigation.pendingCardId
  if (!cardId || backlog.loading || !backlog.items.some((item) => item.id === cardId)) return
  navigation.takePendingCardId()
  openCard(cardId)
}

watch([() => navigation.pendingCardId, () => backlog.items, () => backlog.loading], tryOpenPendingCard, { immediate: true })

watch(
  () => projects.selected?.id,
  () => {
    filters.clear()
    sprintManagerOpen.value = false
    archivedModalOpen.value = false
    importModalOpen.value = false
    dismissedError.value = false
    selection.clear()
    drag.cancel()
  },
)
</script>

<template>
  <section :class="PAGE_CLASSES" data-island-wrap="beside">
    <BoardToolbar ref="toolbar" :filters="filters" @open-archived="archivedModalOpen = true" @open-sprints="sprintManagerOpen = true" @open-import="importModalOpen = true" />
    <MilestoneProgressStrip
      :milestone-filter="filters.sprint.value"
      @update:milestone-filter="filters.sprint.value = $event"
      @open-manager="sprintManagerOpen = true"
    />
    <UiNotice
      v-if="backlog.loadError && !dismissedError"
      :text="t('backlog.loadErrorPrefix') + backlog.loadError"
      @close="dismissedError = true"
    />
    <div
      v-if="workspaceTree.draggingFilePath !== null || fileDrop.over.value"
      data-testid="tasks-file-drop-banner"
      :class="[
        'rounded-md border border-dashed px-3 py-1.5 text-center text-tiny font-medium transition-colors',
        fileDrop.over.value ? 'border-ink-pen bg-accent-soft/35 text-ink-pen' : 'border-accent/50 bg-accent-soft/15 text-muted',
      ]"
    >
      {{ t('backlog.dropFileToCreate') }}
      <span v-if="workspaceTree.draggingFilePath" class="ml-1 font-mono font-semibold text-ink">
        ({{ fileBasename(workspaceTree.draggingFilePath) }})
      </span>
    </div>
    <div
      :class="BOARD_AREA_CLASSES"
      @dragover="fileDrop.onDragOver"
      @dragleave="fileDrop.onDragLeave"
      @drop="fileDrop.onDrop"
    >
      <div :class="GRID_SCROLL_CLASSES">
        <div
          :key="projects.selected?.id"
          role="list"
          data-testid="board-grid"
          data-island-wrap="below"
          :aria-label="t('backlog.page.columnsAria')"
          :aria-busy="backlog.loading"
          :class="[
            done.collapsed.value ? GRID_COLLAPSED_CLASSES : GRID_EXPANDED_CLASSES,
            drag.isActive() && '[&_[data-card-id]]:pointer-events-none',
          ]"
        >
          <template v-for="(column, index) in columns" :key="column.meta.name">
            <DoneCollapsedStrip
              v-if="column.meta.name === DONE_COLUMN && done.collapsed.value"
              :count="column.cards.length"
              :divider-seed="dividerSeed(index)"
              :drop-classes="dropClasses(DONE_COLUMN)"
              @expand="done.toggleCollapsed"
            />
            <BoardColumn
              v-else
              v-model:sort="columnSort[column.meta.name]"
              :column="column.meta"
              :cards="column.cards"
              :divider-seed="dividerSeed(index)"
              :drop-classes="dropClasses(column.meta.name)"
              :loading="backlog.loading"
              :show-empty-hint="!backlog.loading && !isEmptyBoard"
              :drag="drag"
              :selection="selection"
              :done="done"
              @open="onCardOpen"
              @action="onCardAction"
            />
          </template>
        </div>
      </div>
      <EmptyBoardGuide v-if="isEmptyBoard" />
    </div>
    <BatchTriageBar
      ref="batchBar"
      :selected-count="selection.selection.value.selected.size"
      :queue-count="triage.queue.length"
      :batch-active="triage.isBatchActive"
      :milestones="backlog.sprints"
      @triage="selection.triageSelected"
      @assign-milestone="assignSelectedMilestone"
      @clear="selection.clear"
    />
    <DragPreview :drag="drag" />
    <MilestoneManagerModal
      :open="sprintManagerOpen"
      @close="sprintManagerOpen = false"
      @filter-milestone="filters.sprint.value = $event"
    />
    <ArchivedItemsModal :open="archivedModalOpen" @close="archivedModalOpen = false" />
    <ImportIssuesDialog :open="importModalOpen" @close="importModalOpen = false" />
    <BoardShortcutsDialog v-if="shortcuts.helpOpen.value" @close="shortcuts.helpOpen.value = false" />
  </section>
</template>
