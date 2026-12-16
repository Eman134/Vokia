<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { parseArtifactTabId } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { ICON_STROKE } from './treePanelShared'

const BTN_CLASSES = `relative grid size-8.5 shrink-0 cursor-pointer place-items-center rounded-sm border border-transparent text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
const ACTIVE_BTN_CLASSES = 'border-line bg-accent-soft text-accent'

const { t } = useI18n()
const tree = useWorkspaceTree()
const artifacts = useArtifacts()

const artifactMap = computed(() => new Map(artifacts.documents.map((item) => [item.id, item])))

function openExpandedOn(category: 'arquivos' | 'artefatos'): void {
  tree.setPanelCategory(category)
  tree.setCompact(false)
  if (!tree.pinned) tree.setPinned(true)
}

function tabLabel(key: string): string {
  const artId = parseArtifactTabId(key)
  if (artId) return artifactMap.value.get(artId)?.title ?? artId
  const parts = key.split('/')
  return parts[parts.length - 1] ?? key
}

function tabGlyph(key: string): string {
  const artId = parseArtifactTabId(key)
  if (!artId) return '⌘'
  return artifactMap.value.get(artId)?.kind === 'prototipo' ? '◈' : '▤'
}
</script>

<template>
  <aside
    v-if="tree.visible && tree.compact"
    data-testid="workspace-painel-compact"
    :aria-label="t('workspaceTree.panelTitle')"
    class="flex h-full w-11.5 shrink-0 flex-col items-center gap-1.5 border-l border-line bg-surface py-2"
  >
    <button
      type="button"
      :class="BTN_CLASSES"
      :title="t('workspaceTree.expandPanel')"
      :aria-label="t('workspaceTree.expandPanel')"
      data-testid="workspace-painel-expand"
      @click="tree.setCompact(false)"
    >
      <svg viewBox="0 0 24 24" class="size-4" v-bind="ICON_STROKE" aria-hidden="true">
        <polyline points="15 18 9 12 15 6" />
      </svg>
    </button>

    <div class="my-0.5 h-px w-5.5 bg-line" aria-hidden="true" />

    <button
      type="button"
      :class="[BTN_CLASSES, tree.panelCategory === 'artefatos' ? ACTIVE_BTN_CLASSES : '']"
      :title="t('workspaceTree.artifactsTab')"
      :aria-label="t('workspaceTree.artifactsTab')"
      data-testid="workspace-compact-artifacts"
      @click="openExpandedOn('artefatos')"
    >
      <svg viewBox="0 0 24 24" class="size-4" v-bind="ICON_STROKE" aria-hidden="true">
        <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
        <polyline points="14 2 14 8 20 8" />
      </svg>
      <span
        v-if="artifacts.documents.length > 0"
        class="absolute top-0.5 right-0.5 grid min-w-3.5 place-items-center rounded-full border border-line bg-surface-2 px-0.5 font-mono text-[8.5px] font-bold text-muted"
      >
        {{ artifacts.documents.length }}
      </span>
    </button>

    <button
      type="button"
      :class="[BTN_CLASSES, tree.panelCategory === 'arquivos' ? ACTIVE_BTN_CLASSES : '']"
      :title="t('workspaceTree.filesTab')"
      :aria-label="t('workspaceTree.filesTab')"
      data-testid="workspace-compact-files"
      @click="openExpandedOn('arquivos')"
    >
      <svg viewBox="0 0 24 24" class="size-4" v-bind="ICON_STROKE" aria-hidden="true">
        <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
      </svg>
      <span
        v-if="tree.changedCount > 0"
        class="absolute top-0.5 right-0.5 grid min-w-3.5 place-items-center rounded-full border border-line bg-surface-2 px-0.5 font-mono text-[8.5px] font-bold text-warn"
      >
        {{ tree.changedCount }}
      </span>
    </button>

    <template v-if="tree.openFiles.length > 0">
      <div class="my-0.5 h-px w-5.5 bg-line" aria-hidden="true" />
      <button
        v-for="key in tree.openFiles.slice(0, 6)"
        :key="key"
        type="button"
        :class="[BTN_CLASSES, key === tree.activeFilePath && tree.editorLayout !== 'collapsed' ? ACTIVE_BTN_CLASSES : '']"
        :title="tabLabel(key)"
        :aria-label="tabLabel(key)"
        @click="tree.selectOpenFile(key)"
      >
        <span class="text-caption leading-none">{{ tabGlyph(key) }}</span>
      </button>
    </template>

    <div class="flex-1" />

    <button
      type="button"
      :class="BTN_CLASSES"
      :title="t('workspaceTree.collapseToEdge')"
      :aria-label="t('workspaceTree.collapseToEdge')"
      @click="tree.collapseToEdge()"
    >
      <svg viewBox="0 0 24 24" class="size-3.5" v-bind="ICON_STROKE" aria-hidden="true">
        <polyline points="9 18 15 12 9 6" />
      </svg>
    </button>
  </aside>
</template>
