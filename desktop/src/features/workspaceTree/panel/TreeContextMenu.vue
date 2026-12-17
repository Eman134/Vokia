<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { focusElement, moveFocusInContainer } from '../../../ui/keyboardNav'
import UiButton from '../../../ui/UiButton.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { runTreeMenuAction, type TreeMenuAction } from './treeMenuActions'
import { isArtifactTabKey } from '../store/panelTabs'
import { isListNavKey, type TreeMenuTarget } from './treePanelShared'

const MENU_WIDTH_PX = 220
const MENU_HEIGHT_PX = 300
const VIEWPORT_MARGIN_PX = 8
const ITEM_CLASSES = 'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover'
const DANGER_ITEM_CLASSES = 'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-danger transition-colors hover:bg-danger/10'
const CANCEL_SELECTOR = '[data-tree-menu-cancel]'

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
const emit = defineEmits<{ deleted: [] }>()
const target = ref<(TreeMenuTarget & { x: number; y: number }) | null>(null)
const confirmingDelete = ref(false)
const fileName = computed(() => target.value?.path.split(/[\\/]/).pop() ?? '')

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
  const removal: MenuItem[] =
    current.isDir || isArtifactTabKey(current.path)
      ? []
      : [{ action: 'delete', label: t('workspaceTree.treeMenu.delete'), separatorBefore: true }]
  const hidden = new Set(current.hide)
  return [...opening, ...paths, ...tab, ...removal].filter((item) => !hidden.has(item.action))
})

async function openAt(event: MouseEvent, menuTarget: TreeMenuTarget): Promise<void> {
  trigger.value = event.currentTarget instanceof HTMLElement ? event.currentTarget : undefined
  confirmingDelete.value = false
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
  if (action === 'delete' && !confirmingDelete.value) return askDeleteConfirmation()
  popover.open.value = false
  if (!current) return
  await runTreeMenuAction(tree, action, current)
  if (action === 'delete') emit('deleted')
}

async function askDeleteConfirmation(): Promise<void> {
  confirmingDelete.value = true
  await nextTick()
  // Cancelar é o foco inicial: Enter sem querer nunca apaga o arquivo.
  focusElement(root.value?.querySelector<HTMLElement>(CANCEL_SELECTOR))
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
      <div v-if="confirmingDelete" class="flex flex-col gap-2 p-1">
        <p class="text-pretty text-caption text-ink">{{ t('workspaceTree.treeMenu.deleteConfirm', { name: fileName }) }}</p>
        <div class="flex justify-end gap-1.5">
          <UiButton variant="quiet" size="sm" data-tree-menu-cancel @press="popover.close">{{ t('common.cancel') }}</UiButton>
          <UiButton variant="danger" size="sm" data-tree-menu-action="delete-confirm" @press="run('delete')">{{ t('workspaceTree.treeMenu.delete') }}</UiButton>
        </div>
      </div>
      <template v-else v-for="item in items" :key="item.action">
        <div v-if="item.separatorBefore" class="my-1 h-px bg-line" aria-hidden="true" />
        <button
          type="button"
          role="menuitem"
          :class="item.action === 'delete' ? DANGER_ITEM_CLASSES : ITEM_CLASSES"
          :data-tree-menu-action="item.action"
          @click="run(item.action)"
        >
          {{ item.label }}
        </button>
      </template>
    </div>
  </Teleport>
</template>
