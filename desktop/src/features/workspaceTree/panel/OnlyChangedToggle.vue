<script setup lang="ts">
import { GitBranch } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { ICON_BTN_ACTIVE_CLASSES, ICON_BTN_CLASSES } from './treePanelShared'

const { t } = useI18n()
const tree = useWorkspaceTree()
</script>

<template>
  <UiTooltip :text="t('workspaceTree.onlyChanged')">
    <button
      type="button"
      class="shrink-0 gap-1"
      :class="[ICON_BTN_CLASSES, tree.onlyChanged ? ICON_BTN_ACTIVE_CLASSES : '', tree.changedCount > 0 ? 'w-auto! px-1.5' : '']"
      :aria-label="t('workspaceTree.onlyChanged')"
      :aria-pressed="tree.onlyChanged"
      data-testid="workspace-tree-only-changed"
      @click="tree.onlyChanged = !tree.onlyChanged"
    >
      <UiIcon :icon="GitBranch" :size="13" />
      <span v-if="tree.changedCount > 0" class="font-mono text-tiny font-semibold text-warn-text" data-testid="workspace-tree-changed-count">{{ tree.changedCount }}</span>
    </button>
  </UiTooltip>
</template>
