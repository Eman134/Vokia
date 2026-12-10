<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { fileIconSpec, splitFileName } from './filePresentation'
import { useWorkspaceTree } from './useWorkspaceTree'
import WorkspaceTreeNode from './WorkspaceTreeNode.vue'
import type { WorkspaceGitFileStatus } from './workspaceTreeApi'

const { t } = useI18n()
const tree = useWorkspaceTree()
const panelRef = ref<HTMLElement>()

const STATUS_BADGE: Record<WorkspaceGitFileStatus, { letter: string; className: string }> = {
  modified: { letter: 'M', className: 'text-warn' },
  added: { letter: 'A', className: 'text-ok' },
  untracked: { letter: 'U', className: 'text-ok' },
  deleted: { letter: 'D', className: 'text-danger' },
  renamed: { letter: 'R', className: 'text-accent' },
}

const ICON_BTN_CLASSES =
  `inline-flex size-6.5 cursor-pointer items-center justify-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`

const rootEntries = computed(() => {
  const list = tree.childrenByDir[''] ?? []
  const query = tree.filterQuery.trim().toLowerCase()
  if (!query) return list
  return list.filter(
    (entry) => entry.isDir || entry.name.toLowerCase().includes(query),
  )
})

const filteredGitEntries = computed(() => {
  const query = tree.filterQuery.trim().toLowerCase()
  if (!query) return tree.gitEntries
  return tree.gitEntries.filter((entry) => entry.path.toLowerCase().includes(query))
})

function startResize(event: PointerEvent): void {
  if (!tree.pinned) return
  event.preventDefault()
  const startX = event.clientX
  const startWidth = tree.width

  function onMove(moveEvent: PointerEvent): void {
    const delta = startX - moveEvent.clientX
    tree.setWidth(startWidth + delta)
  }

  function onUp(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
  }

  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (!tree.visible || tree.pinned || tree.activeFilePath !== null) return
  const target = event.target as Node | null
  if (!target) return
  if (panelRef.value?.contains(target)) return
  tree.closePopup()
}

function onDocumentKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return
  if (!tree.visible || tree.pinned || tree.activeFilePath !== null) return
  tree.closePopup()
}

onMounted(() => {
  document.addEventListener('pointerdown', onDocumentPointerDown)
  document.addEventListener('keydown', onDocumentKeydown)
})

onUnmounted(() => {
  document.removeEventListener('pointerdown', onDocumentPointerDown)
  document.removeEventListener('keydown', onDocumentKeydown)
})
</script>

<template>
  <aside
    v-if="tree.visible"
    ref="panelRef"
    data-testid="workspace-tree-panel"
    :style="{ width: `${tree.width}px` }"
    :class="
      tree.pinned
        ? 'relative flex h-full min-h-0 shrink-0 flex-col border-l border-line bg-surface'
        : 'fixed right-3 top-14 bottom-16 z-40 flex flex-col rounded-md border border-line bg-surface shadow-paper'
    "
  >
    <div
      v-if="tree.pinned"
      class="absolute top-0 bottom-0 left-0 z-10 w-1 cursor-col-resize hover:bg-accent/40"
      aria-hidden="true"
      @pointerdown="startResize"
    />

    <header class="flex h-10 shrink-0 items-center justify-between gap-2 border-b border-line px-3">
      <div class="flex min-w-0 items-center gap-1.5">
        <span class="truncate text-caption font-semibold text-ink">{{ t('workspaceTree.title') }}</span>
        <span
          v-if="tree.changedCount > 0"
          class="rounded-full bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn"
        >
          {{ tree.changedCount }}
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-0.5">
        <button
          type="button"
          :class="[ICON_BTN_CLASSES, tree.onlyChanged ? 'bg-accent-soft text-accent' : '']"
          :title="t('workspaceTree.onlyChanged')"
          :aria-pressed="tree.onlyChanged"
          data-testid="workspace-tree-only-changed"
          @click="tree.onlyChanged = !tree.onlyChanged"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="5" cy="4" r="1.5" />
            <circle cx="11" cy="12" r="1.5" />
            <path d="M5 5.5v7M11 10.5V6a2 2 0 0 0-2-2H7" />
          </svg>
        </button>

        <button
          type="button"
          :class="ICON_BTN_CLASSES"
          :title="t('workspaceTree.refresh')"
          data-testid="workspace-tree-refresh"
          @click="tree.refreshAll()"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M13.5 8a5.5 5.5 0 1 1-1.4-3.7" />
            <path d="M13.5 2.5v3h-3" />
          </svg>
        </button>

        <button
          type="button"
          :class="[ICON_BTN_CLASSES, tree.pinned ? 'bg-accent-soft text-accent' : '']"
          :title="tree.pinned ? t('workspaceTree.unpin') : t('workspaceTree.pin')"
          :aria-pressed="tree.pinned"
          data-testid="workspace-tree-pin"
          @click="tree.setPinned(!tree.pinned)"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M9.5 2.5 13.5 6.5l-1.5 1-2.5-.5L7 9.5l.5 2.5-1 1L4 10.5 2 14l3.5-2L3 9.5l1-1 2.5.5L9 6.5l-.5-2.5z" />
          </svg>
        </button>

        <UiCloseButton
          v-if="!tree.pinned"
          class="size-6.5!"
          data-testid="workspace-tree-close"
          @press="tree.closePopup"
        />
      </div>
    </header>

    <div class="flex flex-col gap-1.5 border-b border-line px-2.5 py-2">
      <div class="flex items-center justify-between gap-1.5 text-tiny">
        <div class="flex min-w-0 items-center gap-1.5">
          <span
            class="shrink-0 rounded-sm px-1.5 py-0.5 font-medium"
            :class="tree.usingWorktree ? 'bg-accent-soft text-accent' : 'bg-surface-2 text-muted'"
          >
            {{ tree.usingWorktree ? t('workspaceTree.worktreeBadge') : t('workspaceTree.projectBadge') }}
          </span>
          <span class="truncate font-mono text-muted" :title="tree.activeRoot">
            {{ tree.branch ?? tree.contextLabel }}
          </span>
        </div>

        <button
          v-if="tree.hasThreadWorktree"
          type="button"
          class="shrink-0 cursor-pointer text-tiny text-accent hover:underline"
          data-testid="workspace-tree-switch-scope"
          @click="tree.toggleWorktreeScope"
        >
          {{ tree.usingWorktree ? t('workspaceTree.switchToProject') : t('workspaceTree.switchToWorktree') }}
        </button>
      </div>

      <input
        v-model="tree.filterQuery"
        type="search"
        :placeholder="t('workspaceTree.filterPlaceholder')"
        data-testid="workspace-tree-filter"
        class="h-7 w-full rounded-sm border border-line bg-paper px-2 text-caption text-ink placeholder:text-muted focus:border-accent focus:outline-none"
      />
    </div>

    <div
      v-if="tree.openFiles.length > 0"
      data-testid="workspace-open-editors"
      class="shrink-0 border-b border-line bg-paper/60 px-2 py-1.5"
    >
      <div class="mb-1 flex items-center justify-between gap-1 px-1">
        <span class="text-[11px] font-semibold uppercase tracking-wide text-muted">
          {{ t('workspaceTree.openEditors') }} ({{ tree.openFiles.length }})
        </span>
        <button
          v-if="tree.editorLayout === 'collapsed'"
          type="button"
          data-testid="workspace-restore-editor"
          class="cursor-pointer rounded-xs px-1.5 py-0.5 text-tiny font-medium text-accent hover:bg-hover"
          @click="tree.setEditorLayout('split')"
        >
          {{ t('workspaceTree.restoreEditor') }}
        </button>
      </div>
      <ul class="flex max-h-32 flex-col gap-0.5 overflow-y-auto">
        <li
          v-for="path in tree.openFiles"
          :key="path"
          class="group flex items-center justify-between gap-1 rounded-sm px-1.5 py-1 text-caption transition-colors"
          :class="
            path === tree.activeFilePath && tree.editorLayout !== 'collapsed'
              ? 'bg-accent-soft font-medium text-ink'
              : 'text-muted hover:bg-hover hover:text-ink'
          "
        >
          <button
            type="button"
            class="flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 text-left"
            :title="path"
            @click="tree.selectOpenFile(path)"
          >
            <UiIcon
              :path="fileIconSpec(path).path"
              :size="13"
              :class="['shrink-0', fileIconSpec(path).colorClass]"
            />
            <span class="flex min-w-0 flex-1 items-baseline font-mono text-[11px]">
              <span class="min-w-0 truncate">{{ splitFileName(path).stem }}</span>
              <span v-if="splitFileName(path).ext" class="shrink-0">{{ splitFileName(path).ext }}</span>
            </span>
            <span
              v-if="tree.gitStatusByPath.get(path)"
              class="shrink-0 font-mono text-[10px] font-bold"
              :class="STATUS_BADGE[tree.gitStatusByPath.get(path)!].className"
            >
              {{ STATUS_BADGE[tree.gitStatusByPath.get(path)!].letter }}
            </span>
            <span
              v-if="tree.dirtyFiles.has(path)"
              class="size-1.5 shrink-0 rounded-full bg-accent"
              aria-hidden="true"
            />
          </button>
          <button
            type="button"
            class="grid size-4 shrink-0 cursor-pointer place-items-center rounded-xs text-faint opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100"
            :aria-label="t('workspaceTree.closeTab')"
            :title="t('workspaceTree.closeTab')"
            @click.stop="tree.closeOpenFile(path)"
          >
            <svg viewBox="0 0 16 16" class="size-2.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
              <path d="M4 4l8 8M12 4l-8 8" />
            </svg>
          </button>
        </li>
      </ul>
    </div>

    <div :class="`min-h-0 flex-1 overflow-y-auto py-1.5 ${HIDDEN_SCROLLBAR_CLASSES}`">
      <p v-if="tree.dirError" class="px-3 py-2 text-caption text-danger">{{ tree.dirError }}</p>

      <template v-else-if="tree.onlyChanged">
        <p v-if="filteredGitEntries.length === 0" class="px-3 py-4 text-center text-caption text-muted">
          {{ t('workspaceTree.emptyChanged') }}
        </p>
        <button
          v-for="entry in filteredGitEntries"
          v-else
          :key="entry.path"
          type="button"
          :class="[
            'flex h-6.5 w-full cursor-pointer items-center justify-between gap-2 px-3 text-left text-caption transition-colors hover:bg-hover',
            tree.activeFilePath === entry.path ? 'bg-accent-soft text-ink font-medium' : 'text-ink',
          ]"
          :title="entry.path"
          :data-testid="`tree-changed-${entry.path}`"
          @click="tree.openFile(entry.path)"
        >
          <span class="flex min-w-0 flex-1 items-center gap-1.5" :class="STATUS_BADGE[entry.status].className">
            <UiIcon :path="fileIconSpec(entry.path).path" :size="13" :class="['shrink-0', fileIconSpec(entry.path).colorClass]" />
            <span class="flex min-w-0 flex-1 items-baseline">
              <span class="min-w-0 truncate">{{ entry.path.slice(0, entry.path.length - splitFileName(entry.path).ext.length) }}</span>
              <span v-if="splitFileName(entry.path).ext" class="shrink-0">{{ splitFileName(entry.path).ext }}</span>
            </span>
          </span>
          <span class="shrink-0 font-mono text-tiny font-semibold" :class="STATUS_BADGE[entry.status].className">
            {{ STATUS_BADGE[entry.status].letter }}
          </span>
        </button>
      </template>

      <template v-else>
        <p v-if="rootEntries.length === 0" class="px-3 py-4 text-center text-caption text-muted">
          {{ t('workspaceTree.emptyDir') }}
        </p>
        <WorkspaceTreeNode
          v-for="entry in rootEntries"
          v-else
          :key="entry.relativePath"
          :entry="entry"
          :depth="0"
          :filter="tree.filterQuery"
        />
      </template>
    </div>
  </aside>
</template>
