<script setup lang="ts">
import { Search } from 'lucide-vue-next'
import { computed, provide, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import DiffSidebar from '../diff/page/DiffSidebar.vue'
import { usePanelDiff } from '../diff/page/usePanelDiff'
import PanelLauncher from '../sidePanel/PanelLauncher.vue'
import { useSidePanel } from '../sidePanel/useSidePanel'
import FileDragGhost from './panel/FileDragGhost.vue'
import TreeContextMenu from './panel/TreeContextMenu.vue'
import TreePanelHeader from './panel/TreePanelHeader.vue'
import TreePanelModeTabs from './panel/TreePanelModeTabs.vue'
import { OPEN_TREE_CONTEXT_MENU, TREE_LIST_CONTAINER } from './panel/treePanelShared'
import { usePanelResize } from './panel/usePanelResize'
import WorkspaceSearchResults from './panel/WorkspaceSearchResults.vue'
import { AUTO_WIDTH_STYLE } from './store/usePanelLayout'
import { useWorkspaceTree } from './useWorkspaceTree'
import WorkspaceTreeNode from './WorkspaceTreeNode.vue'

const COLUMN_CLASSES = 'relative flex h-full min-h-0 max-w-[45vw] shrink-0 flex-col border-l border-line bg-surface max-sm:max-w-[55vw]'

const { t } = useI18n()
const tree = useWorkspaceTree()
const sidePanel = useSidePanel()
const panelDiff = usePanelDiff()
const treeContainer = ref<HTMLElement>()
const contextMenu = ref<InstanceType<typeof TreeContextMenu>>()
const { startResize } = usePanelResize()

provide(TREE_LIST_CONTAINER, treeContainer)
provide(OPEN_TREE_CONTEXT_MENU, (event, target) => void contextMenu.value?.openAt(event, target))

const widthStyle = computed(() => (tree.width === null ? AUTO_WIDTH_STYLE : { width: `${tree.width}px` }))
const isPanelOptionsMode = computed(() => sidePanel.choosing || !tree.available)
const isChangesMode = computed(() => !isPanelOptionsMode.value && tree.onlyChanged && !tree.dirError && panelDiff.page.tab.value === 'changes')
const isHistoryMode = computed(() => !isPanelOptionsMode.value && tree.onlyChanged && !tree.dirError && panelDiff.page.tab.value === 'history')
const someSelected = computed(
  () => panelDiff.page.changes.selectedForCommit.value.size > 0 && !panelDiff.page.changes.allSelected.value,
)
const rootEntries = computed(() => {
  const list = tree.childrenByDir[''] ?? []
  const query = tree.filterQuery.trim().toLowerCase()
  return query ? list.filter((entry) => entry.isDir || entry.name.toLowerCase().includes(query)) : list
})

function onFilterKeydown(event: KeyboardEvent): void {
  if (event.key !== 'ArrowDown') return
  const selector = tree.onlyChanged ? '[data-changed-nav-item]' : '[data-tree-nav-item]'
  if (moveFocusInContainer(treeContainer.value, selector, 'ArrowDown', null, { wrap: false })) event.preventDefault()
}
</script>

<template>
  <aside v-if="sidePanel.filesShown" data-testid="workspace-tree-panel" :style="widthStyle" :class="COLUMN_CLASSES">
    <div class="absolute top-0 bottom-0 left-0 z-10 w-1 cursor-col-resize hover:bg-accent/40" aria-hidden="true" @pointerdown="startResize" @dblclick="tree.resetWidth" />

    <template v-if="!isPanelOptionsMode">
      <!-- `w-0 min-w-full`: cabeçalho e trechos de busca não ditam a largura automática. -->
      <TreePanelHeader class="w-0 min-w-full" />
      <TreePanelModeTabs class="w-0 min-w-full" />
    </template>
    <header v-else class="flex h-9 w-0 min-w-full shrink-0 items-center justify-between gap-2 bg-paper px-3">
      <p class="truncate text-tiny font-semibold uppercase tracking-wide text-faint">{{ t('sidePanel.choose') }}</p>
      <UiCloseButton class="size-6.5!" data-testid="workspace-tree-close" @press="sidePanel.hideSidebar()" />
    </header>

    <div v-if="!isHistoryMode && !isPanelOptionsMode" class="flex shrink-0 items-center gap-2 border-b border-line px-2 py-1.5">
      <UiTooltip v-if="isChangesMode" :text="t('diffPage.selectAllFiles')">
        <input
          type="checkbox"
          :checked="panelDiff.page.changes.allSelected.value"
          :indeterminate="someSelected"
          :aria-label="t('diffPage.selectAllFiles')"
          data-testid="diff-select-all"
          class="ml-1 size-3.5 shrink-0 cursor-pointer accent-accent"
          @change="panelDiff.page.changes.toggleAll"
        />
      </UiTooltip>
      <div class="relative flex min-w-0 flex-1 items-center">
        <UiIcon :icon="Search" :size="13" class="pointer-events-none absolute left-2 text-muted" />
        <input
          v-model="tree.filterQuery"
          type="search"
          :placeholder="t('workspaceTree.filterShortPlaceholder')"
          :aria-label="t('workspaceTree.filterPlaceholder')"
          data-testid="workspace-tree-filter"
          class="h-7 w-full rounded-sm border border-line bg-paper pl-7 pr-2 text-caption text-ink placeholder:text-muted focus:border-accent focus:outline-none"
          @keydown="onFilterKeydown"
        />
      </div>
    </div>

    <PanelLauncher v-if="isPanelOptionsMode" fixed hide-heading />
    <div v-else-if="tree.onlyChanged && !tree.dirError" ref="treeContainer" class="flex min-h-0 flex-1 flex-col">
      <DiffSidebar
        :page="panelDiff.page"
        flush
        :filter-query="tree.filterQuery"
        enable-file-drag
      />
    </div>
    <div
      v-else
      ref="treeContainer"
      role="tree"
      :aria-label="t('workspaceTree.title')"
      :class="`min-h-0 flex-1 overflow-y-auto py-1.5 ${HIDDEN_SCROLLBAR_CLASSES}`"
    >
      <p v-if="tree.dirError" class="px-3 py-2 text-caption text-danger">{{ tree.dirError }}</p>
      <div v-else-if="tree.filterQuery.trim().length >= 2" class="w-0 min-w-full">
        <WorkspaceSearchResults :query="tree.filterQuery" />
      </div>
      <template v-else>
        <p v-if="rootEntries.length === 0" class="px-3 py-4 text-center text-caption text-muted">{{ t('workspaceTree.emptyDir') }}</p>
        <WorkspaceTreeNode v-for="entry in rootEntries" v-else :key="entry.relativePath" :entry="entry" :depth="0" :filter="tree.filterQuery" />
      </template>
    </div>

    <slot name="footer" />

    <TreeContextMenu ref="contextMenu" />
    <FileDragGhost />
  </aside>
</template>
