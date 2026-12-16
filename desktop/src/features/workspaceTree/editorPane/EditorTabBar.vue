<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../../../ui/handDrawn'
import { moveFocusInContainer } from '../../../ui/keyboardNav'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import UiHandLine from '../../../ui/UiHandLine.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import { attachFileDragPreview, fileIconSpec, splitFileName } from '../filePresentation'
import { useWorkspaceTree } from '../useWorkspaceTree'
import EditorTabMenu, { type TabMenuAnchor } from './EditorTabMenu.vue'
import { ICON_BUTTON_CLASSES, ICONS, STATUS_BADGE } from './editorPaneStyle'
import type { EditorSession } from './useEditorSession'

const MENU_WIDTH_PX = 220
const MENU_HEIGHT_PX = 340
const MENU_EDGE_PX = 8
const FOCUS_KEYS = new Set(['ArrowLeft', 'ArrowRight', 'Home', 'End'])
const TAB_CLASSES = 'group relative flex h-8 max-w-[200px] shrink-0 items-center gap-1.5 rounded-t-sm px-2.5 text-caption transition-colors'

defineProps<{ session: EditorSession }>()

const { t } = useI18n()
const tree = useWorkspaceTree()
const tablist = ref<HTMLElement>()
const menu = ref<TabMenuAnchor | null>(null)
const draggingPath = ref<string | null>(null)
const dragOverPath = ref<string | null>(null)

function onTabKeydown(event: KeyboardEvent, path: string): void {
  if (FOCUS_KEYS.has(event.key)) {
    const moved = moveFocusInContainer(tablist.value, '[role="tab"]', event.key, event.currentTarget as HTMLElement, { horizontal: true, vertical: false })
    if (moved) event.preventDefault()
    return
  }
  if (event.key === 'Delete') {
    event.preventDefault()
    void tree.closeOpenFile(path)
  }
}

// O menu se encaixa dentro da janela mesmo quando aberto perto da borda.
function openMenu(event: MouseEvent, path: string): void {
  menu.value = {
    path,
    x: Math.max(MENU_EDGE_PX, Math.min(event.clientX, window.innerWidth - MENU_WIDTH_PX)),
    y: Math.max(MENU_EDGE_PX, Math.min(event.clientY, window.innerHeight - MENU_HEIGHT_PX)),
  }
}

function onDragStart(event: DragEvent, path: string): void {
  draggingPath.value = path
  tree.setDraggingFile(path)
  attachFileDragPreview(event, path, tree.absolutePathOf(path))
}

function onDragOver(event: DragEvent, target: string): void {
  if (!draggingPath.value || draggingPath.value === target) return
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  dragOverPath.value = target
}

function onDrop(target: string): void {
  const from = draggingPath.value
  dragOverPath.value = null
  if (from && from !== target) tree.reorderOpenFiles(from, target)
}

function onDragEnd(): void {
  draggingPath.value = null
  dragOverPath.value = null
  tree.setDraggingFile(null)
}

function tabClasses(path: string): string[] {
  return [
    TAB_CLASSES,
    path === tree.activeFilePath ? 'bg-surface font-medium text-ink' : 'text-muted hover:bg-hover hover:text-ink',
    tree.previewFilePath === path ? 'italic' : '',
    dragOverPath.value === path ? 'ring-1 ring-accent bg-accent-soft/40' : '',
  ]
}
</script>

<template>
  <div class="flex h-9.5 shrink-0 items-center justify-between gap-1 border-b border-line bg-paper px-1.5">
    <div ref="tablist" role="tablist" :class="`flex min-w-0 flex-1 items-center gap-0.5 overflow-x-auto ${HIDDEN_SCROLLBAR_CLASSES}`">
      <div
        v-for="path in tree.openFiles"
        :key="path"
        draggable="true"
        :class="tabClasses(path)"
        @dblclick="tree.keepFileOpen(path)"
        @dragstart="onDragStart($event, path)"
        @dragover.prevent="onDragOver($event, path)"
        @dragleave="dragOverPath === path && (dragOverPath = null)"
        @drop.prevent="onDrop(path)"
        @dragend="onDragEnd"
        @contextmenu.prevent="openMenu($event, path)"
        @auxclick.middle.prevent="tree.closeOpenFile(path)"
      >
        <button
          type="button"
          role="tab"
          :aria-selected="path === tree.activeFilePath"
          :title="path"
          :class="`flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 text-left ${INK_FOCUS_CLASSES}`"
          @click="tree.selectOpenFile(path)"
          @keydown="onTabKeydown($event, path)"
        >
          <UiIcon :path="fileIconSpec(path).path" :size="13" :class="['shrink-0', fileIconSpec(path).colorClass]" />
          <span class="flex min-w-0 flex-1 items-baseline font-mono text-[12px]">
            <span class="min-w-0 truncate">{{ splitFileName(path).stem }}</span>
            <span v-if="splitFileName(path).ext" class="shrink-0">{{ splitFileName(path).ext }}</span>
          </span>
          <UiIcon v-if="tree.pinnedFiles.has(path)" :path="ICONS.pin" :size="11" class="shrink-0 text-accent" />
          <span v-if="tree.gitStatusByPath.get(path)" class="shrink-0 font-mono text-[10px] font-bold" :class="STATUS_BADGE[tree.gitStatusByPath.get(path)!].className">
            {{ STATUS_BADGE[tree.gitStatusByPath.get(path)!].letter }}
          </span>
        </button>
        <button
          type="button"
          :aria-label="t('workspaceTree.closeTab')"
          :title="t('workspaceTree.closeTab')"
          :class="`relative grid size-4.5 shrink-0 cursor-pointer place-items-center rounded-xs text-faint transition-opacity hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click.stop="tree.closeOpenFile(path)"
        >
          <span
            v-if="tree.dirtyFiles.has(path)"
            class="size-2 rounded-full bg-surface ring-1 ring-ink/35 transition-opacity group-hover:opacity-0"
            data-testid="editor-tab-dirty"
            aria-hidden="true"
          />
          <UiIcon
            :path="ICONS.close"
            :size="10"
            :class="tree.dirtyFiles.has(path) ? 'absolute opacity-0 transition-opacity group-hover:opacity-100' : 'opacity-60 transition-opacity group-hover:opacity-100'"
          />
        </button>
        <UiHandLine :class="[HAND_MARK_CLASSES, 'bottom-0 left-1.5 w-[calc(100%-0.75rem)] text-ink-pen!', handReveal(path === tree.activeFilePath)]" />
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-0.5 pl-1">
      <button
        type="button"
        :data-testid="tree.editorLayout === 'full' ? 'editor-layout-split' : 'editor-layout-full'"
        :title="tree.editorLayout === 'full' ? t('workspaceTree.splitLayout') : t('workspaceTree.fullLayout')"
        :aria-label="tree.editorLayout === 'full' ? t('workspaceTree.splitLayout') : t('workspaceTree.fullLayout')"
        :class="ICON_BUTTON_CLASSES"
        @click="tree.setEditorLayout(tree.editorLayout === 'full' ? 'split' : 'full')"
      >
        <UiIcon :path="tree.editorLayout === 'full' ? ICONS.split : ICONS.full" :size="13" />
      </button>
      <button
        type="button"
        data-testid="editor-layout-collapse"
        :title="t('workspaceTree.collapseEditor')"
        :aria-label="t('workspaceTree.collapseEditor')"
        :class="ICON_BUTTON_CLASSES"
        @click="tree.setEditorLayout('collapsed')"
      >
        <UiIcon :path="ICONS.collapse" :size="13" />
      </button>
    </div>
    <EditorTabMenu v-if="menu" :anchor="menu" :session="session" @close="menu = null" />
  </div>
</template>
