<script setup lang="ts">
import { computed, provide, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import ChangedFilesList from './panel/ChangedFilesList.vue'
import FileDragGhost from './panel/FileDragGhost.vue'
import OpenEditorsList from './panel/OpenEditorsList.vue'
import PanelArtifactMenu from './panel/PanelArtifactMenu.vue'
import TreeContextMenu from './panel/TreeContextMenu.vue'
import TreePanelHeader from './panel/TreePanelHeader.vue'
import { OPEN_ARTIFACT_CONTEXT_MENU, OPEN_TREE_CONTEXT_MENU, TREE_LIST_CONTAINER } from './panel/treePanelShared'
import { usePanelResize } from './panel/usePanelResize'
import { usePopupDismiss } from './panel/usePopupDismiss'
import WorkspaceSearchResults from './panel/WorkspaceSearchResults.vue'
import { AUTO_WIDTH_STYLE } from './store/usePanelLayout'
import { useWorkspaceTree } from './useWorkspaceTree'
import WorkspaceTreeNode from './WorkspaceTreeNode.vue'

const PINNED_CLASSES = 'relative flex h-full min-h-0 max-w-[45vw] shrink-0 flex-col border-l border-line bg-surface max-sm:max-w-[55vw]'
const POPUP_CLASSES = 'fixed right-3 top-14 bottom-16 z-40 flex max-w-[calc(100vw-1.5rem)] flex-col rounded-md border border-line bg-surface shadow-paper'

const { t } = useI18n()
const tree = useWorkspaceTree()
const panel = ref<HTMLElement>()
const treeContainer = ref<HTMLElement>()
const contextMenu = ref<InstanceType<typeof TreeContextMenu>>()
const artifactMenu = ref<InstanceType<typeof PanelArtifactMenu>>()
const { startResize } = usePanelResize()
usePopupDismiss(panel)

provide(TREE_LIST_CONTAINER, treeContainer)
provide(OPEN_TREE_CONTEXT_MENU, (event, target) => void contextMenu.value?.openAt(event, target))
provide(OPEN_ARTIFACT_CONTEXT_MENU, (event, document) => artifactMenu.value?.openAt(event, document))

const widthStyle = computed(() => (tree.width === null ? AUTO_WIDTH_STYLE : { width: `${tree.width}px` }))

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
  <aside v-if="tree.visible" ref="panel" data-testid="workspace-tree-panel" :style="widthStyle" :class="tree.pinned ? PINNED_CLASSES : POPUP_CLASSES">
    <div v-if="tree.pinned" class="absolute top-0 bottom-0 left-0 z-10 w-1 cursor-col-resize hover:bg-accent/40" aria-hidden="true" @pointerdown="startResize" @dblclick="tree.resetWidth" />

    <!-- `w-0 min-w-full`: cabeçalho e trechos de busca não ditam a largura automática. -->
    <TreePanelHeader class="w-0 min-w-full" />

    <div class="border-b border-line px-2 py-1.5">
      <input
        v-model="tree.filterQuery"
        type="search"
        :placeholder="t('workspaceTree.filterPlaceholder')"
        :aria-label="t('workspaceTree.filterPlaceholder')"
        data-testid="workspace-tree-filter"
        class="h-7 w-full rounded-sm border border-line bg-paper px-2 text-caption text-ink placeholder:text-muted focus:border-accent focus:outline-none"
        @keydown="onFilterKeydown"
      />
    </div>

    <OpenEditorsList />

    <div
      ref="treeContainer"
      :role="tree.onlyChanged ? 'listbox' : 'tree'"
      :aria-label="tree.onlyChanged ? t('workspaceTree.onlyChanged') : t('workspaceTree.title')"
      :class="`min-h-0 flex-1 overflow-y-auto py-1.5 ${HIDDEN_SCROLLBAR_CLASSES}`"
    >
      <p v-if="tree.dirError" class="px-3 py-2 text-caption text-danger">{{ tree.dirError }}</p>
      <ChangedFilesList v-else-if="tree.onlyChanged" />
      <div v-else-if="tree.filterQuery.trim().length >= 2" class="w-0 min-w-full">
        <WorkspaceSearchResults :query="tree.filterQuery" />
      </div>
      <template v-else>
        <p v-if="rootEntries.length === 0" class="px-3 py-4 text-center text-caption text-muted">{{ t('workspaceTree.emptyDir') }}</p>
        <WorkspaceTreeNode v-for="entry in rootEntries" v-else :key="entry.relativePath" :entry="entry" :depth="0" :filter="tree.filterQuery" />
      </template>
    </div>

    <TreeContextMenu ref="contextMenu" />
    <PanelArtifactMenu ref="artifactMenu" />
    <FileDragGhost />
  </aside>
</template>
