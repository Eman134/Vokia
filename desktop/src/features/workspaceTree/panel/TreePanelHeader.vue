<script setup lang="ts">
import { RefreshCw } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { usePanelDiff } from '../../diff/page/usePanelDiff'
import { useSidePanel } from '../../sidePanel/useSidePanel'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { ICON_BTN_CLASSES } from './treePanelShared'
import WorkspaceScopeSelector from './WorkspaceScopeSelector.vue'

const { t } = useI18n()
const tree = useWorkspaceTree()
const sidePanel = useSidePanel()
const panelDiff = usePanelDiff()

function refresh(): void {
  void tree.refreshAll()
  if (panelDiff.active) void panelDiff.page.refreshAll()
}
</script>

<template>
  <header class="flex h-9 shrink-0 items-center justify-between gap-1.5 border-b border-line px-2">
    <WorkspaceScopeSelector class="min-w-0 flex-1" />

    <div class="flex shrink-0 items-center gap-0.5">
      <UiTooltip :text="t('workspaceTree.refresh')">
        <button
          type="button"
          :class="ICON_BTN_CLASSES"
          :aria-label="t('workspaceTree.refresh')"
          data-testid="workspace-tree-refresh"
          @click="refresh"
        >
          <UiIcon :icon="RefreshCw" :size="13" />
        </button>
      </UiTooltip>

      <UiCloseButton class="size-6.5!" data-testid="workspace-tree-close" @press="sidePanel.hideSidebar()" />
    </div>
  </header>
</template>
