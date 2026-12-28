<script setup lang="ts">
import { LayoutGrid } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { usePanelDiff } from '../../diff/page/usePanelDiff'
import { useSidePanel } from '../../sidePanel/useSidePanel'
import { useWorkspaceTree } from '../useWorkspaceTree'

type PanelMode = 'panel' | 'files' | 'changes' | 'history'

const TAB_CLASSES =
  'flex h-7 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-sm px-1.5 text-caption font-medium transition-colors'
const ACTIVE_TAB_CLASSES = 'bg-surface text-ink shadow-seg'
const IDLE_TAB_CLASSES = 'text-muted hover:text-ink'

const { t } = useI18n()
const tree = useWorkspaceTree()
const sidePanel = useSidePanel()
const panelDiff = usePanelDiff()

const activeMode = computed<PanelMode>(() => {
  if (sidePanel.choosing || !tree.available) return 'panel'
  if (!tree.onlyChanged) return 'files'
  return panelDiff.page.tab.value === 'history' ? 'history' : 'changes'
})

const tabClass = (mode: PanelMode) => [TAB_CLASSES, activeMode.value === mode ? ACTIVE_TAB_CLASSES : IDLE_TAB_CLASSES]

async function selectMode(mode: PanelMode): Promise<void> {
  if (mode === 'panel') {
    sidePanel.choose()
    return
  }
  sidePanel.choosing = false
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
    role="tablist"
    :aria-label="t('workspaceTree.modeTabsAria')"
    class="flex shrink-0 items-center gap-0.5 border-b border-line bg-surface-2/60 p-1"
    data-testid="workspace-tree-mode-tabs"
  >
    <UiTooltip :text="t('sidePanel.choose')">
      <button
        type="button"
        role="tab"
        :aria-selected="activeMode === 'panel'"
        :aria-label="t('sidePanel.choose')"
        :class="[tabClass('panel'), 'w-7 shrink-0 px-0']"
        data-testid="workspace-tree-tab-panel"
        @click="selectMode('panel')"
      >
        <UiIcon :icon="LayoutGrid" :size="13" />
      </button>
    </UiTooltip>
    <button
      v-if="tree.available"
      type="button"
      role="tab"
      :aria-selected="activeMode === 'files'"
      :class="[tabClass('files'), 'flex-1']"
      data-testid="workspace-tree-tab-files"
      @click="selectMode('files')"
    >
      <span class="truncate">{{ t('workspaceTree.title') }}</span>
    </button>
    <button
      v-if="tree.hasGit"
      type="button"
      role="tab"
      :aria-selected="activeMode === 'changes'"
      :class="[tabClass('changes'), 'flex-1']"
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
      v-if="tree.hasGit"
      type="button"
      role="tab"
      :aria-selected="activeMode === 'history'"
      :class="[tabClass('history'), 'flex-1']"
      data-testid="diff-tab-history"
      @click="selectMode('history')"
    >
      <span class="truncate">{{ t('diffPage.historyTab') }}</span>
    </button>
  </div>
</template>
