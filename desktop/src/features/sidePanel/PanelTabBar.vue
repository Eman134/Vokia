<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../../ui/handDrawn'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useArtifacts } from '../artifacts/useArtifacts'
import EditorTabMenu, { type TabMenuAnchor } from '../workspaceTree/editorPane/EditorTabMenu.vue'
import { ICON_BUTTON_CLASSES, ICONS, STATUS_BADGE } from '../workspaceTree/editorPane/editorPaneStyle'
import type { EditorSession } from '../workspaceTree/editorPane/useEditorSession'
import { attachFileDragPreview } from '../workspaceTree/filePresentation'
import { panelTabKind } from '../workspaceTree/store/panelTabs'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { describeTab } from './tabDescriptor'
import { useSidePanel } from './useSidePanel'

const PLUS_ICON = 'M8 3v10M3 8h10'

const MENU_WIDTH_PX = 220
const MENU_HEIGHT_PX = 340
const MENU_EDGE_PX = 8
const FOCUS_KEYS = new Set(['ArrowLeft', 'ArrowRight', 'Home', 'End'])
const TAB_CLASSES = 'group relative flex h-8 max-w-[200px] shrink-0 items-center gap-1.5 rounded-t-sm px-2.5 text-caption transition-colors'

defineProps<{ session: EditorSession }>()

const { t } = useI18n()
const tree = useWorkspaceTree()
const panel = useSidePanel()
const artifacts = useArtifacts()
const tabs = computed(() => tree.openFiles.map((key) => ({ key, ...describeTab(key, artifacts.documents) })))
const expanded = computed(() => tree.editorLayout === 'full')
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

// Arquivo de outro worktree mostra de onde veio; o status do git é o da raiz em foco.
function foreignRoot(key: string): string | null {
  const root = tree.tabRoots[key]
  return root && root !== tree.activeRoot ? (root.split(/[\\/]/).pop() ?? root) : null
}

function gitStatusOf(key: string) {
  return foreignRoot(key) ? undefined : tree.gitStatusByPath.get(key)
}

// O menu se encaixa dentro da janela mesmo quando aberto perto da borda.
function openMenu(event: MouseEvent, path: string): void {
  if (panelTabKind(path) !== 'file') return
  menu.value = {
    path,
    x: Math.max(MENU_EDGE_PX, Math.min(event.clientX, window.innerWidth - MENU_WIDTH_PX)),
    y: Math.max(MENU_EDGE_PX, Math.min(event.clientY, window.innerHeight - MENU_HEIGHT_PX)),
  }
}

// Só arquivo é arrastado para fora (vira anexo); as demais abas apenas se reordenam.
function onDragStart(event: DragEvent, path: string): void {
  draggingPath.value = path
  if (panelTabKind(path) !== 'file') return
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

const isActive = (path: string) => !panel.choosing && path === tree.activeFilePath

function select(path: string): void {
  panel.choosing = false
  void tree.selectOpenFile(path)
}

function tabClasses(path: string): string[] {
  return [
    TAB_CLASSES,
    isActive(path) ? 'bg-surface font-medium text-ink' : 'text-muted hover:bg-hover hover:text-ink',
    tree.previewFilePath === path ? 'italic' : '',
    dragOverPath.value === path ? 'ring-1 ring-accent bg-accent-soft/40' : '',
  ]
}
</script>

<template>
  <div class="flex h-9 shrink-0 items-center justify-between gap-1 border-b border-line bg-paper px-1.5">
    <div ref="tablist" role="tablist" :class="`flex min-w-0 flex-1 items-center gap-0.5 overflow-x-auto ${HIDDEN_SCROLLBAR_CLASSES}`">
      <div
        v-for="tab in tabs"
        :key="tab.key"
        draggable="true"
        :class="tabClasses(tab.key)"
        :data-testid="`panel-tab-${tab.kind}`"
        @dblclick="tree.keepFileOpen(tab.key)"
        @dragstart="onDragStart($event, tab.key)"
        @dragover.prevent="onDragOver($event, tab.key)"
        @dragleave="dragOverPath === tab.key && (dragOverPath = null)"
        @drop.prevent="onDrop(tab.key)"
        @dragend="onDragEnd"
        @contextmenu.prevent="openMenu($event, tab.key)"
        @auxclick.middle.prevent="tree.closeOpenFile(tab.key)"
      >
        <button
          type="button"
          role="tab"
          :aria-selected="isActive(tab.key)"
          :title="tab.title"
          :class="`flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 text-left ${INK_FOCUS_CLASSES}`"
          @click="select(tab.key)"
          @keydown="onTabKeydown($event, tab.key)"
        >
          <UiIcon :path="tab.iconPath" :size="13" :class="['shrink-0', tab.iconClass]" />
          <span class="flex min-w-0 flex-1 items-baseline text-small" :class="tab.kind === 'file' ? 'font-mono' : ''">
            <span class="min-w-0 truncate">{{ tab.stem }}</span>
            <span v-if="tab.ext" class="shrink-0">{{ tab.ext }}</span>
          </span>
          <span v-if="foreignRoot(tab.key)" class="max-w-24 shrink-0 truncate font-mono text-micro text-faint">{{ foreignRoot(tab.key) }}</span>
          <UiIcon v-if="tree.pinnedFiles.has(tab.key)" :path="ICONS.pin" :size="11" class="shrink-0 text-accent" />
          <span v-if="gitStatusOf(tab.key)" class="shrink-0 font-mono text-micro font-bold" :class="STATUS_BADGE[gitStatusOf(tab.key)!].className">
            {{ STATUS_BADGE[gitStatusOf(tab.key)!].letter }}
          </span>
        </button>
        <button
          type="button"
          :aria-label="t('workspaceTree.closeTab')"
          :title="t('workspaceTree.closeTab')"
          :class="`relative grid size-4.5 shrink-0 cursor-pointer place-items-center rounded-sm text-faint transition-opacity hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click.stop="tree.closeOpenFile(tab.key)"
        >
          <span
            v-if="tree.dirtyFiles.has(tab.key)"
            class="size-2 rounded-full bg-surface ring-1 ring-ink/35 transition-opacity group-hover:opacity-0"
            data-testid="editor-tab-dirty"
            aria-hidden="true"
          />
          <UiIcon
            :path="ICONS.close"
            :size="10"
            :class="tree.dirtyFiles.has(tab.key) ? 'absolute opacity-0 transition-opacity group-hover:opacity-100' : 'opacity-60 transition-opacity group-hover:opacity-100'"
          />
        </button>
        <UiHandLine :class="[HAND_MARK_CLASSES, 'bottom-0 left-1.5 w-[calc(100%-0.75rem)] text-ink-pen!', handReveal(isActive(tab.key))]" />
      </div>
      <UiTooltip :text="t('sidePanel.newTab')">
        <button
          type="button"
          data-testid="panel-new-tab"
          :aria-label="t('sidePanel.newTab')"
          :aria-pressed="panel.choosing"
          :class="ICON_BUTTON_CLASSES"
          @click="panel.choose()"
        >
          <UiIcon :path="PLUS_ICON" :size="13" />
        </button>
      </UiTooltip>
    </div>

    <div class="flex shrink-0 items-center gap-0.5 pl-1">
      <UiTooltip v-if="tree.openFiles.length > 0" :text="expanded ? t('sidePanel.restore') : t('sidePanel.expand')">
        <button
          type="button"
          :data-testid="expanded ? 'editor-layout-split' : 'editor-layout-full'"
          :aria-label="expanded ? t('sidePanel.restore') : t('sidePanel.expand')"
          :class="ICON_BUTTON_CLASSES"
          @click="panel.toggleExpanded()"
        >
          <UiIcon :path="expanded ? ICONS.split : ICONS.full" :size="13" />
        </button>
      </UiTooltip>
      <UiTooltip :text="t('sidePanel.hide')">
        <button
          type="button"
          data-testid="editor-layout-collapse"
          :aria-label="t('sidePanel.hide')"
          :class="ICON_BUTTON_CLASSES"
          @click="panel.hide()"
        >
          <UiIcon :path="ICONS.collapse" :size="13" />
        </button>
      </UiTooltip>
    </div>
    <EditorTabMenu v-if="menu" :anchor="menu" :session="session" @close="menu = null" />
  </div>
</template>
