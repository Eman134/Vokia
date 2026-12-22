<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { ICON_BTN_ACTIVE_CLASSES, ICON_BTN_CLASSES, ICON_STROKE } from './treePanelShared'

const { t } = useI18n()
const tree = useWorkspaceTree()
</script>

<template>
  <button
    type="button"
    class="shrink-0 gap-1"
    :class="[ICON_BTN_CLASSES, tree.onlyChanged ? ICON_BTN_ACTIVE_CLASSES : '', tree.changedCount > 0 ? 'w-auto! px-1.5' : '']"
    :title="t('workspaceTree.onlyChanged')"
    :aria-label="t('workspaceTree.onlyChanged')"
    :aria-pressed="tree.onlyChanged"
    data-testid="workspace-tree-only-changed"
    @click="tree.onlyChanged = !tree.onlyChanged"
  >
    <svg viewBox="0 0 16 16" class="size-3.5" v-bind="ICON_STROKE" aria-hidden="true">
      <circle cx="5" cy="4" r="1.5" />
      <circle cx="11" cy="12" r="1.5" />
      <path d="M5 5.5v7M11 10.5V6a2 2 0 0 0-2-2H7" />
    </svg>
    <span v-if="tree.changedCount > 0" class="font-mono text-tiny font-semibold text-warn" data-testid="workspace-tree-changed-count">{{ tree.changedCount }}</span>
  </button>
</template>
