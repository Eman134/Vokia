<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { useWorkspaceTree } from '../useWorkspaceTree'
import OnlyChangedToggle from './OnlyChangedToggle.vue'
import { ICON_BTN_ACTIVE_CLASSES, ICON_BTN_CLASSES, ICON_STROKE } from './treePanelShared'
import WorkspaceScopeSelector from './WorkspaceScopeSelector.vue'

const { t } = useI18n()
const tree = useWorkspaceTree()
</script>

<template>
  <header class="flex h-9 shrink-0 items-center justify-between gap-1.5 border-b border-line px-2">
    <WorkspaceScopeSelector class="min-w-0 flex-1" />

    <div class="flex shrink-0 items-center gap-0.5">
      <OnlyChangedToggle v-if="tree.hasGit" />

      <button
        type="button"
        :class="ICON_BTN_CLASSES"
        :title="t('workspaceTree.refresh')"
        :aria-label="t('workspaceTree.refresh')"
        data-testid="workspace-tree-refresh"
        @click="tree.refreshAll()"
      >
        <svg viewBox="0 0 16 16" class="size-3.5" v-bind="ICON_STROKE" aria-hidden="true">
          <path d="M13.5 8a5.5 5.5 0 1 1-1.4-3.7" />
          <path d="M13.5 2.5v3h-3" />
        </svg>
      </button>

      <button
        type="button"
        :class="[ICON_BTN_CLASSES, tree.pinned ? ICON_BTN_ACTIVE_CLASSES : '']"
        :title="tree.pinned ? t('workspaceTree.unpin') : t('workspaceTree.pin')"
        :aria-label="tree.pinned ? t('workspaceTree.unpin') : t('workspaceTree.pin')"
        :aria-pressed="tree.pinned"
        data-testid="workspace-tree-pin"
        @click="tree.setPinned(!tree.pinned)"
      >
        <svg viewBox="0 0 16 16" class="size-3.5" v-bind="ICON_STROKE" aria-hidden="true">
          <path d="M9.5 2.5 13.5 6.5l-1.5 1-2.5-.5L7 9.5l.5 2.5-1 1L4 10.5 2 14l3.5-2L3 9.5l1-1 2.5.5L9 6.5l-.5-2.5z" />
        </svg>
      </button>

      <UiCloseButton v-if="!tree.pinned" class="size-6.5!" data-testid="workspace-tree-close" @press="tree.closePopup" />
    </div>
  </header>
</template>
