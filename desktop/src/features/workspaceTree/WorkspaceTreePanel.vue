<script setup lang="ts">
import { computed, provide, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import ChangedFilesList from './panel/ChangedFilesList.vue'
import FileDragGhost from './panel/FileDragGhost.vue'
import OpenEditorsList from './panel/OpenEditorsList.vue'
import PanelArtifactMenu from './panel/PanelArtifactMenu.vue'
import PanelArtifactsList from './panel/PanelArtifactsList.vue'
import TreeContextMenu from './panel/TreeContextMenu.vue'
import TreePanelHeader from './panel/TreePanelHeader.vue'
import { OPEN_ARTIFACT_CONTEXT_MENU, OPEN_TREE_CONTEXT_MENU, TREE_LIST_CONTAINER } from './panel/treePanelShared'
import { usePanelResize } from './panel/usePanelResize'
import { usePopupDismiss } from './panel/usePopupDismiss'
import WorkspaceScopeSelector from './panel/WorkspaceScopeSelector.vue'
import WorkspaceSearchResults from './panel/WorkspaceSearchResults.vue'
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
  <aside v-if="tree.visible && !tree.compact" ref="panel" data-testid="workspace-tree-panel" :style="{ width: `${tree.width}px` }" :class="tree.pinned ? PINNED_CLASSES : POPUP_CLASSES">
    <div v-if="tree.pinned" class="absolute top-0 bottom-0 left-0 z-10 w-1 cursor-col-resize hover:bg-accent/40" aria-hidden="true" @pointerdown="startResize" />

    <TreePanelHeader />

    <div class="flex flex-col gap-1.5 border-b border-line px-2.5 py-2">
      <div role="tablist" :aria-label="t('workspaceTree.panelTitle')" class="grid grid-cols-2 gap-0.5 rounded-md border border-line bg-surface-2 p-0.5">
        <button
          type="button"
          role="tab"
          :aria-selected="tree.panelCategory === 'arquivos'"
          data-testid="panel-switch-files"
          class="h-6.5 cursor-pointer rounded-sm text-caption font-medium transition-colors focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
          :class="tree.panelCategory === 'arquivos' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted hover:text-ink'"
          @click="tree.setPanelCategory('arquivos')"
        >
          {{ t('workspaceTree.filesTab') }}
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="tree.panelCategory === 'artefatos'"
          data-testid="panel-switch-artifacts"
          class="h-6.5 cursor-pointer rounded-sm text-caption font-medium transition-colors focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
          :class="tree.panelCategory === 'artefatos' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted hover:text-ink'"
          @click="tree.setPanelCategory('artefatos')"
        >
          {{ t('workspaceTree.artifactsTab') }}
        </button>
      </div>
      <WorkspaceScopeSelector v-if="tree.panelCategory === 'arquivos'" />
      <input
        v-model="tree.filterQuery"
        type="search"
        :placeholder="tree.panelCategory === 'artefatos' ? t('workspaceTree.filterArtifactsPlaceholder') : t('workspaceTree.filterPlaceholder')"
        :aria-label="tree.panelCategory === 'artefatos' ? t('workspaceTree.filterArtifactsPlaceholder') : t('workspaceTree.filterPlaceholder')"
        data-testid="workspace-tree-filter"
        class="h-7 w-full rounded-sm border border-line bg-paper px-2 text-caption text-ink placeholder:text-muted focus:border-accent focus:outline-none"
        @keydown="onFilterKeydown"
      />
    </div>

    <OpenEditorsList />

    <div
      ref="treeContainer"
      :role="tree.panelCategory === 'artefatos' || tree.onlyChanged ? 'listbox' : 'tree'"
      :aria-label="tree.panelCategory === 'artefatos' ? t('workspaceTree.artifactsTab') : tree.onlyChanged ? t('workspaceTree.onlyChanged') : t('workspaceTree.title')"
      :class="`min-h-0 flex-1 overflow-y-auto py-1.5 ${HIDDEN_SCROLLBAR_CLASSES}`"
    >
      <PanelArtifactsList v-if="tree.panelCategory === 'artefatos'" />
      <p v-else-if="tree.dirError" class="px-3 py-2 text-caption text-danger">{{ tree.dirError }}</p>
      <ChangedFilesList v-else-if="tree.onlyChanged" />
      <WorkspaceSearchResults v-else-if="tree.filterQuery.trim().length >= 2" :query="tree.filterQuery" />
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
