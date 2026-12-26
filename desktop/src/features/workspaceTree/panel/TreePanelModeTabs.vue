<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { usePanelDiff } from '../../diff/page/usePanelDiff'
import { useSidePanel } from '../../sidePanel/useSidePanel'
import { useWorkspaceTree } from '../useWorkspaceTree'

type PanelMode = 'files' | 'changes' | 'history'

const TAB_CLASSES =
  'flex h-7 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-sm px-1.5 text-caption font-medium transition-colors'
const ACTIVE_TAB_CLASSES = 'bg-surface text-ink shadow-seg'
const IDLE_TAB_CLASSES = 'text-muted hover:text-ink'

const { t } = useI18n()
const tree = useWorkspaceTree()
const sidePanel = useSidePanel()
const panelDiff = usePanelDiff()

const activeMode = computed<PanelMode>(() => {
  if (!tree.onlyChanged) return 'files'
  return panelDiff.page.tab.value === 'history' ? 'history' : 'changes'
})

const tabClass = (mode: PanelMode) => [TAB_CLASSES, activeMode.value === mode ? ACTIVE_TAB_CLASSES : IDLE_TAB_CLASSES]

async function selectMode(mode: PanelMode): Promise<void> {
  if (mode === 'files') {
    if (tree.onlyChanged) await sidePanel.toggleOnlyChanged()
    return
  }
  panelDiff.page.tab.value = mode
  if (!tree.onlyChanged) await sidePanel.openDiff()
}
</script>

<template>
  <div
    v-if="tree.hasGit"
    role="tablist"
    :aria-label="t('workspaceTree.modeTabsAria')"
    class="grid shrink-0 grid-cols-3 border-b border-line bg-surface-2/60 p-1"
    data-testid="workspace-tree-mode-tabs"
  >
    <button
      type="button"
      role="tab"
      :aria-selected="activeMode === 'files'"
      :class="tabClass('files')"
      data-testid="workspace-tree-tab-files"
      @click="selectMode('files')"
    >
      <span class="truncate">{{ t('workspaceTree.title') }}</span>
    </button>
    <button
      type="button"
      role="tab"
      :aria-selected="activeMode === 'changes'"
      :class="tabClass('changes')"
      data-testid="diff-tab-changes"
      @click="selectMode('changes')"
    >
      <span class="truncate">{{ t('diffPage.changesTab') }}</span>
      <span
        v-if="tree.changedCount > 0"
        class="shrink-0 rounded-full bg-surface-2 px-1.5 font-mono text-tiny tabular-nums text-muted"
        data-testid="workspace-tree-changed-count"
      >
        {{ tree.changedCount }}
      </span>
    </button>
    <button
      type="button"
      role="tab"
      :aria-selected="activeMode === 'history'"
      :class="tabClass('history')"
      data-testid="diff-tab-history"
      @click="selectMode('history')"
    >
      <span class="truncate">{{ t('diffPage.historyTab') }}</span>
    </button>
  </div>
</template>
