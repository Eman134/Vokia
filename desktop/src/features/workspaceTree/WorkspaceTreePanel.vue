<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, provide, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { focusElement, moveFocusInContainer } from '../../ui/keyboardNav'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { fileBasename, fileIconSpec, splitFileName } from './filePresentation'
import { useWorkspaceTree } from './useWorkspaceTree'
import { worktreeFolderName } from './worktreeScope'
import WorkspaceTreeNode from './WorkspaceTreeNode.vue'
import type { WorkspaceGitFileStatus } from './workspaceTreeApi'

const { t } = useI18n()
const tree = useWorkspaceTree()
const panelRef = ref<HTMLElement>()
const treeMenu = ref<{ path: string; isDir: boolean; x: number; y: number } | null>(null)
const treeMenuRef = ref<HTMLElement>()
const scopeMenuOpen = ref(false)
const scopeMenuRef = ref<HTMLElement>()
const scopeListboxRef = ref<HTMLElement>()
const openEditorsListRef = ref<HTMLElement>()
const treeContainerRef = ref<HTMLElement>()

provide('treeListContainer', treeContainerRef)

const scopeDisplayLabel = computed(() => {
  if (tree.usingWorktree && tree.activeWorktree) {
    if (tree.activeWorktree.publicId && tree.branch) {
      return `${tree.activeWorktree.publicId} · ${tree.branch}`
    }
    return tree.branch ?? tree.contextLabel
  }
  return tree.branch ?? tree.contextLabel
})

const scopeTitle = computed(() => {
  if (tree.usingWorktree && tree.activeWorktree) {
    return `${tree.activeWorktree.title}\n${tree.activeRoot}`
  }
  return tree.activeRoot
})

async function toggleScopeMenu(): Promise<void> {
  if (!tree.hasWorktrees) return
  scopeMenuOpen.value = !scopeMenuOpen.value
  if (scopeMenuOpen.value) {
    await nextTick()
    const selected = scopeListboxRef.value?.querySelector<HTMLElement>('[role="option"][aria-selected="true"]')
    const first = scopeListboxRef.value?.querySelector<HTMLElement>('[role="option"]')
    focusElement(selected ?? first)
  }
}

function chooseProjectScope(): void {
  tree.selectProjectScope()
  scopeMenuOpen.value = false
}

function chooseWorktreeScope(path: string): void {
  tree.selectWorktreeScope(path)
  scopeMenuOpen.value = false
}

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

function onFilePointerDown(event: PointerEvent, relativePath: string): void {
  tree.startFileDrag(relativePath, event)
}

async function openTreeMenu(event: MouseEvent, target: { path: string; isDir: boolean }): Promise<void> {
  const menuW = 220
  const menuH = 300
  const x = Math.max(8, Math.min(event.clientX, window.innerWidth - menuW))
  const y = Math.max(8, Math.min(event.clientY, window.innerHeight - menuH))
  treeMenu.value = { path: target.path, isDir: target.isDir, x, y }
  await nextTick()
  const firstItem = treeMenuRef.value?.querySelector<HTMLElement>('[role="menuitem"]')
  focusElement(firstItem)
}

function onFilterKeydown(event: KeyboardEvent): void {
  if (event.key !== 'ArrowDown') return
  const selector = tree.onlyChanged ? '[data-changed-nav-item]' : '[data-tree-nav-item]'
  if (moveFocusInContainer(treeContainerRef.value, selector, 'ArrowDown', null, { wrap: false })) {
    event.preventDefault()
  }
}

function onChangedListKeydown(event: KeyboardEvent): void {
  if (
    event.key === 'ArrowDown' ||
    event.key === 'ArrowUp' ||
    event.key === 'Home' ||
    event.key === 'End'
  ) {
    if (
      moveFocusInContainer(
        treeContainerRef.value,
        '[data-changed-nav-item]',
        event.key,
        event.currentTarget as HTMLElement,
        { wrap: false },
      )
    ) {
      event.preventDefault()
    }
  }
}

function onOpenEditorsKeydown(event: KeyboardEvent, path: string): void {
  if (
    event.key === 'ArrowDown' ||
    event.key === 'ArrowUp' ||
    event.key === 'Home' ||
    event.key === 'End'
  ) {
    if (
      moveFocusInContainer(
        openEditorsListRef.value,
        '[data-open-editor-item]',
        event.key,
        event.currentTarget as HTMLElement,
        { wrap: false },
      )
    ) {
      event.preventDefault()
    }
    return
  }
  if (event.key === 'Delete') {
    event.preventDefault()
    void tree.closeOpenFile(path)
  }
}

function onScopeMenuKeydown(event: KeyboardEvent): void {
  if (
    event.key === 'ArrowDown' ||
    event.key === 'ArrowUp' ||
    event.key === 'Home' ||
    event.key === 'End'
  ) {
    if (moveFocusInContainer(scopeListboxRef.value, '[role="option"]', event.key)) {
      event.preventDefault()
    }
  }
}

function onContextMenuKeydown(event: KeyboardEvent): void {
  if (
    event.key === 'ArrowDown' ||
    event.key === 'ArrowUp' ||
    event.key === 'Home' ||
    event.key === 'End'
  ) {
    if (moveFocusInContainer(treeMenuRef.value, '[role="menuitem"]', event.key)) {
      event.preventDefault()
    }
  }
}

provide('openTreeContextMenu', openTreeMenu)

function closeTreeMenu(): void {
  treeMenu.value = null
}

async function copyTreeText(value: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(value)
  } catch {
    // Ignora falha de clipboard.
  }
}

async function runTreeMenuAction(action: string): Promise<void> {
  const current = treeMenu.value
  closeTreeMenu()
  if (!current) return
  switch (action) {
    case 'open':
      await tree.openFromTree(current.path)
      break
    case 'openFull':
      await tree.openFromTree(current.path)
      tree.setEditorLayout('full')
      break
    case 'openExternal':
      await tree.openExternalPath(current.path)
      break
    case 'reveal':
      await tree.revealPath(current.path)
      break
    case 'copyPath':
      await copyTreeText(tree.absolutePathOf(current.path))
      break
    case 'copyRelative':
      await copyTreeText(current.path)
      break
    case 'toggleDir':
      await tree.toggleDir(current.path)
      break
    case 'refreshDir':
      await tree.loadDir(current.path)
      break
    case 'pinTab':
      tree.togglePinTab(current.path)
      break
    case 'closeTab':
      await tree.closeOpenFile(current.path)
      break
  }
}

function onDocumentPointerDown(event: PointerEvent): void {
  const target = event.target as Node | null
  if (scopeMenuOpen.value && (!target || !scopeMenuRef.value?.contains(target))) {
    scopeMenuOpen.value = false
  }
  if (treeMenu.value && (!target || !treeMenuRef.value?.contains(target))) {
    closeTreeMenu()
  }
  if (!tree.visible || tree.pinned || tree.activeFilePath !== null) return
  if (!target) return
  if (panelRef.value?.contains(target)) return
  tree.closePopup()
}

function onDocumentKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return
  if (scopeMenuOpen.value) {
    event.stopPropagation()
    scopeMenuOpen.value = false
    return
  }
  if (treeMenu.value) {
    event.stopPropagation()
    closeTreeMenu()
    return
  }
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
        ? 'relative flex h-full min-h-0 max-w-[45vw] shrink-0 flex-col border-l border-line bg-surface max-sm:max-w-[55vw]'
        : 'fixed right-3 top-14 bottom-16 z-40 flex max-w-[calc(100vw-1.5rem)] flex-col rounded-md border border-line bg-surface shadow-paper'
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
      <div ref="scopeMenuRef" class="relative">
        <div
          v-if="!tree.hasWorktrees"
          class="flex items-center gap-1.5 px-0.5 py-0.5 text-tiny"
        >
          <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-medium text-muted">
            {{ t('workspaceTree.projectBadge') }}
          </span>
          <span class="truncate font-mono text-muted" :title="scopeTitle">
            {{ scopeDisplayLabel }}
          </span>
        </div>

        <button
          v-else
          type="button"
          :class="[
            'flex w-full cursor-pointer items-center justify-between gap-1.5 rounded-sm px-1 py-0.5 text-tiny transition-colors hover:bg-hover',
            INK_FOCUS_CLASSES,
            scopeMenuOpen ? 'bg-hover' : '',
          ]"
          :title="scopeTitle"
          :aria-expanded="scopeMenuOpen"
          aria-haspopup="listbox"
          data-testid="workspace-tree-switch-scope"
          @click="toggleScopeMenu"
        >
          <span class="flex min-w-0 items-center gap-1.5">
            <span
              class="shrink-0 rounded-sm px-1.5 py-0.5 font-medium"
              :class="tree.usingWorktree ? 'bg-accent-soft text-accent' : 'bg-surface-2 text-muted'"
            >
              {{ tree.usingWorktree ? t('workspaceTree.worktreeBadge') : t('workspaceTree.projectBadge') }}
            </span>
            <span class="truncate font-mono text-muted">
              {{ scopeDisplayLabel }}
            </span>
          </span>

          <span class="flex shrink-0 items-center gap-1">
            <span
              v-if="tree.worktreeOptions.length > 1"
              class="inline-flex items-center gap-0.5 rounded-sm bg-surface-2 px-1 py-0.5 font-mono text-[10px] text-muted"
              :title="t('workspaceTree.worktreesCount', { count: tree.worktreeOptions.length })"
            >
              <svg viewBox="0 0 16 16" class="size-2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="5" cy="4" r="1.5" />
                <circle cx="11" cy="12" r="1.5" />
                <path d="M5 5.5v7M11 10.5V6a2 2 0 0 0-2-2H7" />
              </svg>
              {{ tree.worktreeOptions.length }}
            </span>
            <svg
              viewBox="0 0 16 16"
              class="size-3 text-muted transition-transform"
              :class="scopeMenuOpen ? 'rotate-180' : ''"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M4 6l4 4 4-4" />
            </svg>
          </span>
        </button>

        <div
          v-if="scopeMenuOpen && tree.hasWorktrees"
          ref="scopeListboxRef"
          role="listbox"
          data-testid="workspace-tree-scope-menu"
          class="absolute right-0 left-0 top-full z-30 mt-1 max-h-64 overflow-y-auto rounded-md border border-line bg-surface p-1 shadow-paper"
          @keydown="onScopeMenuKeydown"
        >
          <button
            type="button"
            role="option"
            :aria-selected="!tree.usingWorktree"
            data-testid="workspace-tree-scope-project"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors"
            :class="!tree.usingWorktree ? 'bg-accent-soft/60 text-ink' : 'hover:bg-hover'"
            @click="chooseProjectScope"
          >
            <span class="flex min-w-0 items-center gap-1.5">
              <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted">
                {{ t('workspaceTree.projectBadge') }}
              </span>
              <span class="truncate text-caption font-medium text-ink">
                {{ tree.projectName || t('workspaceTree.projectBadge') }}
              </span>
            </span>
            <svg
              v-if="!tree.usingWorktree"
              viewBox="0 0 16 16"
              class="size-3.5 shrink-0 text-accent"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M3.5 8.5 6.5 11.5 12.5 4.5" />
            </svg>
          </button>

          <div class="my-1 border-t border-line" />

          <div class="px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-muted">
            {{ t('workspaceTree.worktreesSection') }}
          </div>

          <button
            v-for="option in tree.worktreeOptions"
            :key="option.path"
            type="button"
            role="option"
            :aria-selected="tree.usingWorktree && tree.activeRoot === option.path"
            data-testid="workspace-tree-scope-option"
            class="flex w-full cursor-pointer items-start justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors"
            :class="tree.usingWorktree && tree.activeRoot === option.path ? 'bg-accent-soft/60 text-ink' : 'hover:bg-hover'"
            :title="`${option.title}\n${option.path}`"
            @click="chooseWorktreeScope(option.path)"
          >
            <span class="flex min-w-0 flex-1 flex-col gap-0.5">
              <span class="flex min-w-0 items-center gap-1">
                <span
                  v-if="option.publicId"
                  class="shrink-0 font-mono text-[10px] font-semibold text-accent"
                >
                  {{ option.publicId }}
                </span>
                <span class="truncate text-caption font-medium text-ink">
                  {{ option.title }}
                </span>
                <span
                  v-if="option.isCurrentThread"
                  class="shrink-0 rounded-xs bg-accent-soft px-1 py-0.2 text-[10px] font-medium text-accent"
                >
                  {{ t('workspaceTree.currentThreadBadge') }}
                </span>
                <span
                  v-else-if="option.isChildOfCurrentThread"
                  class="shrink-0 rounded-xs bg-surface-2 px-1 py-0.2 text-[10px] font-medium text-muted"
                >
                  {{ t('workspaceTree.subthreadBadge') }}
                </span>
              </span>
              <span class="truncate font-mono text-[11px] text-muted">
                {{ option.branch ?? worktreeFolderName(option.path) }}
              </span>
            </span>

            <svg
              v-if="tree.usingWorktree && tree.activeRoot === option.path"
              viewBox="0 0 16 16"
              class="mt-0.5 size-3.5 shrink-0 text-accent"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M3.5 8.5 6.5 11.5 12.5 4.5" />
            </svg>
          </button>
        </div>
      </div>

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
      <ul
        ref="openEditorsListRef"
        role="listbox"
        :aria-label="t('workspaceTree.openEditors')"
        class="flex max-h-32 flex-col gap-0.5 overflow-y-auto"
      >
        <li
          v-for="path in tree.openFiles"
          :key="path"
          role="option"
          :aria-selected="path === tree.activeFilePath && tree.editorLayout !== 'collapsed'"
          class="group flex items-center justify-between gap-1 rounded-sm px-1.5 py-1 text-caption transition-colors"
          :class="
            path === tree.activeFilePath && tree.editorLayout !== 'collapsed'
              ? 'bg-accent-soft font-medium text-ink'
              : 'text-muted hover:bg-hover hover:text-ink'
          "
          @contextmenu.prevent="openTreeMenu($event, { path, isDir: false })"
        >
          <button
            type="button"
            data-open-editor-item
            class="flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 rounded-xs text-left focus-visible:outline-2 focus-visible:outline-ink-pen"
            :title="path"
            @click="tree.consumeSuppressedClick() || tree.openFromTree(path)"
            @pointerdown="onFilePointerDown($event, path)"
            @keydown="onOpenEditorsKeydown($event, path)"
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

    <div
      ref="treeContainerRef"
      :role="tree.onlyChanged ? 'listbox' : 'tree'"
      :aria-label="tree.onlyChanged ? t('workspaceTree.onlyChanged') : t('workspaceTree.title')"
      :class="`min-h-0 flex-1 overflow-y-auto py-1.5 ${HIDDEN_SCROLLBAR_CLASSES}`"
    >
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
          role="option"
          :aria-selected="tree.activeFilePath === entry.path"
          data-changed-nav-item
          :class="[
            'flex h-6.5 w-full cursor-pointer items-center justify-between gap-2 px-3 text-left text-caption transition-colors hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink-pen',
            tree.activeFilePath === entry.path ? 'bg-accent-soft text-ink font-medium' : 'text-ink',
          ]"
          :title="entry.path"
          :data-testid="`tree-changed-${entry.path}`"
          @click="tree.consumeSuppressedClick() || tree.openFromTree(entry.path)"
          @pointerdown="onFilePointerDown($event, entry.path)"
          @keydown="onChangedListKeydown"
          @contextmenu.prevent="openTreeMenu($event, { path: entry.path, isDir: false })"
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

    <Teleport to="body">
      <div
        v-if="treeMenu"
        ref="treeMenuRef"
        role="menu"
        data-testid="workspace-tree-context-menu"
        :style="{ left: `${treeMenu.x}px`, top: `${treeMenu.y}px` }"
        class="fixed z-60 flex w-52 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 text-small shadow-paper"
        @keydown="onContextMenuKeydown"
      >
        <template v-if="!treeMenu.isDir">
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('open')"
          >
            {{ t('workspaceTree.treeMenu.open') }}
          </button>
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('openFull')"
          >
            {{ t('workspaceTree.treeMenu.openFull') }}
          </button>
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('openExternal')"
          >
            {{ t('workspaceTree.treeMenu.openExternal') }}
          </button>
        </template>
        <template v-else>
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('toggleDir')"
          >
            {{ tree.expandedDirs.has(treeMenu.path) ? t('workspaceTree.treeMenu.collapse') : t('workspaceTree.treeMenu.expand') }}
          </button>
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('refreshDir')"
          >
            {{ t('workspaceTree.treeMenu.refreshDir') }}
          </button>
        </template>
        <div class="my-1 h-px bg-line" aria-hidden="true" />
        <button
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
          @click="runTreeMenuAction('copyPath')"
        >
          {{ t('workspaceTree.tabMenu.copyPath') }}
        </button>
        <button
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
          @click="runTreeMenuAction('copyRelative')"
        >
          {{ t('workspaceTree.tabMenu.copyRelativePath') }}
        </button>
        <button
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
          @click="runTreeMenuAction('reveal')"
        >
          {{ t('workspaceTree.tabMenu.reveal') }}
        </button>
        <template v-if="!treeMenu.isDir && tree.openFiles.includes(treeMenu.path)">
          <div class="my-1 h-px bg-line" aria-hidden="true" />
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('pinTab')"
          >
            {{ tree.pinnedFiles.has(treeMenu.path) ? t('workspaceTree.tabMenu.unpin') : t('workspaceTree.tabMenu.pin') }}
          </button>
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover"
            @click="runTreeMenuAction('closeTab')"
          >
            {{ t('workspaceTree.tabMenu.close') }}
          </button>
        </template>
      </div>
    </Teleport>

    <Teleport to="body">
      <div
        v-if="tree.draggingFilePath && tree.dragPointer"
        data-testid="file-drag-ghost"
        class="pointer-events-none fixed z-[9999] inline-flex max-w-[240px] items-center gap-1.5 rounded-md border bg-surface px-2.5 py-1.5 font-mono text-tiny font-semibold text-ink shadow-paper"
        :class="tree.dragOverComposer ? 'border-ink-pen ring-2 ring-ink-pen/25' : 'border-line'"
        :style="{
          left: `${tree.dragPointer.x + 14}px`,
          top: `${tree.dragPointer.y + 14}px`,
        }"
      >
        <UiIcon
          :path="fileIconSpec(tree.draggingFilePath).path"
          :size="14"
          :class="['shrink-0', fileIconSpec(tree.draggingFilePath).colorClass]"
        />
        <span class="truncate">{{ fileBasename(tree.draggingFilePath) }}</span>
        <span
          v-if="tree.dragOverComposer"
          class="shrink-0 rounded-xs bg-accent-soft px-1 text-[10px] font-bold text-ink-pen"
        >
          +
        </span>
      </div>
    </Teleport>
  </aside>
</template>
