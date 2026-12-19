<script setup lang="ts">
import { computed, inject } from 'vue'
import { useI18n } from 'vue-i18n'
import { moveFocusInContainer } from '../../../ui/keyboardNav'
import UiIcon from '../../../ui/UiIcon.vue'
import { fileIconSpec, splitChangedFilePath } from '../filePresentation'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { DELETED_FILE_HIDDEN_ACTIONS, focusedNavPath, isListNavKey, OPEN_TREE_CONTEXT_MENU, STATUS_BADGE, TREE_LIST_CONTAINER } from './treePanelShared'

const ROW_CLASSES =
  'flex h-6.5 w-full cursor-pointer items-center justify-between gap-2 px-3 text-left text-caption transition-colors hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink-pen'

const { t } = useI18n()
const tree = useWorkspaceTree()
const openContextMenu = inject(OPEN_TREE_CONTEXT_MENU)
const container = inject(TREE_LIST_CONTAINER)

const rows = computed(() => {
  const query = tree.filterQuery.trim().toLowerCase()
  const entries = query ? tree.gitEntries.filter((entry) => entry.path.toLowerCase().includes(query)) : tree.gitEntries
  return entries.map((entry) => ({ entry, parts: splitChangedFilePath(entry.path) }))
})

function onKeydown(event: KeyboardEvent): void {
  if (!isListNavKey(event.key)) return
  if (!moveFocusInContainer(container?.value, '[data-changed-nav-item]', event.key, event.currentTarget as HTMLElement, { wrap: false })) return
  event.preventDefault()
  const path = focusedNavPath()
  if (path) void tree.openFromTree(path)
}
</script>

<template>
  <p v-if="rows.length === 0" class="px-3 py-4 text-center text-caption text-muted">{{ t('workspaceTree.emptyChanged') }}</p>
  <button
    v-for="{ entry, parts } in rows"
    v-else
    :key="entry.path"
    type="button"
    role="option"
    :aria-selected="tree.activeFilePath === entry.path"
    data-changed-nav-item
    :data-nav-path="entry.path"
    :class="[ROW_CLASSES, tree.activeFilePath === entry.path ? 'bg-accent-soft text-ink font-medium' : 'text-ink']"
    :title="entry.path"
    :data-testid="`tree-changed-${entry.path}`"
    @click="tree.consumeSuppressedClick() || tree.openFromTree(entry.path)"
    @pointerdown="tree.startFileDrag(entry.path, $event)"
    @keydown="onKeydown"
    @contextmenu.prevent="openContextMenu?.($event, { path: entry.path, isDir: false, hide: entry.status === 'deleted' ? DELETED_FILE_HIDDEN_ACTIONS : undefined })"
  >
    <span class="flex min-w-0 flex-1 items-center gap-1.5" :class="STATUS_BADGE[entry.status].className">
      <UiIcon :path="fileIconSpec(entry.path).path" :size="13" :class="['shrink-0', fileIconSpec(entry.path).colorClass]" />
      <span class="flex min-w-0 flex-1 items-baseline gap-1.5 overflow-hidden">
        <span class="flex min-w-0 max-w-full shrink-0 items-baseline">
          <span class="min-w-0 truncate">{{ parts.stem }}</span>
          <span v-if="parts.ext" class="shrink-0">{{ parts.ext }}</span>
        </span>
        <span v-if="parts.dir" class="min-w-0 truncate text-tiny text-muted">{{ parts.dir }}</span>
      </span>
    </span>
    <span class="shrink-0 font-mono text-tiny font-semibold" :class="STATUS_BADGE[entry.status].className">{{ STATUS_BADGE[entry.status].letter }}</span>
  </button>
</template>
