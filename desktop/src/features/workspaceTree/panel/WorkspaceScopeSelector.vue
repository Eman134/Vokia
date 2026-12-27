<script setup lang="ts">
import { GitBranch } from 'lucide-vue-next'
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { focusElement, moveFocusInContainer } from '../../../ui/keyboardNav'
import UiIcon from '../../../ui/UiIcon.vue'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { normalizeWorktreePath, worktreeFolderName } from '../worktreeScope'
import { ICON_STROKE, isListNavKey } from './treePanelShared'
import { useScopeLabel } from './useScopeLabel'

const OPTION_CLASSES = 'flex w-full cursor-pointer justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors'
const IDLE_OPTION_CLASSES = 'hover:bg-hover'

const { t } = useI18n()
const tree = useWorkspaceTree()
const scope = useScopeLabel()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const listbox = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)

const canSelectScope = computed(() => tree.hasGit || tree.hasWorktrees)
const isActiveWorktree = (path: string) =>
  tree.usingWorktree && normalizeWorktreePath(tree.activeRoot) === normalizeWorktreePath(path)

async function toggle(): Promise<void> {
  if (!canSelectScope.value) return
  menu.toggle()
  if (!menu.open.value) return
  void tree.refreshWorktrees()
  await nextTick()
  const options = listbox.value
  focusElement(options?.querySelector<HTMLElement>('[role="option"][aria-selected="true"]') ?? options?.querySelector<HTMLElement>('[role="option"]'))
}

function chooseProject(): void {
  tree.selectProjectScope()
  menu.close()
}

function chooseWorktree(path: string): void {
  tree.selectWorktreeScope(path)
  menu.close()
}

function onListKeydown(event: KeyboardEvent): void {
  if (isListNavKey(event.key) && moveFocusInContainer(listbox.value, '[role="option"]', event.key)) event.preventDefault()
}
</script>

<template>
  <div ref="root" class="relative">
    <div v-if="!canSelectScope" class="flex min-w-0 items-center gap-1.5 px-1 py-0.5 text-caption">
      <span class="truncate font-mono text-ink" :title="scope.title.value">{{ scope.label.value }}</span>
    </div>

    <button
      v-else
      ref="trigger"
      type="button"
      :class="['flex w-full cursor-pointer items-center justify-between gap-1.5 rounded-sm px-1 py-0.5 text-caption transition-colors hover:bg-hover', INK_FOCUS_CLASSES, menu.open.value ? 'bg-hover' : '']"
      :title="scope.title.value"
      :aria-label="t('workspaceTree.selectWorktreeAria')"
      :aria-expanded="menu.open.value"
      aria-haspopup="listbox"
      data-testid="workspace-tree-switch-scope"
      @click="toggle"
    >
      <span class="flex min-w-0 items-center gap-1.5">
        <UiIcon :icon="GitBranch" :size="13" class="shrink-0" :class="tree.usingWorktree ? 'text-accent' : 'text-muted'" />
        <span class="truncate font-mono text-ink">{{ scope.label.value }}</span>
        <span
          v-if="tree.usingWorktree"
          class="shrink-0 rounded-sm bg-accent-soft px-1.5 py-0.5 text-micro font-medium text-accent"
        >
          {{ t('workspaceTree.worktreeBadge') }}
        </span>
      </span>
      <span class="flex shrink-0 items-center gap-1">
        <span
          v-if="tree.worktreeOptions.length > 0"
          class="relative inline-flex items-center gap-0.5 rounded-sm bg-surface-2 px-1 py-0.5 font-mono text-micro text-muted"
          :title="t('workspaceTree.worktreesCount', { count: tree.worktreeOptions.length })"
        >
          <svg viewBox="0 0 16 16" class="size-2.5" v-bind="ICON_STROKE" aria-hidden="true">
            <circle cx="5" cy="4" r="1.5" />
            <circle cx="11" cy="12" r="1.5" />
            <path d="M5 5.5v7M11 10.5V6a2 2 0 0 0-2-2H7" />
          </svg>
          {{ tree.worktreeOptions.length }}
          <span
            v-if="tree.hasAnyDiffs"
            class="absolute -right-0.5 -top-0.5 size-1.5 rounded-full bg-danger"
            data-testid="workspace-scope-diff-dot"
            aria-hidden="true"
          />
        </span>
        <svg viewBox="0 0 16 16" class="size-3 text-muted transition-transform" :class="menu.open.value ? 'rotate-180' : ''" v-bind="ICON_STROKE" stroke-width="1.6" aria-hidden="true">
          <path d="M4 6l4 4 4-4" />
        </svg>
      </span>
    </button>

    <div
      v-if="menu.open.value && canSelectScope"
      ref="listbox"
      role="listbox"
      data-testid="workspace-tree-scope-menu"
      class="absolute right-0 left-0 top-full z-30 mt-1 max-h-64 overflow-y-auto rounded-md border border-line bg-surface p-1 shadow-paper"
      @keydown="onListKeydown"
    >
      <button
        type="button"
        role="option"
        :aria-selected="!tree.usingWorktree"
        data-testid="workspace-tree-scope-project"
        :class="[OPTION_CLASSES, 'items-start', !tree.usingWorktree ? SELECTED_ROW_CLASSES : IDLE_OPTION_CLASSES]"
        @click="chooseProject"
      >
        <span class="flex min-w-0 flex-1 flex-col gap-0.5">
          <span class="flex min-w-0 items-center gap-1.5">
            <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-micro font-medium text-muted">{{ t('workspaceTree.projectBadge') }}</span>
            <span class="truncate text-caption font-medium text-ink">{{ tree.projectName || t('workspaceTree.projectBadge') }}</span>
            <span v-if="tree.rootsWithDiffs.has(tree.projectRoot)" class="size-1.5 shrink-0 rounded-full bg-danger" aria-hidden="true" />
          </span>
          <span v-if="tree.mainBranch" class="truncate font-mono text-tiny text-muted">{{ tree.mainBranch }}</span>
        </span>
        <UiSelectionMark v-if="!tree.usingWorktree" />
      </button>

      <div class="my-1 border-t border-line" />
      <div class="px-2 py-0.5 text-micro font-semibold uppercase tracking-wide text-muted">{{ t('workspaceTree.worktreesSection') }}</div>

      <p v-if="tree.worktreeOptions.length === 0" class="px-2 py-1.5 text-caption text-muted">
        {{ t('workspaceTree.noWorktrees') }}
      </p>

      <button
        v-for="option in tree.worktreeOptions"
        :key="option.path"
        type="button"
        role="option"
        :aria-selected="isActiveWorktree(option.path)"
        data-testid="workspace-tree-scope-option"
        :class="[OPTION_CLASSES, 'items-start', isActiveWorktree(option.path) ? SELECTED_ROW_CLASSES : IDLE_OPTION_CLASSES]"
        :title="`${option.title}\n${option.path}`"
        @click="chooseWorktree(option.path)"
      >
        <span class="flex min-w-0 flex-1 flex-col gap-0.5">
          <span class="flex min-w-0 items-center gap-1">
            <span v-if="option.publicId" class="shrink-0 font-mono text-micro font-semibold text-accent">{{ option.publicId }}</span>
            <span class="truncate text-caption font-medium text-ink">{{ option.title }}</span>
            <span v-if="tree.rootsWithDiffs.has(option.path)" class="size-1.5 shrink-0 rounded-full bg-danger" aria-hidden="true" />
            <span v-if="option.isCurrentThread" class="shrink-0 rounded-sm bg-accent-soft px-1 py-0.5 text-micro font-medium text-accent">
              {{ t('workspaceTree.currentThreadBadge') }}
            </span>
            <span v-else-if="option.isChildOfCurrentThread" class="shrink-0 rounded-sm bg-surface-2 px-1 py-0.5 text-micro font-medium text-muted">
              {{ t('workspaceTree.subthreadBadge') }}
            </span>
          </span>
          <span class="truncate font-mono text-tiny text-muted">{{ option.branch ?? worktreeFolderName(option.path) }}</span>
        </span>
        <UiSelectionMark v-if="isActiveWorktree(option.path)" />
      </button>
    </div>
  </div>
</template>
