<script setup lang="ts">
import { computed, inject, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { moveFocusInContainer } from '../../../ui/keyboardNav'
import UiIcon from '../../../ui/UiIcon.vue'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { fileIconSpec, splitFileName } from '../filePresentation'
import { isArtifactTabKey, parseArtifactTabId } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { focusedNavPath, isListNavKey, OPEN_ARTIFACT_CONTEXT_MENU, OPEN_TREE_CONTEXT_MENU, STATUS_BADGE } from './treePanelShared'

const { t } = useI18n()
const tree = useWorkspaceTree()
const artifacts = useArtifacts()
const openContextMenu = inject(OPEN_TREE_CONTEXT_MENU)
const openArtifactContextMenu = inject(OPEN_ARTIFACT_CONTEXT_MENU)
const list = ref<HTMLElement>()

const artifactById = computed(() => new Map(artifacts.documents.map((item) => [item.id, item])))
const isShown = (path: string) => path === tree.activeFilePath && tree.editorLayout !== 'collapsed'

function artifactOf(key: string) {
  const id = parseArtifactTabId(key)
  return id ? artifactById.value.get(id) ?? null : null
}

function openMenu(event: MouseEvent, path: string): void {
  const artifact = artifactOf(path)
  if (artifact) openArtifactContextMenu?.(event, artifact)
  else openContextMenu?.(event, { path, isDir: false })
}

function startItemDrag(key: string, event: PointerEvent): void {
  const id = parseArtifactTabId(key)
  if (id) {
    tree.startArtifactDrag(id, artifactById.value.get(id)?.title ?? id, event)
    return
  }
  tree.startFileDrag(key, event)
}

function onKeydown(event: KeyboardEvent, path: string): void {
  if (isListNavKey(event.key)) {
    if (!moveFocusInContainer(list.value, '[data-open-editor-item]', event.key, event.currentTarget as HTMLElement, { wrap: false })) return
    event.preventDefault()
    const focused = focusedNavPath()
    if (focused) void tree.openFromTree(focused)
    return
  }
  if (event.key !== 'Delete') return
  event.preventDefault()
  void tree.closeOpenFile(path)
}
</script>

<template>
  <div v-if="tree.openFiles.length > 0" data-testid="workspace-open-editors" class="shrink-0 border-b border-line bg-paper/60 px-2 py-1.5">
    <div class="mb-1 flex items-center justify-between gap-1 px-1">
      <span class="text-[11px] font-semibold uppercase tracking-wide text-muted">{{ t('workspaceTree.openEditors') }} ({{ tree.openFiles.length }})</span>
      <button
        v-if="tree.editorLayout === 'collapsed'"
        type="button"
        data-testid="workspace-restore-editor"
        class="cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny font-medium text-accent hover:bg-hover"
        @click="tree.setEditorLayout('split')"
      >
        {{ t('workspaceTree.restoreEditor') }}
      </button>
    </div>
    <ul ref="list" role="listbox" :aria-label="t('workspaceTree.openEditors')" class="flex max-h-32 flex-col gap-0.5 overflow-y-auto">
      <li
        v-for="path in tree.openFiles"
        :key="path"
        role="option"
        :aria-selected="isShown(path)"
        class="group flex items-center justify-between gap-1 rounded-sm px-1.5 py-1 text-caption transition-colors"
        :class="isShown(path) ? 'bg-accent-soft font-medium text-ink' : 'text-muted hover:bg-hover hover:text-ink'"
        @contextmenu.prevent="openMenu($event, path)"
      >
        <button
          type="button"
          data-open-editor-item
          :data-nav-path="path"
          class="flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 rounded-sm text-left focus-visible:outline-2 focus-visible:outline-ink-pen"
          :title="artifactOf(path)?.title ?? path"
          @click="tree.consumeSuppressedClick() || tree.openFromTree(path)"
          @pointerdown="startItemDrag(path, $event)"
          @keydown="onKeydown($event, path)"
        >
          <span v-if="isArtifactTabKey(path)" :class="artifactOf(path)?.kind === 'prototipo' ? 'shrink-0 text-accent' : 'shrink-0 text-muted'" aria-hidden="true">
            {{ artifactOf(path)?.kind === 'prototipo' ? '◈' : '▤' }}
          </span>
          <UiIcon v-else :path="fileIconSpec(path).path" :size="13" :class="['shrink-0', fileIconSpec(path).colorClass]" />
          <span v-if="isArtifactTabKey(path)" class="min-w-0 flex-1 truncate text-[11.5px]">
            {{ artifactOf(path)?.title ?? parseArtifactTabId(path) }}
          </span>
          <span v-else class="flex min-w-0 flex-1 items-baseline font-mono text-[11px]">
            <span class="min-w-0 truncate">{{ splitFileName(path).stem }}</span>
            <span v-if="splitFileName(path).ext" class="shrink-0">{{ splitFileName(path).ext }}</span>
          </span>
          <span v-if="tree.gitStatusByPath.get(path)" class="shrink-0 font-mono text-[10px] font-bold" :class="STATUS_BADGE[tree.gitStatusByPath.get(path)!].className">
            {{ STATUS_BADGE[tree.gitStatusByPath.get(path)!].letter }}
          </span>
          <span v-if="tree.dirtyFiles.has(path)" class="size-1.5 shrink-0 rounded-full bg-accent" aria-hidden="true" />
        </button>
        <button
          type="button"
          class="grid size-4 shrink-0 cursor-pointer place-items-center rounded-sm text-faint opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100"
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
</template>
