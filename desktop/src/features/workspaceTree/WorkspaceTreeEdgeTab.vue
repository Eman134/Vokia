<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useWorkspaceTree } from './useWorkspaceTree'

const { t } = useI18n()
const tree = useWorkspaceTree()
</script>

<template>
  <button
    v-if="tree.available && !tree.visible"
    type="button"
    :aria-label="t('workspaceTree.toggleLabel')"
    :title="t('workspaceTree.toggleLabel')"
    data-testid="workspace-tree-edge-tab"
    :class="[
      'group fixed right-0 top-1/2 z-35 flex -translate-y-1/2 translate-x-2 cursor-pointer flex-col items-center gap-1.5 rounded-l-md border border-r-0 border-line bg-surface/85 px-1.5 py-2.5 text-muted opacity-55 shadow-paper backdrop-blur-xs transition-all duration-150 hover:translate-x-0 hover:bg-surface hover:text-ink hover:opacity-100',
      INK_FOCUS_CLASSES,
    ]"
    @click="tree.toggleOpen"
  >
    <svg
      viewBox="0 0 16 16"
      class="size-4 shrink-0"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.3 1.5h4.7A1.5 1.5 0 0 1 14 6v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12z" />
    </svg>
    <span
      v-if="tree.changedCount > 0"
      class="inline-flex min-w-4 items-center justify-center rounded-full bg-warn/20 px-1 font-mono text-tiny font-semibold text-warn"
    >
      {{ tree.changedCount }}
    </span>
  </button>
</template>
