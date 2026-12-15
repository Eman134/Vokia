<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { currentLocale } from '../../i18n'
import { TOOLBAR_BUTTON_CLASSES } from '../../ui/handDrawn'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiHandDivider from '../../ui/UiHandDivider.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { useNavigation } from '../../shell/useNavigation'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useProjects } from '../projects/useProjects'
import { useRoster } from '../team/useRoster'
import { fileBasename } from '../workspaceTree/filePresentation'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { effectivePlanState } from './cardAction'
import TaskCard from './TaskCard.vue'
import BatchTriageBar from './BatchTriageBar.vue'
import SprintManagerModal from './SprintManagerModal.vue'
import ArchivedItemsModal from './ArchivedItemsModal.vue'
import {
  DEFAULT_INTERACTION_FILTER,
  DEFAULT_TIME_FILTER,
  effectiveLastActivityAt,
  INTERACTION_FILTER_OPTIONS,
  matchesInteractionFilter,
  matchesSprintFilter,
  matchesTimeFilter,
  SPRINT_ALL_FILTER,
  SPRINT_NONE_FILTER,
  TIME_FILTER_OPTIONS,
  type InteractionFilter,
  type TimeFilter,
} from './backlogFilters'
import {
  applySelectionClick,
  createEmptySelection,
  reconcileSelection,
} from './batchSelection'
import { colorVar } from './backlogLabels'
import {
  ALL_FEATURES_LABEL,
  ALL_FEATURES_VALUE,
  COLUMN_META,
  DONE_COLLAPSE_LABEL,
  DONE_EXPAND_LABEL,
  DONE_SHOW_ALL_LABEL,
  DONE_SHOW_LESS_LABEL,
  EMPTY_BOARD_TEXT,
  EMPTY_BOARD_TITLE,
  EMPTY_COLUMN_TEXT,
  LOAD_ERROR_PREFIX,
  NEW_REQUEST_LABEL,
  SPRINT_ALL_LABEL,
  SPRINT_NONE_LABEL,
  SPRINTS_BUTTON_LABEL,
} from './tasksPageCopy'
import {
  DONE_RECENT_LIMIT,
  groupDoneItems,
  readDoneCollapsed,
  writeDoneCollapsed,
} from './doneGrouping'
import {
  COLUMN_LABEL,
  DEFAULT_COLUMN,
  isUnassigned,
  READY_COLUMN,
  type TaskCardAction,
  type BacklogColumn,
  type BacklogItem,
  type BacklogState,
  type KanbanStage,
} from './backlogTypes'
import { useFeed } from '../team/useFeed'
import { useBacklog } from './useBacklog'
import { PLAN_TAB_BY_ACTION, useItemPlan } from './useItemPlan'
import { useRunItem } from './useRunItem'
import { useTriage } from './useTriage'
import { useShortcuts } from '../../ui/useShortcuts'

// Do md para cima a página não rola: cada coluna rola sozinha, e o cabeçalho e o "Novo pedido" ficam à vista.
// A folga da barra de ação sai da página e vai para o fim de cada coluna.
const PAGE_CLASSES = `@container flex min-h-0 min-w-0 flex-1 flex-col gap-2.5 overflow-y-auto @[40rem]:gap-3 @[40rem]:overflow-hidden ${PAGE_INSET_CLASSES} @[40rem]:pb-0`
const FILTER_ROW_CLASSES = 'flex flex-wrap items-center justify-between gap-2'
const SEARCH_INPUT_CLASSES =
  'h-8 w-full min-w-0 flex-1 rounded-md border border-line bg-surface px-2.5 text-caption text-ink placeholder:text-muted focus:border-ink focus:outline-none sm:max-w-xs'
const FILTER_SELECT_CLASSES =
  'h-8 cursor-pointer rounded-md border border-line bg-surface px-2 text-caption text-ink focus:border-ink focus:outline-none'
const COLUMN_HEADER_CLASSES = 'sticky top-0 z-10 flex min-w-0 items-center justify-between gap-1 bg-bg pb-1'
const COLUMN_TITLE_CLASSES = 'relative flex min-w-0 max-w-full items-baseline gap-1.5 pb-1 text-[clamp(0.8125rem,1.05vw,1.0625rem)] font-semibold text-ink'
const COLUMN_COUNT_CLASSES = 'shrink-0 text-tiny @[56rem]:text-caption text-muted'
const COLUMN_UNDERLINE_CLASSES = 'pointer-events-none absolute inset-x-0 bottom-0 h-1.5'
const EMPTY_COLUMN_CLASSES = 'font-hand text-annotation text-faint'
const GRID_SCROLL_CLASSES = 'min-w-0 @[40rem]:min-h-0 @[40rem]:flex-1 @[40rem]:overflow-x-auto @[64rem]:overflow-x-visible'
const GRID_BASE_CLASSES = 'grid min-w-0 grid-cols-1 items-start gap-2.5 @[64rem]:gap-3 @[40rem]:h-full @[40rem]:items-stretch'
const GRID_EXPANDED_CLASSES = `${GRID_BASE_CLASSES} @[40rem]:grid-cols-[repeat(5,minmax(12.5rem,1fr))] @[64rem]:grid-cols-5`
const GRID_COLLAPSED_CLASSES =
  `${GRID_BASE_CLASSES} @[40rem]:grid-cols-[repeat(4,minmax(12.5rem,1fr))_2.75rem] @[64rem]:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,1fr)_minmax(0,1fr)_2.75rem]`
const DONE_COLUMN: BacklogColumn = 'Done'
const COLUMN_CLASSES = 'relative flex min-w-0 flex-col gap-1.5 @[64rem]:gap-2.5 @[40rem]:min-h-0 @[40rem]:overflow-y-auto @[40rem]:pb-bar-clearance @[40rem]:px-1'
const BOARD_AREA_CLASSES = 'relative flex min-h-0 flex-1 flex-col'
const EMPTY_BOARD_CLASSES = 'pointer-events-none absolute inset-0 flex items-center justify-center px-4 pb-14'

const STAGE_COLUMN: Record<KanbanStage, BacklogColumn> = {
  ready: 'Ready',
  progress: 'In progress',
  review: 'In review',
  done: 'Done',
}

const { t, locale } = useI18n()

const backlog = useBacklog()
const itemPlan = useItemPlan()
const runItem = useRunItem()
const triage = useTriage()
const navigation = useNavigation()
const projectsStore = useProjects()
const roster = useRoster()
const workspaceTree = useWorkspaceTree()
const boardFileDragOver = ref(false)

const emptyBoardSuggestions = computed(() => [
  {
    id: 'feature',
    icon: 'M2.5 3.5h11v9h-11z M5.5 7h5 M8 4.5v5',
    title: t('backlog.emptySuggestions.featureTitle'),
    summary: t('backlog.emptySuggestions.featureSummary'),
    draftTitle: t('backlog.emptySuggestions.featureDraftTitle'),
    draftDescription: t('backlog.emptySuggestions.featureDraftDesc'),
  },
  {
    id: 'bug',
    icon: 'M8 2.5v11 M4.5 5.5h7 M3.5 9h9 M5 4.2l1.5 1.3 M11 4.2l-1.5 1.3',
    title: t('backlog.emptySuggestions.bugTitle'),
    summary: t('backlog.emptySuggestions.bugSummary'),
    draftTitle: t('backlog.emptySuggestions.bugDraftTitle'),
    draftDescription: t('backlog.emptySuggestions.bugDraftDesc'),
  },
  {
    id: 'refactor',
    icon: 'M5.5 4.5 2.5 8l3 3.5 M10.5 4.5 13.5 8l-3 3.5 M8.8 3.5 7.2 12.5',
    title: t('backlog.emptySuggestions.refactorTitle'),
    summary: t('backlog.emptySuggestions.refactorSummary'),
    draftTitle: t('backlog.emptySuggestions.refactorDraftTitle'),
    draftDescription: t('backlog.emptySuggestions.refactorDraftDesc'),
  },
  {
    id: 'analyze',
    icon: 'M7 12a5 5 0 1 1 0-10 5 5 0 0 1 0 10z M10.6 10.6 14 14',
    title: t('backlog.emptySuggestions.analyzeTitle'),
    summary: t('backlog.emptySuggestions.analyzeSummary'),
    draftTitle: t('backlog.emptySuggestions.analyzeDraftTitle'),
    draftDescription: t('backlog.emptySuggestions.analyzeDraftDesc'),
  },
])

function onBoardFileDragOver(event: DragEvent): void {
  if (!event.dataTransfer?.types.includes('application/x-vokia-file')) return
  event.dataTransfer.dropEffect = 'copy'
  boardFileDragOver.value = true
}

function onBoardFileDragLeave(event: DragEvent): void {
  const current = event.currentTarget as HTMLElement | null
  const related = event.relatedTarget as Node | null
  if (current && related && current.contains(related)) return
  boardFileDragOver.value = false
}

function onBoardFileDrop(event: DragEvent): void {
  boardFileDragOver.value = false
  workspaceTree.setDraggingFile(null)
  const raw = event.dataTransfer?.getData('application/x-vokia-file')
  if (!raw) return
  try {
    const parsed = JSON.parse(raw) as { relativePath?: string }
    const rel = parsed.relativePath
    if (!rel) return
    backlog.startRequest({
      title: fileBasename(rel),
      description: `Arquivo relacionado: \`${rel}\``,
    })
  } catch {
    // Ignora payload inválido.
  }
}
const feed = useFeed()
const projectName = computed(() => projectsStore.selected?.name ?? '')

function tryOpenPendingCard(): void {
  const cardId = navigation.pendingCardId
  if (!cardId || backlog.loading) return
  if (!backlog.items.some((item) => item.id === cardId)) return
  navigation.takePendingCardId()
  onOpenCard(cardId)
}

watch([() => navigation.pendingCardId, () => backlog.items, () => backlog.loading], tryOpenPendingCard, {
  immediate: true,
})

function columnOf(item: BacklogItem): BacklogColumn {
  return item.column ?? (item.stage ? STAGE_COLUMN[item.stage] : DEFAULT_COLUMN)
}

type ColumnSortKey =
  | 'default'
  | 'title-asc'
  | 'title-desc'
  | 'id-asc'
  | 'id-desc'
  | 'priority'
  | 'progress'
  | 'activity-desc'
  | 'interactions-desc'

const SORT_OPTIONS = computed<{ value: ColumnSortKey; label: string }[]>(() => [
  { value: 'default', label: t('backlog.page.sortDefault') },
  { value: 'id-desc', label: t('backlog.page.sortIdDesc') },
  { value: 'activity-desc', label: t('backlog.page.sortActivityDesc') },
  { value: 'interactions-desc', label: t('backlog.page.sortInteractionsDesc') },
  { value: 'id-asc', label: t('backlog.page.sortIdAsc') },
  { value: 'title-asc', label: t('backlog.page.sortTitleAsc') },
  { value: 'title-desc', label: t('backlog.page.sortTitleDesc') },
  { value: 'priority', label: t('backlog.page.sortPriority') },
  { value: 'progress', label: t('backlog.page.sortProgress') },
])

const ALL_FILTER_VALUE = '__all__'
const UNASSIGNED_FILTER_VALUE = '__unassigned__'

const dismissedError = ref(false)
const filtersOpen = ref(false)
const sprintManagerOpen = ref(false)
const archivedModalOpen = ref(false)
const openSortColumn = ref<BacklogColumn | null>(null)

function onSortMenuPointerDown(e: PointerEvent): void {
  if (openSortColumn.value === null) return
  if (e.target instanceof Element && e.target.closest('[data-sort-menu]')) return
  openSortColumn.value = null
}

function onWindowKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape') return
  if (shortcutsHelpOpen.value) {
    shortcutsHelpOpen.value = false
    return
  }
  if (draggingId.value !== null) {
    clearDragState()
    return
  }
  if (openSortColumn.value !== null) {
    openSortColumn.value = null
    return
  }
  if (filtersOpen.value) {
    filtersOpen.value = false
    return
  }
  if (selection.value.selected.size > 0 && backlog.openId === null && itemPlan.dialogItemId === null) {
    batchBarRef.value?.restoreFocusIfInside()
    clearSelection()
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onSortMenuPointerDown)
  window.addEventListener('keydown', onWindowKeydown)
})
onUnmounted(() => {
  window.removeEventListener('pointerdown', onSortMenuPointerDown)
  window.removeEventListener('keydown', onWindowKeydown)
})
const searchInputRef = ref<HTMLInputElement | null>(null)
const shortcutsHelpOpen = ref(false)
const focusedCardId = ref<string | null>(null)

function visibleCardIds(): string[] {
  return visibleItems.value.map((item) => item.id)
}

function moveFocusedCard(delta: -1 | 1): void {
  const ids = visibleCardIds()
  if (ids.length === 0) return
  const currentIdx = focusedCardId.value ? ids.indexOf(focusedCardId.value) : -1
  const nextIdx =
    currentIdx === -1
      ? delta > 0
        ? 0
        : ids.length - 1
      : (currentIdx + delta + ids.length) % ids.length
  focusedCardId.value = ids[nextIdx]
}

useShortcuts(
  {
    n: () => backlog.startRequest(),
    '/': () => searchInputRef.value?.focus(),
    j: () => moveFocusedCard(1),
    k: () => moveFocusedCard(-1),
    Enter: () => {
      if (focusedCardId.value) backlog.open(focusedCardId.value)
    },
    '?': () => {
      shortcutsHelpOpen.value = !shortcutsHelpOpen.value
    },
  },
  {
    enabled: () => backlog.openId === null && itemPlan.dialogItemId === null,
  },
)

const searchQuery = ref('')
const featureFilter = ref<string>(ALL_FEATURES_VALUE)
const ownerFilter = ref<string>(ALL_FILTER_VALUE)
const tagFilter = ref<string>(ALL_FILTER_VALUE)
const typeFilter = ref<string>(ALL_FILTER_VALUE)
const sprintFilter = ref<string>(SPRINT_ALL_FILTER)
const timeFilter = ref<TimeFilter>(DEFAULT_TIME_FILTER)
const interactionFilter = ref<InteractionFilter>(DEFAULT_INTERACTION_FILTER)

const activeFilterCount = computed(() => {
  let n = 0
  if (featureFilter.value !== ALL_FEATURES_VALUE) n += 1
  if (ownerFilter.value !== ALL_FILTER_VALUE) n += 1
  if (tagFilter.value !== ALL_FILTER_VALUE) n += 1
  if (typeFilter.value !== ALL_FILTER_VALUE) n += 1
  if (sprintFilter.value !== SPRINT_ALL_FILTER) n += 1
  if (timeFilter.value !== DEFAULT_TIME_FILTER) n += 1
  if (interactionFilter.value !== DEFAULT_INTERACTION_FILTER) n += 1
  return n
})
const columnSort = ref<Record<BacklogColumn, ColumnSortKey>>({
  Backlog: 'default',
  Ready: 'default',
  'In progress': 'default',
  'In review': 'default',
  Done: 'default',
})

const featureOptions = computed(() => [
  { label: ALL_FEATURES_LABEL, value: ALL_FEATURES_VALUE },
  ...[...new Set(backlog.items.map((item) => item.feature).filter((feature): feature is string => Boolean(feature)))]
    .sort((a, b) => a.localeCompare(b, currentLocale()))
    .map((feature) => ({ label: feature, value: feature })),
])

const ownerOptions = computed(() => {
  const seen = new Map<string, string>()
  for (const item of backlog.items) {
    if (!item.parent && !isUnassigned(item) && !seen.has(item.who)) {
      seen.set(item.who, roster.profileOf(item.who)?.name ?? item.who)
    }
  }
  return [...seen.entries()]
    .sort((a, b) => a[1].localeCompare(b[1], currentLocale()))
    .map(([value, label]) => ({ value, label }))
})

const tagOptions = computed(() =>
  [...new Set(backlog.items.filter((item) => !item.parent).flatMap((item) => item.tags))].sort((a, b) =>
    a.localeCompare(b, currentLocale()),
  ),
)

const hasActiveFilters = computed(
  () =>
    searchQuery.value.trim() !== '' ||
    featureFilter.value !== ALL_FEATURES_VALUE ||
    ownerFilter.value !== ALL_FILTER_VALUE ||
    tagFilter.value !== ALL_FILTER_VALUE ||
    typeFilter.value !== ALL_FILTER_VALUE ||
    sprintFilter.value !== SPRINT_ALL_FILTER ||
    timeFilter.value !== DEFAULT_TIME_FILTER ||
    interactionFilter.value !== DEFAULT_INTERACTION_FILTER,
)

function clearFilters(): void {
  searchQuery.value = ''
  featureFilter.value = ALL_FEATURES_VALUE
  ownerFilter.value = ALL_FILTER_VALUE
  tagFilter.value = ALL_FILTER_VALUE
  typeFilter.value = ALL_FILTER_VALUE
  sprintFilter.value = SPRINT_ALL_FILTER
  timeFilter.value = DEFAULT_TIME_FILTER
  interactionFilter.value = DEFAULT_INTERACTION_FILTER
}

const doneCollapsed = ref(
  projectsStore.selected?.id !== undefined ? readDoneCollapsed(projectsStore.selected.id) : false,
)
const doneOlderOpen = ref(false)
const doneShowAll = ref(false)

function toggleDoneCollapsed(): void {
  doneCollapsed.value = !doneCollapsed.value
  const projectId = projectsStore.selected?.id
  if (projectId !== undefined) {
    writeDoneCollapsed(projectId, doneCollapsed.value)
  }
}

function toggleDoneShowAll(): void {
  doneShowAll.value = !doneShowAll.value
}

watch(
  () => projectsStore.selected?.id,
  (projectId) => {
    clearFilters()
    sprintManagerOpen.value = false
    archivedModalOpen.value = false
    doneCollapsed.value = projectId !== undefined ? readDoneCollapsed(projectId) : false
    doneOlderOpen.value = false
    doneShowAll.value = false
  },
)

const summarySprint = computed(() => {
  if (sprintFilter.value !== SPRINT_ALL_FILTER && sprintFilter.value !== SPRINT_NONE_FILTER) {
    return backlog.sprintById(sprintFilter.value) ?? null
  }
  return backlog.activeSprint
})

const summarySprintPercent = computed(() => {
  const sprint = summarySprint.value
  if (!sprint || sprint.totalItems <= 0) return 0
  return Math.round((sprint.doneItems / sprint.totalItems) * 100)
})

const topLevelItems = computed(() => backlog.items.filter((item) => !item.parent))

const visibleItems = computed(() => {
  const query = searchQuery.value.trim().toLowerCase()
  const activeSprint = backlog.activeSprint
  return topLevelItems.value.filter((item) => {
    if (featureFilter.value !== ALL_FEATURES_VALUE && item.feature !== featureFilter.value) return false
    if (ownerFilter.value === UNASSIGNED_FILTER_VALUE && !isUnassigned(item)) return false
    if (ownerFilter.value !== ALL_FILTER_VALUE && ownerFilter.value !== UNASSIGNED_FILTER_VALUE && item.who !== ownerFilter.value) return false
    if (tagFilter.value !== ALL_FILTER_VALUE && !item.tags.includes(tagFilter.value)) return false
    if (typeFilter.value !== ALL_FILTER_VALUE && item.type !== typeFilter.value) return false
    if (!matchesSprintFilter(item, sprintFilter.value)) return false
    if (!matchesTimeFilter(item, timeFilter.value, activeSprint)) return false
    if (!matchesInteractionFilter(item, interactionFilter.value)) return false
    if (!query) return true
    const ownerName = isUnassigned(item) ? '' : (roster.profileOf(item.who)?.name ?? item.who)
    return (
      item.id.toLowerCase().includes(query) ||
      (item.publicId?.toLowerCase().includes(query) ?? false) ||
      item.title.toLowerCase().includes(query) ||
      (item.feature?.toLowerCase().includes(query) ?? false) ||
      ownerName.toLowerCase().includes(query) ||
      item.tags.some((tag) => tag.toLowerCase().includes(query))
    )
  })
})

function priorityRank(priority: string | undefined): number {
  const p = priority?.trim().toLowerCase() ?? ''
  if (p === 'alta' || p === 'high' || p === 'p0' || p === 'p1') return 0
  if (p === 'media' || p === 'média' || p === 'medium' || p === 'p2') return 1
  if (p === 'baixa' || p === 'low' || p === 'p3') return 2
  return 3
}

function progressRatio(item: BacklogItem): number {
  if (!item.children || item.children.total === 0) return -1
  return item.children.done / item.children.total
}

function sortCards(cards: BacklogItem[], key: ColumnSortKey): BacklogItem[] {
  if (key === 'default') return cards
  const copy = [...cards]
  copy.sort((a, b) => {
    const aId = a.publicId ?? a.id
    const bId = b.publicId ?? b.id
    if (key === 'title-asc') return a.title.localeCompare(b.title, locale.value)
    if (key === 'title-desc') return b.title.localeCompare(a.title, locale.value)
    if (key === 'id-asc') return aId.localeCompare(bId, locale.value, { numeric: true })
    if (key === 'id-desc') return bId.localeCompare(aId, locale.value, { numeric: true })
    if (key === 'priority') return priorityRank(a.priority) - priorityRank(b.priority)
    if (key === 'progress') return progressRatio(b) - progressRatio(a)
    if (key === 'activity-desc') return (effectiveLastActivityAt(b) ?? 0) - (effectiveLastActivityAt(a) ?? 0)
    if (key === 'interactions-desc') return (b.interactionCount ?? 0) - (a.interactionCount ?? 0)
    return 0
  })
  return copy
}

const isEmptyBoard = computed(() => !backlog.loading && !backlog.loadError && backlog.items.length === 0 && projectName.value !== '')
watch(featureOptions, (options) => {
  if (!options.some((option) => option.value === featureFilter.value)) featureFilter.value = ALL_FEATURES_VALUE
})

function onCardAction(itemId: string, action: TaskCardAction): void {
  if (backlog.openId !== null) return
  if (action === 'iniciar') {
    void runItem.run(itemId)
    return
  }
  if (action === 'revisar') {
    backlog.open(itemId)
    return
  }
  itemPlan.openDialog(itemId, PLAN_TAB_BY_ACTION[action])
}

function onOpenCard(itemId: string): void {
  itemPlan.closeDialog()
  backlog.open(itemId)
}

const columns = computed(() =>
  COLUMN_META.map((column) => ({
    ...column,
    cards: sortCards(
      visibleItems.value.filter((item) => columnOf(item) === column.name),
      columnSort.value[column.name],
    ),
  })),
)

const doneGrouping = computed(() => {
  const doneCards = columns.value.find((column) => column.name === DONE_COLUMN)?.cards ?? []
  const grouped = groupDoneItems(doneCards, Date.now(), doneShowAll.value)
  const sortKey = columnSort.value[DONE_COLUMN]
  if (sortKey === 'default') return grouped
  return {
    ...grouped,
    groups: grouped.groups.map((group) => ({
      ...group,
      items: sortCards(group.items, sortKey),
    })),
  }
})

const NON_TRIAGEABLE_STATES: readonly BacklogState[] = ['gerando', 'triagem', 'proposto']
const batchBarRef = ref<InstanceType<typeof BatchTriageBar> | null>(null)
const selection = ref(createEmptySelection())

function canSelectForTriage(item: BacklogItem): boolean {
  return !NON_TRIAGEABLE_STATES.includes(effectivePlanState(itemPlan.stateFor(item), item)) && !triage.isQueued(item.id)
}

const backlogCardIds = computed(
  () =>
    columns.value
      .find((column) => column.name === DEFAULT_COLUMN)
      ?.cards.filter(canSelectForTriage)
      .map((item) => item.id) ?? [],
)

function clearSelection(): void {
  selection.value = createEmptySelection()
}

function onToggleSelect(itemId: string, shiftKey: boolean): void {
  selection.value = applySelectionClick({
    selected: selection.value.selected,
    anchorId: selection.value.anchorId,
    orderedIds: backlogCardIds.value,
    targetId: itemId,
    shiftKey,
  })
}

function onBatchTriage(): void {
  const orderedSelected = backlogCardIds.value.filter((id) => selection.value.selected.has(id))
  if (orderedSelected.length === 0) return
  triage.enqueueBatch(orderedSelected)
  clearSelection()
  navigation.openTriage(orderedSelected[orderedSelected.length - 1])
}

watch(backlogCardIds, (ids) => {
  selection.value = reconcileSelection(selection.value, ids)
})

watch(
  () => projectsStore.selected?.id,
  () => {
    dismissedError.value = false
    clearSelection()
    clearDragState()
  },
)

const DRAG_THRESHOLD_PX = 6
const draggingId = ref<string | null>(null)
const dragOverColumn = ref<BacklogColumn | null>(null)
const dragOverIndex = ref<number | null>(null)
const dragPos = ref({ x: 0, y: 0 })
const dragCardSize = ref({ width: 260, height: 80, offsetX: 40, offsetY: 20 })
let pendingDrag: {
  item: BacklogItem
  startX: number
  startY: number
  rect: DOMRect
} | null = null
let suppressNextClick = false

const draggingItem = computed(() =>
  draggingId.value ? backlog.items.find((item) => item.id === draggingId.value) ?? null : null,
)

function setBodyDragCursor(active: boolean): void {
  document.body.style.cursor = active ? 'grabbing' : ''
  document.body.style.userSelect = active ? 'none' : ''
}

function clearDragState(): void {
  pendingDrag = null
  draggingId.value = null
  dragOverColumn.value = null
  dragOverIndex.value = null
  setBodyDragCursor(false)
  window.removeEventListener('pointermove', onWindowPointerMove)
  window.removeEventListener('pointerup', onWindowPointerUp)
  window.removeEventListener('pointercancel', onWindowPointerUp)
}

onUnmounted(() => {
  clearDragState()
})

function canDropOnColumn(item: BacklogItem, target: BacklogColumn): { allowed: boolean; reason?: string } {
  const source = columnOf(item)
  if (source === target) return { allowed: true }
  if (item.error) return { allowed: false, reason: t('backlog.page.errorCardLocked') }
  return { allowed: true }
}

function columnDropAllowed(column: BacklogColumn): boolean {
  if (!draggingItem.value) return false
  return canDropOnColumn(draggingItem.value, column).allowed
}

function onCardPointerDown(event: PointerEvent, item: BacklogItem): void {
  if (event.button !== 0 || item.error) return
  const target = event.target as HTMLElement | null
  if (target?.closest('button, input, select, textarea, a, [role="checkbox"]')) return
  const cardEl = event.currentTarget as HTMLElement | null
  if (!cardEl) return
  pendingDrag = {
    item,
    startX: event.clientX,
    startY: event.clientY,
    rect: cardEl.getBoundingClientRect(),
  }
  window.addEventListener('pointermove', onWindowPointerMove)
  window.addEventListener('pointerup', onWindowPointerUp)
  window.addEventListener('pointercancel', onWindowPointerUp)
}

function hitTestDropTarget(clientX: number, clientY: number): { column: BacklogColumn; index: number } | null {
  const cols = document.querySelectorAll<HTMLElement>('[data-drop-column]')
  let matchedCol: HTMLElement | null = null
  for (const col of cols) {
    const rect = col.getBoundingClientRect()
    if (clientX >= rect.left && clientX <= rect.right && clientY >= rect.top && clientY <= rect.bottom) {
      matchedCol = col
      break
    }
  }
  if (!matchedCol) return null
  const colName = matchedCol.dataset.dropColumn as BacklogColumn | undefined
  if (!colName) return null

  const cards = [...matchedCol.querySelectorAll<HTMLElement>('[data-card-id]')]
    .filter((el) => el.dataset.cardId !== draggingId.value)
  let index = cards.length
  for (let i = 0; i < cards.length; i += 1) {
    const rect = cards[i]!.getBoundingClientRect()
    if (clientY < rect.top + rect.height / 2) {
      index = i
      break
    }
  }
  return { column: colName, index }
}

function onWindowPointerMove(event: PointerEvent): void {
  if (pendingDrag && draggingId.value === null) {
    const dist = Math.hypot(event.clientX - pendingDrag.startX, event.clientY - pendingDrag.startY)
    if (dist < DRAG_THRESHOLD_PX) return
    draggingId.value = pendingDrag.item.id
    dragCardSize.value = {
      width: pendingDrag.rect.width,
      height: pendingDrag.rect.height,
      offsetX: event.clientX - pendingDrag.rect.left,
      offsetY: event.clientY - pendingDrag.rect.top,
    }
    suppressNextClick = true
    setBodyDragCursor(true)
  }
  if (draggingId.value === null) return
  dragPos.value = { x: event.clientX, y: event.clientY }
  const hit = hitTestDropTarget(event.clientX, event.clientY)
  dragOverColumn.value = hit?.column ?? null
  dragOverIndex.value = hit?.index ?? null
}

function onWindowPointerUp(): void {
  const item = draggingItem.value
  const targetColumn = dragOverColumn.value
  const targetIndex = dragOverIndex.value
  clearDragState()
  if (suppressNextClick) {
    requestAnimationFrame(() => {
      suppressNextClick = false
    })
  }
  if (!item) return
  if (!targetColumn) return
  void applyDrop(item, targetColumn, targetIndex)
}

function onOpenCardSafe(itemId: string): void {
  if (suppressNextClick) return
  onOpenCard(itemId)
}

function showDropGhostAt(column: BacklogColumn, slotIndex: number): boolean {
  if (!draggingItem.value || dragOverColumn.value !== column || dragOverIndex.value !== slotIndex) {
    return false
  }
  if (!columnDropAllowed(column)) return false
  // Na mesma coluna, se não mudou de posição em relação ao card original, ainda mostra o fantasma na área de drop apenas quando o card saiu da vaga ou em outra coluna.
  return true
}

function cardsForRender(column: BacklogColumn, cards: BacklogItem[]): BacklogItem[] {
  if (dragOverColumn.value !== column || draggingId.value === null) return cards
  return cards.filter((c) => c.id !== draggingId.value)
}

async function applyDrop(item: BacklogItem, targetColumn: BacklogColumn, targetIndex: number | null): Promise<void> {
  const sourceColumn = columnOf(item)
  if (sourceColumn === targetColumn) {
    if (hasActiveFilters.value) {
      feed.notify(t('backlog.page.clearFiltersToReorder'))
      return
    }
    const currentOrder = columns.value.find((c) => c.name === targetColumn)?.cards.map((c) => c.id) ?? []
    const withoutMoved = currentOrder.filter((id) => id !== item.id)
    const insertAt = targetIndex !== null ? Math.max(0, Math.min(targetIndex, withoutMoved.length)) : withoutMoved.length
    withoutMoved.splice(insertAt, 0, item.id)
    if (withoutMoved.every((id, i) => id === currentOrder[i])) return
    columnSort.value[targetColumn] = 'default'
    backlog.reorderColumn(targetColumn, withoutMoved)
    return
  }

  const check = canDropOnColumn(item, targetColumn)
  if (!check.allowed) {
    if (check.reason) feed.notify(check.reason)
    return
  }

  const state = effectivePlanState(itemPlan.stateFor(item), item)
  if (state === 'triagem' || state === 'gerando') {
    itemPlan.cancel(item.id)
  }

  if (sourceColumn === 'In progress' || runItem.isRunning(item.id)) {
    await runItem.stop(item.id)
    backlog.moveTo(item.id, targetColumn)
    return
  }

  if (targetColumn === 'In progress') {
    if (state === 'proposto') {
      itemPlan.accept(item.id)
    }
    if (runItem.canRun(item.id) && !runItem.hasPendingDecision(item.id)) {
      void runItem.run(item.id)
    } else {
      backlog.moveTo(item.id, targetColumn)
    }
    return
  }

  if (targetColumn === READY_COLUMN) {
    if (state === 'proposto') {
      itemPlan.accept(item.id)
    } else {
      backlog.moveTo(item.id, READY_COLUMN)
    }
    return
  }

  backlog.moveTo(item.id, targetColumn)
}
</script>

<template>
  <section :class="PAGE_CLASSES">
    <div :class="FILTER_ROW_CLASSES">
      <div v-if="topLevelItems.length > 0" class="flex min-w-0 flex-1 flex-wrap items-center gap-2">
        <input
          ref="searchInputRef"
          v-model="searchQuery"
          type="search"
          :class="SEARCH_INPUT_CLASSES"
          :placeholder="t('backlog.page.searchPlaceholder')"
          :aria-label="t('backlog.page.searchAria')"
          data-testid="backlog-search"
        />
        <div class="relative">
          <button
            type="button"
            :class="[TOOLBAR_BUTTON_CLASSES, activeFilterCount > 0 ? 'border-accent/50 bg-accent-soft/40 text-ink' : '']"
            :aria-label="t('backlog.page.filters')"
            :aria-expanded="filtersOpen"
            data-testid="backlog-filters-toggle"
            @click="filtersOpen = !filtersOpen"
          >
            <svg viewBox="0 0 16 16" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M2 3h12l-4.5 5.2v4l-3 1.3V8.2L2 3Z" />
            </svg>
            <span>{{ t('backlog.page.filters') }}</span>
            <span v-if="activeFilterCount > 0" class="rounded-full bg-accent px-1.5 text-tiny font-semibold text-accent-ink">
              {{ activeFilterCount }}
            </span>
          </button>
          <div
            v-if="filtersOpen"
            class="absolute left-0 top-full z-30 mt-1.5 flex w-68 flex-col gap-2 rounded-md border border-line bg-surface p-3 shadow-paper"
          >
            <UiSegmented v-if="featureOptions.length > 1" v-model="featureFilter" :options="featureOptions" label="Feature" wrap />
            <select v-model="ownerFilter" :class="[FILTER_SELECT_CLASSES, 'w-full']" :aria-label="t('backlog.page.filterOwnerAria')" data-testid="filter-owner">
              <option :value="ALL_FILTER_VALUE">{{ t('backlog.page.ownerAll') }}</option>
              <option :value="UNASSIGNED_FILTER_VALUE">{{ t('backlog.page.ownerUnassigned') }}</option>
              <option v-for="owner in ownerOptions" :key="owner.value" :value="owner.value">{{ owner.label }}</option>
            </select>
            <select v-if="tagOptions.length > 0" v-model="tagFilter" :class="[FILTER_SELECT_CLASSES, 'w-full']" :aria-label="t('backlog.page.filterTagAria')" data-testid="filter-tag">
              <option :value="ALL_FILTER_VALUE">{{ t('backlog.page.tagAll') }}</option>
              <option v-for="tag in tagOptions" :key="tag" :value="tag">{{ tag }}</option>
            </select>
            <select v-model="typeFilter" :class="[FILTER_SELECT_CLASSES, 'w-full']" :aria-label="t('backlog.page.filterTypeAria')" data-testid="filter-type">
              <option :value="ALL_FILTER_VALUE">{{ t('backlog.page.typeAll') }}</option>
              <option value="task">{{ t('backlog.page.typeTasks') }}</option>
              <option value="feature">{{ t('backlog.page.typeFeatures') }}</option>
            </select>
            <select v-model="sprintFilter" :class="[FILTER_SELECT_CLASSES, 'w-full']" :aria-label="t('backlog.page.filterSprintAria')" data-testid="filter-sprint">
              <option :value="SPRINT_ALL_FILTER">{{ SPRINT_ALL_LABEL }}</option>
              <option :value="SPRINT_NONE_FILTER">{{ SPRINT_NONE_LABEL }}</option>
              <option v-for="sprint in backlog.sprints" :key="sprint.id" :value="sprint.id">{{ sprint.name }}</option>
            </select>
            <select v-model="timeFilter" :class="[FILTER_SELECT_CLASSES, 'w-full']" :aria-label="t('backlog.page.filterTimeAria')" data-testid="filter-time">
              <option v-for="opt in TIME_FILTER_OPTIONS" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
            </select>
            <select v-model="interactionFilter" :class="[FILTER_SELECT_CLASSES, 'w-full']" :aria-label="t('backlog.page.filterInteractionsAria')" data-testid="filter-interactions">
              <option v-for="opt in INTERACTION_FILTER_OPTIONS" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
            </select>
            <button
              v-if="hasActiveFilters"
              type="button"
              class="h-7 cursor-pointer rounded-md border border-line bg-surface-2 px-2 text-caption text-muted hover:text-ink"
              @click="clearFilters(); filtersOpen = false"
            >
              {{ t('backlog.page.clearFilters') }}
            </button>
          </div>
        </div>
        <button
          v-if="hasActiveFilters"
          type="button"
          class="h-8 cursor-pointer rounded-md border border-line bg-surface-2 px-2.5 text-caption text-muted hover:text-ink"
          @click="clearFilters"
        >
          {{ t('backlog.page.clear') }}
        </button>
        <span v-if="topLevelItems.length > 0" class="text-tiny text-muted tabular-nums">
          {{ t('backlog.page.countOf', { visible: visibleItems.length, total: topLevelItems.length }) }}
        </span>
      </div>

      <div class="ml-auto flex shrink-0 flex-wrap items-center gap-1.5">
        <button
          type="button"
          :disabled="!projectsStore.selected"
          :class="TOOLBAR_BUTTON_CLASSES"
          :title="t('backlog.page.archivedButton')"
          :aria-label="t('backlog.page.archivedButton')"
          data-testid="open-archived-items"
          @click="archivedModalOpen = true"
        >
          <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 text-muted" aria-hidden="true">
            <rect x="1.8" y="2.5" width="12.4" height="3.2" rx="0.8" />
            <path d="M3 5.7v7.1c0 .5.4.9.9.9h8.2c.5 0 .9-.4.9-.9V5.7" />
            <path d="M6.3 8.8h3.4" />
          </svg>
          <span class="@max-[34rem]:hidden">{{ t('backlog.page.archivedButton') }}</span>
        </button>
        <button
          type="button"
          :disabled="!projectsStore.selected"
          :class="TOOLBAR_BUTTON_CLASSES"
          :title="SPRINTS_BUTTON_LABEL"
          :aria-label="SPRINTS_BUTTON_LABEL"
          data-testid="open-sprint-manager"
          @click="sprintManagerOpen = true"
        >
          <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 text-muted" aria-hidden="true">
            <path d="M2.5 5.2 8 2.4l5.5 2.8L8 8Z" />
            <path d="M2.5 8.2 8 11l5.5-2.8" />
            <path d="M2.5 11.2 8 14l5.5-2.8" />
          </svg>
          <span class="@max-[34rem]:hidden">{{ SPRINTS_BUTTON_LABEL }}</span>
        </button>
        <UiCreateButton :disabled="!projectsStore.selected" @press="backlog.startRequest()">
          {{ NEW_REQUEST_LABEL }}
        </UiCreateButton>
      </div>
    </div>

    <div
      v-if="summarySprint"
      class="flex flex-wrap items-center gap-3 rounded-md border border-line bg-surface px-3 py-1.5 text-caption"
      data-testid="sprint-progress-strip"
    >
      <span class="font-semibold text-ink">{{ summarySprint.name }}</span>
      <span v-if="summarySprint.goal" class="hidden truncate text-muted sm:inline">{{ summarySprint.goal }}</span>
      <div class="ml-auto flex items-center gap-2">
        <div class="h-1.5 w-24 overflow-hidden rounded-full bg-surface-2">
          <div class="h-full rounded-full bg-ok transition-[width] duration-150 ease-out motion-reduce:transition-none" :style="{ width: `${summarySprintPercent}%` }" />
        </div>
        <span class="text-tiny text-muted tabular-nums">
          {{ summarySprint.doneItems }}/{{ summarySprint.totalItems }} ({{ summarySprintPercent }}%)
        </span>
      </div>
    </div>

    <UiNotice v-if="backlog.loadError && !dismissedError" :text="LOAD_ERROR_PREFIX + backlog.loadError" @close="dismissedError = true" />
    <div
      v-if="workspaceTree.draggingFilePath !== null || boardFileDragOver"
      data-testid="tasks-file-drop-banner"
      :class="[
        'rounded-md border border-dashed px-3 py-1.5 text-center text-tiny font-medium transition-colors',
        boardFileDragOver
          ? 'border-ink-pen bg-accent-soft/35 text-ink-pen'
          : 'border-accent/50 bg-accent-soft/15 text-muted',
      ]"
    >
      {{ t('backlog.dropFileToCreate') }}
      <span v-if="workspaceTree.draggingFilePath" class="ml-1 font-mono font-semibold text-ink">
        ({{ fileBasename(workspaceTree.draggingFilePath) }})
      </span>
    </div>
    <div
      :class="BOARD_AREA_CLASSES"
      @dragover.prevent="onBoardFileDragOver"
      @dragleave="onBoardFileDragLeave"
      @drop.prevent="onBoardFileDrop"
    >
      <div :class="GRID_SCROLL_CLASSES">
        <div
          :key="projectsStore.selected?.id"
          role="list"
          :aria-label="t('backlog.page.columnsAria')"
          :aria-busy="backlog.loading"
          :class="[doneCollapsed ? GRID_COLLAPSED_CLASSES : GRID_EXPANDED_CLASSES, draggingId !== null && '[&_[data-card-id]]:pointer-events-none']"
        >
          <template v-for="(column, colIndex) in columns" :key="column.name">
            <section
              v-if="column.name === DONE_COLUMN && doneCollapsed"
              role="listitem"
              :aria-label="COLUMN_LABEL[column.name]"
              :data-drop-column="column.name"
              data-testid="done-collapsed-strip"
              :class="[
                'relative flex min-w-0 rounded-md border border-line/60 bg-surface/60 transition-colors @[40rem]:min-h-0 @[40rem]:pb-bar-clearance',
                dragOverColumn === column.name && (columnDropAllowed(column.name) ? 'bg-accent-soft/25 ring-2 ring-accent/40' : 'opacity-65'),
              ]"
            >
              <UiHandDivider
                v-if="colIndex > 0"
                :seed="colIndex * 11 + 3"
                class="absolute inset-y-2 -left-2 hidden h-[calc(100%-1rem)] text-graphite-soft/75 @[40rem]:block"
              />
              <button
                type="button"
                class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2.5 py-2 text-muted transition-colors hover:bg-hover hover:text-ink @[40rem]:flex-col @[40rem]:justify-start @[40rem]:gap-3 @[40rem]:px-1 @[40rem]:py-2.5"
                :aria-label="`${DONE_EXPAND_LABEL} ${COLUMN_LABEL[column.name]}`"
                :title="`${DONE_EXPAND_LABEL} ${COLUMN_LABEL[column.name]}`"
                @click="toggleDoneCollapsed"
              >
                <svg viewBox="0 0 16 16" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M10 3.5 5.5 8 10 12.5" />
                </svg>
                <span class="font-semibold text-small text-ink @[40rem]:[writing-mode:vertical-rl] @[40rem]:rotate-180">
                  {{ COLUMN_LABEL[column.name] }}
                </span>
                <span :class="COLUMN_COUNT_CLASSES">{{ column.cards.length }}</span>
              </button>
            </section>
            <section
              v-else
              role="listitem"
              :aria-label="COLUMN_LABEL[column.name]"
              :data-drop-column="column.name"
              :data-testid="`column-${column.name}`"
              :class="[
                COLUMN_CLASSES,
                'rounded-md transition-colors',
                dragOverColumn === column.name && (columnDropAllowed(column.name) ? 'bg-accent-soft/25 ring-2 ring-accent/40' : 'opacity-65'),
              ]"
            >
              <UiHandDivider
                v-if="colIndex > 0"
                :seed="colIndex * 11 + 3"
                class="absolute inset-y-2 -left-2 hidden h-[calc(100%-1rem)] text-graphite-soft/75 @[40rem]:block"
              />
              <div :class="COLUMN_HEADER_CLASSES">
                <div :class="COLUMN_TITLE_CLASSES">
                  <b class="truncate">{{ COLUMN_LABEL[column.name] }}</b>
                  <span :class="COLUMN_COUNT_CLASSES">{{ column.cards.length }}</span>
                  <UiHandLine :class="COLUMN_UNDERLINE_CLASSES" :style="{ color: colorVar(column.colorToken) }" />
                </div>
                <div class="flex shrink-0 items-center gap-0.5">
                  <div class="relative shrink-0" data-sort-menu>
                    <button
                      type="button"
                      class="relative inline-flex size-6 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink"
                      :class="columnSort[column.name] !== 'default' && 'text-accent'"
                      :title="t('backlog.page.sortColumnTitle', { column: COLUMN_LABEL[column.name], sort: SORT_OPTIONS.find((o) => o.value === columnSort[column.name])?.label ?? t('backlog.page.sortDefault') })"
                      :aria-label="t('backlog.page.sortColumnAria', { column: COLUMN_LABEL[column.name] })"
                      :aria-expanded="openSortColumn === column.name"
                      :data-testid="`sort-${column.name}`"
                      @click="openSortColumn = openSortColumn === column.name ? null : column.name"
                    >
                      <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M5 3v10M5 3 2.8 5.2M5 3l2.2 2.2M11 13V3M11 13l-2.2-2.2M11 13l2.2-2.2" />
                      </svg>
                      <span
                        v-if="columnSort[column.name] !== 'default'"
                        class="absolute right-0.5 top-0.5 size-1.5 rounded-full bg-accent"
                        aria-hidden="true"
                      />
                    </button>
                    <div
                      v-if="openSortColumn === column.name"
                      role="menu"
                      class="absolute right-0 top-full z-30 mt-1 flex min-w-36 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
                    >
                      <button
                        v-for="opt in SORT_OPTIONS"
                        :key="opt.value"
                        type="button"
                        role="menuitem"
                        class="cursor-pointer rounded-sm px-2.5 py-1.5 text-left text-caption transition-colors hover:bg-hover"
                        :class="columnSort[column.name] === opt.value ? 'bg-accent-soft font-semibold text-accent' : 'text-ink'"
                        @click="columnSort[column.name] = opt.value; openSortColumn = null"
                      >
                        {{ opt.label }}
                      </button>
                    </div>
                  </div>
                  <button
                    v-if="column.name === DONE_COLUMN"
                    type="button"
                    class="inline-flex size-6 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink"
                    :aria-label="`${DONE_COLLAPSE_LABEL} ${COLUMN_LABEL[column.name]}`"
                    :title="`${DONE_COLLAPSE_LABEL} ${COLUMN_LABEL[column.name]}`"
                    data-testid="done-collapse-btn"
                    @click="toggleDoneCollapsed"
                  >
                    <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M6 3.5 10.5 8 6 12.5" />
                    </svg>
                  </button>
                </div>
              </div>
              <span v-if="!backlog.loading && !isEmptyBoard && column.cards.length === 0" :class="EMPTY_COLUMN_CLASSES">{{ EMPTY_COLUMN_TEXT }}</span>
              <template v-if="column.name === DONE_COLUMN">
                <template v-for="group in doneGrouping.groups" :key="group.key">
                  <button
                    v-if="group.key === 'older'"
                    type="button"
                    class="mt-1 flex w-full cursor-pointer items-center justify-between gap-1.5 rounded-sm px-1 py-0.5 text-left text-tiny font-semibold uppercase tracking-wide text-muted transition-colors hover:bg-hover hover:text-ink"
                    :aria-expanded="doneOlderOpen"
                    data-testid="done-older-toggle"
                    @click="doneOlderOpen = !doneOlderOpen"
                  >
                    <span>{{ group.label }}</span>
                    <svg
                      viewBox="0 0 16 16"
                      class="size-3 shrink-0 transition-transform"
                      :class="doneOlderOpen && 'rotate-180'"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="1.6"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      aria-hidden="true"
                    >
                      <path d="M4 6l4 4 4-4" />
                    </svg>
                  </button>
                  <div v-else class="px-1 pt-1 text-tiny font-semibold uppercase tracking-wide text-muted">
                    {{ group.label }}
                  </div>
                  <template v-if="group.key !== 'older' || doneOlderOpen">
                    <TaskCard
                      v-for="item in cardsForRender(column.name, group.items)"
                      :key="item.id"
                      :item="item"
                      :column="column.name"
                      :state="effectivePlanState(itemPlan.stateFor(item), item)"
                      :plan-line="itemPlan.lineFor(item)"
                      :proposal="itemPlan.proposalFor(item)"
                      :sprint-name="backlog.sprintById(item.sprintId)?.name"
                      density="compact"
                      :selectable="false"
                      :selected="false"
                      :queued="triage.isQueued(item.id)"
                      :dragging="draggingId === item.id"
                      @pointerdown="onCardPointerDown($event, item)"
                      @open="onOpenCardSafe(item.id)"
                      @action="onCardAction(item.id, $event)"
                    />
                  </template>
                </template>
                <div
                  v-if="dragOverColumn === DONE_COLUMN && columnDropAllowed(DONE_COLUMN)"
                  class="rounded-sm border-2 border-dashed border-accent/60 bg-accent-soft/35 px-2.5 py-2 text-caption text-accent/80 select-none"
                  :style="{ minHeight: `${Math.min(dragCardSize.height, 44)}px` }"
                  aria-hidden="true"
                  data-testid="drop-ghost"
                >
                  <span class="font-mono text-tiny font-bold">{{ draggingItem?.publicId ?? draggingItem?.id }}</span>
                  <p class="truncate font-semibold">{{ draggingItem?.title }}</p>
                </div>
                <button
                  v-if="doneGrouping.totalCount > DONE_RECENT_LIMIT"
                  type="button"
                  data-testid="done-show-all"
                  class="mt-1 self-start cursor-pointer rounded-sm px-1 py-0.5 text-caption font-medium text-accent transition-colors hover:underline"
                  @click="toggleDoneShowAll"
                >
                  {{ doneShowAll ? DONE_SHOW_LESS_LABEL : `${DONE_SHOW_ALL_LABEL} (${doneGrouping.totalCount})` }}
                </button>
              </template>
              <template v-else>
                <template
                  v-for="(item, cardIdx) in cardsForRender(column.name, column.cards)"
                  :key="item.id"
                >
                  <div
                    v-if="showDropGhostAt(column.name, cardIdx)"
                    class="rounded-sm border-2 border-dashed border-accent/60 bg-accent-soft/35 px-2.5 py-2 text-caption text-accent/80 select-none"
                    :style="{ minHeight: `${Math.min(dragCardSize.height, 84)}px` }"
                    aria-hidden="true"
                    data-testid="drop-ghost"
                  >
                    <span class="font-mono text-tiny font-bold">{{ draggingItem?.publicId ?? draggingItem?.id }}</span>
                    <p class="truncate font-semibold">{{ draggingItem?.title }}</p>
                  </div>
                  <TaskCard
                    :item="item"
                    :column="column.name"
                    :state="effectivePlanState(itemPlan.stateFor(item), item)"
                    :plan-line="itemPlan.lineFor(item)"
                    :proposal="itemPlan.proposalFor(item)"
                    :sprint-name="backlog.sprintById(item.sprintId)?.name"
                    :density="column.name === DEFAULT_COLUMN ? 'compact' : 'full'"
                    :selectable="column.name === DEFAULT_COLUMN && canSelectForTriage(item)"
                    :selected="column.name === DEFAULT_COLUMN && selection.selected.has(item.id)"
                    :queued="triage.isQueued(item.id)"
                    :dragging="draggingId === item.id"
                    @pointerdown="onCardPointerDown($event, item)"
                    @open="onOpenCardSafe(item.id)"
                    @action="onCardAction(item.id, $event)"
                    @toggle-select="onToggleSelect(item.id, $event)"
                  />
                </template>
                <div
                  v-if="showDropGhostAt(column.name, cardsForRender(column.name, column.cards).length)"
                  class="rounded-sm border-2 border-dashed border-accent/60 bg-accent-soft/35 px-2.5 py-2 text-caption text-accent/80 select-none"
                  :style="{ minHeight: `${Math.min(dragCardSize.height, 84)}px` }"
                  aria-hidden="true"
                  data-testid="drop-ghost"
                >
                  <span class="font-mono text-tiny font-bold">{{ draggingItem?.publicId ?? draggingItem?.id }}</span>
                  <p class="truncate font-semibold">{{ draggingItem?.title }}</p>
                </div>
              </template>
              <UiSkeleton v-if="backlog.loading" type="card" :count="2" />
            </section>
          </template>
        </div>
      </div>
      <div v-if="isEmptyBoard" :class="EMPTY_BOARD_CLASSES">
        <UiEmpty
          class="pointer-events-auto max-h-full overflow-y-auto py-4"
          :title="EMPTY_BOARD_TITLE"
          :text="EMPTY_BOARD_TEXT"
        >
          <template #mascot>
            <VokiaMascot look="tudo-em-dia" />
          </template>
          <template #action>
            <div
              data-testid="empty-board-flow-guide"
              class="mt-2 flex w-full max-w-[560px] flex-wrap items-center justify-center gap-2 rounded-md border border-line bg-surface/60 px-3 py-2 text-tiny"
            >
              <div class="flex items-center gap-1.5">
                <span class="font-semibold text-ink">{{ t('backlog.flowGuide.requestStep') }}</span>
                <span class="text-muted">{{ t('backlog.flowGuide.requestDesc') }}</span>
              </div>
              <span class="text-faint" aria-hidden="true">→</span>
              <div class="flex items-center gap-1.5">
                <span class="font-semibold text-ink">{{ t('backlog.flowGuide.triageStep') }}</span>
                <span class="text-muted">{{ t('backlog.flowGuide.triageDesc') }}</span>
              </div>
              <span class="text-faint" aria-hidden="true">→</span>
              <div class="flex items-center gap-1.5">
                <span class="font-semibold text-ink">{{ t('backlog.flowGuide.reviewStep') }}</span>
                <span class="text-muted">{{ t('backlog.flowGuide.reviewDesc') }}</span>
              </div>
            </div>
            <div
              data-testid="empty-board-suggestions"
              class="mt-2 grid w-full max-w-[560px] grid-cols-1 gap-2 sm:grid-cols-2"
            >
              <button
                v-for="item in emptyBoardSuggestions"
                :key="item.id"
                type="button"
                :data-testid="`empty-board-suggestion-${item.id}`"
                class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink"
                @click="backlog.startRequest({ title: item.draftTitle, description: item.draftDescription })"
              >
                <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
                  <UiIcon :path="item.icon" :size="14" class="shrink-0 text-muted group-hover:text-ink" />
                  <span>{{ item.title }}</span>
                </span>
                <span class="line-clamp-2 text-tiny text-muted">
                  {{ item.summary }}
                </span>
              </button>
            </div>
          </template>
        </UiEmpty>
      </div>
    </div>
    <BatchTriageBar
      ref="batchBarRef"
      :selected-count="selection.selected.size"
      :queue-count="triage.queue.length"
      :batch-active="triage.isBatchActive"
      @triage="onBatchTriage"
      @clear="clearSelection"
    />
    <Teleport to="body">
      <div
        v-if="draggingItem"
        class="pointer-events-none fixed z-50"
        :style="{
          left: `${dragPos.x - dragCardSize.offsetX}px`,
          top: `${dragPos.y - dragCardSize.offsetY}px`,
          width: `${dragCardSize.width}px`,
        }"
        aria-hidden="true"
      >
        <TaskCard
          :item="draggingItem"
          :column="columnOf(draggingItem)"
          :state="effectivePlanState(itemPlan.stateFor(draggingItem), draggingItem)"
          :plan-line="itemPlan.lineFor(draggingItem)"
          :proposal="itemPlan.proposalFor(draggingItem)"
          :sprint-name="backlog.sprintById(draggingItem.sprintId)?.name"
          :density="columnOf(draggingItem) === DEFAULT_COLUMN || columnOf(draggingItem) === DONE_COLUMN ? 'compact' : 'full'"
          :queued="triage.isQueued(draggingItem.id)"
          floating
        />
      </div>
    </Teleport>
    <SprintManagerModal :open="sprintManagerOpen" @close="sprintManagerOpen = false" />
    <ArchivedItemsModal :open="archivedModalOpen" @close="archivedModalOpen = false" />
    <Teleport to="body">
      <div
        v-if="shortcutsHelpOpen"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4"
        role="dialog"
        aria-modal="true"
        data-testid="board-shortcuts-dialog"
        @click.self="shortcutsHelpOpen = false"
      >
        <div class="w-full max-w-sm rounded-lg border border-line bg-surface p-4 shadow-xl">
          <div class="mb-3 flex items-center justify-between">
            <h3 class="text-body font-semibold text-ink">{{ t('backlog.modal.shortcutsTitle') }}</h3>
            <button
              type="button"
              class="cursor-pointer text-small text-muted hover:text-ink"
              @click="shortcutsHelpOpen = false"
            >
              Esc
            </button>
          </div>
          <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-small">
            <dt><kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">N</kbd></dt>
            <dd class="text-muted">{{ t('backlog.modal.shortcutNew') }}</dd>
            <dt><kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">/</kbd></dt>
            <dd class="text-muted">{{ t('backlog.modal.shortcutSearch') }}</dd>
            <dt><kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">J</kbd> / <kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">K</kbd></dt>
            <dd class="text-muted">{{ t('backlog.modal.shortcutNextPrev') }}</dd>
            <dt><kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">Enter</kbd></dt>
            <dd class="text-muted">{{ t('backlog.modal.shortcutOpen') }}</dd>
            <dt><kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">Ctrl+Shift+K</kbd></dt>
            <dd class="text-muted">{{ t('backlog.modal.shortcutQuickRun') }}</dd>
            <dt><kbd class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny">?</kbd></dt>
            <dd class="text-muted">{{ t('backlog.modal.shortcutHelp') }}</dd>
          </dl>
        </div>
      </div>
    </Teleport>
  </section>
</template>
