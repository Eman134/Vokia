<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useWorkspaceTree } from '../useWorkspaceTree'
import type { EditorSession } from './useEditorSession'

export interface TabMenuAnchor {
  path: string
  x: number
  y: number
}

type TabMenuAction = 'close' | 'closeOthers' | 'closeRight' | 'closeLeft' | 'closeSaved' | 'closeAll' | 'pin' | 'copyPath' | 'copyRelative' | 'reveal'

const ITEM_CLASSES =
  'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-40'

const props = defineProps<{ anchor: TabMenuAnchor; session: EditorSession }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const tree = useWorkspaceTree()
const root = ref<HTMLElement>()

const index = computed(() => tree.openFiles.indexOf(props.anchor.path))
const pinned = computed(() => tree.pinnedFiles.has(props.anchor.path))

const groups = computed<{ action: TabMenuAction; label: string; disabled?: boolean }[][]>(() => [
  [
    { action: 'close', label: t('workspaceTree.tabMenu.close') },
    { action: 'closeOthers', label: t('workspaceTree.tabMenu.closeOthers'), disabled: tree.openFiles.length <= 1 },
    { action: 'closeRight', label: t('workspaceTree.tabMenu.closeRight'), disabled: index.value === -1 || index.value >= tree.openFiles.length - 1 },
    { action: 'closeLeft', label: t('workspaceTree.tabMenu.closeLeft'), disabled: index.value <= 0 },
    { action: 'closeSaved', label: t('workspaceTree.tabMenu.closeSaved') },
    { action: 'closeAll', label: t('workspaceTree.tabMenu.closeAll') },
  ],
  [{ action: 'pin', label: pinned.value ? t('workspaceTree.tabMenu.unpin') : t('workspaceTree.tabMenu.pin') }],
  [
    { action: 'copyPath', label: t('workspaceTree.tabMenu.copyPath') },
    { action: 'copyRelative', label: t('workspaceTree.tabMenu.copyRelativePath') },
    { action: 'reveal', label: t('workspaceTree.tabMenu.reveal') },
  ],
])

const ACTIONS: Record<TabMenuAction, (path: string) => Promise<unknown> | void> = {
  close: (path) => tree.closeOpenFile(path),
  closeOthers: (path) => tree.closeOtherFiles(path),
  closeRight: (path) => tree.closeFilesToRight(path),
  closeLeft: (path) => tree.closeFilesToLeft(path),
  closeSaved: () => tree.closeSavedFiles(),
  closeAll: () => tree.closeAllFiles(),
  pin: (path) => tree.togglePinTab(path),
  copyPath: (path) => props.session.copyText(tree.absolutePathOf(path)),
  copyRelative: (path) => props.session.copyText(path),
  reveal: (path) => props.session.runExternal(() => tree.revealPath(path)),
}

async function run(action: TabMenuAction): Promise<void> {
  const path = props.anchor.path
  emit('close')
  await ACTIONS[action](path)
}

function onPointerDown(event: PointerEvent): void {
  if (!root.value?.contains(event.target as Node | null)) emit('close')
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return
  event.stopPropagation()
  emit('close')
}

onMounted(() => {
  document.addEventListener('pointerdown', onPointerDown)
  document.addEventListener('keydown', onKeydown)
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onPointerDown)
  document.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <Teleport to="body">
    <div
      ref="root"
      role="menu"
      data-testid="editor-tab-context-menu"
      :style="{ left: `${anchor.x}px`, top: `${anchor.y}px` }"
      class="fixed z-60 flex w-52 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 text-small shadow-paper"
    >
      <template v-for="(group, groupIndex) in groups" :key="groupIndex">
        <div v-if="groupIndex > 0" class="my-1 h-px bg-line" aria-hidden="true" />
        <button
          v-for="item in group"
          :key="item.action"
          type="button"
          role="menuitem"
          :disabled="item.disabled"
          :class="ITEM_CLASSES"
          @click="run(item.action)"
        >
          {{ item.label }}
        </button>
      </template>
    </div>
  </Teleport>
</template>
