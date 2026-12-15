<script setup lang="ts">
import { computed, inject, ref, type Ref } from 'vue'
import { focusElement, moveFocusInContainer } from '../../ui/keyboardNav'
import UiIcon from '../../ui/UiIcon.vue'
import { fileIconSpec, splitFileName } from './filePresentation'
import { useWorkspaceTree } from './useWorkspaceTree'
import type { WorkspaceDirEntry, WorkspaceGitFileStatus } from './workspaceTreeApi'

const props = defineProps<{
  entry: WorkspaceDirEntry
  depth: number
  filter: string
}>()

const tree = useWorkspaceTree()
const openTreeContextMenu = inject<
  ((event: MouseEvent, target: { path: string; isDir: boolean }) => void) | undefined
>('openTreeContextMenu', undefined)
const treeListContainer = inject<Ref<HTMLElement | undefined>>('treeListContainer', ref(undefined))

const parentPath = computed<string | null>(() => {
  const idx = props.entry.relativePath.lastIndexOf('/')
  return idx > 0 ? props.entry.relativePath.slice(0, idx) : null
})

const STATUS_BADGE: Record<WorkspaceGitFileStatus, { letter: string; className: string }> = {
  modified: { letter: 'M', className: 'text-warn' },
  added: { letter: 'A', className: 'text-ok' },
  untracked: { letter: 'U', className: 'text-ok' },
  deleted: { letter: 'D', className: 'text-danger' },
  renamed: { letter: 'R', className: 'text-accent' },
}

const ROW_CLASSES =
  'group flex h-6.5 w-full cursor-pointer items-center gap-1.5 rounded-sm pr-2 text-left text-caption transition-colors hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink-pen'

const expanded = computed(() => props.entry.isDir && tree.expandedDirs.has(props.entry.relativePath))
const loading = computed(() => props.entry.isDir && tree.loadingDirs.has(props.entry.relativePath))
const children = computed(() => {
  if (!props.entry.isDir) return []
  const list = tree.childrenByDir[props.entry.relativePath] ?? []
  const query = props.filter.trim().toLowerCase()
  if (!query) return list
  return list.filter(
    (child) => child.isDir || child.name.toLowerCase().includes(query) || child.relativePath.toLowerCase().includes(query),
  )
})

const gitStatus = computed(() =>
  props.entry.isDir ? undefined : tree.gitStatusByPath.get(props.entry.relativePath),
)
const badge = computed(() => (gitStatus.value ? STATUS_BADGE[gitStatus.value] : undefined))
const dirHasChanges = computed(() => props.entry.isDir && tree.changedFolders.has(props.entry.relativePath))
const isSelected = computed(() => !props.entry.isDir && tree.activeFilePath === props.entry.relativePath)
const fileParts = computed(() => splitFileName(props.entry.name))
const iconSpec = computed(() => fileIconSpec(props.entry.name))

function onClick(): void {
  if (tree.consumeSuppressedClick()) return
  if (props.entry.isDir) {
    void tree.toggleDir(props.entry.relativePath)
    return
  }
  void tree.openFromTree(props.entry.relativePath)
}

function onPointerDown(event: PointerEvent): void {
  if (props.entry.isDir) return
  tree.startFileDrag(props.entry.relativePath, event)
}

function onKeydown(event: KeyboardEvent): void {
  const container = treeListContainer.value
  const current = event.currentTarget as HTMLElement | null
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp' || event.key === 'Home' || event.key === 'End') {
    if (moveFocusInContainer(container, '[data-tree-nav-item]', event.key, current, { wrap: false })) {
      event.preventDefault()
    }
    return
  }
  if (event.key === 'ArrowRight') {
    event.preventDefault()
    if (!props.entry.isDir) return
    if (!expanded.value) {
      void tree.toggleDir(props.entry.relativePath)
      return
    }
    if (children.value.length > 0) {
      moveFocusInContainer(container, '[data-tree-nav-item]', 'ArrowDown', current, { wrap: false })
    }
    return
  }
  if (event.key === 'ArrowLeft') {
    event.preventDefault()
    if (props.entry.isDir && expanded.value) {
      void tree.toggleDir(props.entry.relativePath)
      return
    }
    if (parentPath.value && container) {
      const parentEl = container.querySelector<HTMLElement>(
        `[data-tree-nav-item][data-tree-path="${CSS.escape(parentPath.value)}"]`,
      )
      focusElement(parentEl)
    }
  }
}
</script>

<template>
  <div>
    <button
      type="button"
      role="treeitem"
      :aria-expanded="entry.isDir ? expanded : undefined"
      :aria-selected="isSelected"
      :aria-level="depth + 1"
      data-tree-nav-item
      :data-tree-path="entry.relativePath"
      :data-tree-parent="parentPath ?? ''"
      :class="[ROW_CLASSES, isSelected ? 'bg-accent-soft text-ink font-medium' : 'text-ink']"
      :style="{ paddingLeft: `${depth * 12 + 8}px` }"
      :title="entry.relativePath"
      :data-testid="`tree-node-${entry.relativePath}`"
      @click="onClick"
      @pointerdown="onPointerDown"
      @keydown="onKeydown"
      @contextmenu.prevent="openTreeContextMenu?.($event, { path: entry.relativePath, isDir: entry.isDir })"
    >
      <span class="inline-flex size-3.5 shrink-0 items-center justify-center text-muted">
        <svg
          v-if="entry.isDir"
          viewBox="0 0 12 12"
          class="size-3 transition-transform duration-100"
          :class="expanded ? 'rotate-90' : ''"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M4.5 2.5 8 6l-3.5 3.5" />
        </svg>
      </span>

      <svg
        v-if="entry.isDir"
        viewBox="0 0 16 16"
        class="size-3.5 shrink-0 text-muted"
        fill="none"
        stroke="currentColor"
        stroke-width="1.4"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.3 1.5h4.7A1.5 1.5 0 0 1 14 6v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12z" />
      </svg>
      <UiIcon
        v-else
        :path="iconSpec.path"
        :size="14"
        :class="['shrink-0', iconSpec.colorClass]"
      />

      <span
        class="flex min-w-0 flex-1 items-baseline"
        :class="badge ? badge.className : dirHasChanges ? 'text-ink font-medium' : ''"
      >
        <template v-if="entry.isDir">
          <span class="min-w-0 truncate">{{ entry.name }}</span>
        </template>
        <template v-else>
          <span class="min-w-0 truncate">{{ fileParts.stem }}</span>
          <span v-if="fileParts.ext" class="shrink-0">{{ fileParts.ext }}</span>
        </template>
      </span>

      <span v-if="loading" class="size-2 shrink-0 animate-pulse rounded-full bg-muted" aria-hidden="true" />
      <span
        v-else-if="badge"
        class="shrink-0 font-mono text-tiny font-semibold"
        :class="badge.className"
      >
        {{ badge.letter }}
      </span>
      <span
        v-else-if="dirHasChanges"
        class="size-1.5 shrink-0 rounded-full bg-warn"
        aria-hidden="true"
      />
    </button>

    <div v-if="expanded" role="group" class="relative">
      <span
        class="pointer-events-none absolute top-0 bottom-0 w-px bg-line/70"
        :style="{ left: `${depth * 12 + 14}px` }"
        aria-hidden="true"
      />
      <WorkspaceTreeNode
        v-for="child in children"
        :key="child.relativePath"
        :entry="child"
        :depth="depth + 1"
        :filter="filter"
      />
    </div>
  </div>
</template>
