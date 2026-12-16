<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { focusElement, moveFocusInContainer } from '../../../ui/keyboardNav'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { runTreeMenuAction, type TreeMenuAction } from './treeMenuActions'
import { isListNavKey, type TreeMenuTarget } from './treePanelShared'

const MENU_WIDTH_PX = 220
const MENU_HEIGHT_PX = 300
const VIEWPORT_MARGIN_PX = 8
const ITEM_CLASSES = 'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover'

interface MenuItem {
  action: TreeMenuAction
  label: string
  separatorBefore?: boolean
}

const { t } = useI18n()
const tree = useWorkspaceTree()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const popover = usePopoverMenu(root, trigger)
const target = ref<(TreeMenuTarget & { x: number; y: number }) | null>(null)

function clampTo(value: number, size: number, limit: number): number {
  return Math.max(VIEWPORT_MARGIN_PX, Math.min(value, limit - size))
}

const items = computed<MenuItem[]>(() => {
  const current = target.value
  if (!current) return []
  const opening: MenuItem[] = current.isDir
    ? [
        { action: 'toggleDir', label: tree.expandedDirs.has(current.path) ? t('workspaceTree.treeMenu.collapse') : t('workspaceTree.treeMenu.expand') },
        { action: 'refreshDir', label: t('workspaceTree.treeMenu.refreshDir') },
      ]
    : [
        { action: 'open', label: t('workspaceTree.treeMenu.open') },
        { action: 'openFull', label: t('workspaceTree.treeMenu.openFull') },
        { action: 'openExternal', label: t('workspaceTree.treeMenu.openExternal') },
      ]
  const paths: MenuItem[] = [
    { action: 'copyPath', label: t('workspaceTree.tabMenu.copyPath'), separatorBefore: true },
    { action: 'copyRelative', label: t('workspaceTree.tabMenu.copyRelativePath') },
    { action: 'reveal', label: t('workspaceTree.tabMenu.reveal') },
  ]
  const tab: MenuItem[] =
    !current.isDir && tree.openFiles.includes(current.path)
      ? [
          { action: 'pinTab', label: tree.pinnedFiles.has(current.path) ? t('workspaceTree.tabMenu.unpin') : t('workspaceTree.tabMenu.pin'), separatorBefore: true },
          { action: 'closeTab', label: t('workspaceTree.tabMenu.close') },
        ]
      : []
  return [...opening, ...paths, ...tab]
})

async function openAt(event: MouseEvent, menuTarget: TreeMenuTarget): Promise<void> {
  trigger.value = event.currentTarget instanceof HTMLElement ? event.currentTarget : undefined
  target.value = {
    ...menuTarget,
    x: clampTo(event.clientX, MENU_WIDTH_PX, window.innerWidth),
    y: clampTo(event.clientY, MENU_HEIGHT_PX, window.innerHeight),
  }
  popover.open.value = true
  await nextTick()
  focusElement(root.value?.querySelector<HTMLElement>('[role="menuitem"]'))
}

async function run(action: TreeMenuAction): Promise<void> {
  const current = target.value
  popover.open.value = false
  if (current) await runTreeMenuAction(tree, action, current.path)
}

function onKeydown(event: KeyboardEvent): void {
  if (isListNavKey(event.key) && moveFocusInContainer(root.value, '[role="menuitem"]', event.key)) event.preventDefault()
}

defineExpose({ openAt })
</script>

<template>
  <Teleport to="body">
    <div
      v-if="popover.open.value && target"
      ref="root"
      role="menu"
      data-testid="workspace-tree-context-menu"
      :style="{ left: `${target.x}px`, top: `${target.y}px` }"
      class="fixed z-60 flex w-52 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 text-small shadow-paper"
      @keydown="onKeydown"
      @keydown.esc="popover.onEscape"
    >
      <template v-for="item in items" :key="item.action">
        <div v-if="item.separatorBefore" class="my-1 h-px bg-line" aria-hidden="true" />
        <button type="button" role="menuitem" :class="ITEM_CLASSES" :data-tree-menu-action="item.action" @click="run(item.action)">
          {{ item.label }}
        </button>
      </template>
    </div>
  </Teleport>
</template>
