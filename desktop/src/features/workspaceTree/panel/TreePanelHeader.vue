<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { ICON_BTN_ACTIVE_CLASSES, ICON_BTN_CLASSES, ICON_STROKE } from './treePanelShared'

const { t } = useI18n()
const tree = useWorkspaceTree()
</script>

<template>
  <header class="flex h-10 shrink-0 items-center justify-between gap-2 border-b border-line px-3">
    <div class="flex min-w-0 items-center gap-1.5">
      <span class="truncate text-caption font-semibold text-ink">{{ t('workspaceTree.panelTitle') }}</span>
      <span v-if="tree.panelCategory === 'arquivos' && tree.changedCount > 0" class="rounded-full bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn">
        {{ tree.changedCount }}
      </span>
    </div>

    <div class="flex shrink-0 items-center gap-0.5">
      <button
        v-if="tree.panelCategory === 'arquivos' && tree.hasGit"
        type="button"
        class="relative"
        :class="[ICON_BTN_CLASSES, tree.onlyChanged ? ICON_BTN_ACTIVE_CLASSES : '']"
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
        <span
          v-if="tree.changedCount > 0"
          class="absolute right-0.5 top-0.5 size-1.5 rounded-full bg-danger"
          data-testid="workspace-tree-diff-dot"
          aria-hidden="true"
        />
      </button>

      <button
        type="button"
        :class="ICON_BTN_CLASSES"
        :title="t('workspaceTree.compactPanel')"
        :aria-label="t('workspaceTree.compactPanel')"
        data-testid="workspace-tree-compact"
        @click="tree.setCompact(true)"
      >
        <svg viewBox="0 0 24 24" class="size-3.5" v-bind="ICON_STROKE" aria-hidden="true">
          <polyline points="9 18 15 12 9 6" />
        </svg>
      </button>

      <button type="button" :class="ICON_BTN_CLASSES" :title="t('workspaceTree.refresh')" :aria-label="t('workspaceTree.refresh')" data-testid="workspace-tree-refresh" @click="tree.refreshAll()">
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
