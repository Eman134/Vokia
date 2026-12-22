<script setup lang="ts">
import { SlidersHorizontal } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useShellLayout, type ShellToggle } from '../useShellLayout'
import PagesPlacementOptions from './PagesPlacementOptions.vue'
import { TOOL_ACTIVE_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'
import { useFilesPanelToggle } from './useFilesPanelToggle'
import { useTopBarPopover } from './useTopBarPopover'

const VIEW_TOGGLES: readonly { key: ShellToggle; labelKey: string }[] = [
  { key: 'showBreadcrumb', labelKey: 'app.topBar.toggleBreadcrumb' },
  { key: 'showPageTitle', labelKey: 'app.topBar.togglePageTitle' },
  { key: 'showActionBar', labelKey: 'app.topBar.toggleActionBar' },
]
const CHECKBOX_CLASSES = 'size-3.5 cursor-pointer accent-accent disabled:cursor-not-allowed'

const { t } = useI18n()
const shellLayout = useShellLayout()
const menu = useTopBarPopover()
const filesPanel = useFilesPanelToggle()
</script>

<template>
  <div :ref="menu.root" class="relative" @keydown.esc="menu.onEscape">
    <UiTooltip :text="t('app.topBar.viewSettings')">
      <button
        :ref="menu.trigger"
        type="button"
        data-testid="topbar-view-settings"
        :aria-label="t('app.topBar.viewSettings')"
        :aria-expanded="menu.open.value"
        :class="['grid size-7 cursor-pointer place-items-center rounded-sm transition-colors', menu.open.value ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES, INK_FOCUS_CLASSES]"
        @click="menu.toggle"
      >
        <UiIcon :icon="SlidersHorizontal" :size="14" />
      </button>
    </UiTooltip>
    <div
      v-if="menu.open.value"
      role="dialog"
      :aria-label="t('app.topBar.viewSettingsTitle')"
      data-testid="topbar-view-settings-popover"
      class="absolute right-0 top-full z-50 mt-1.5 flex max-h-[calc(100vh-4rem)] w-64 flex-col gap-1 overflow-y-auto rounded-md border border-line bg-surface p-2.5 shadow-paper"
    >
      <p class="px-1.5 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">{{ t('app.topBar.viewSettingsTitle') }}</p>
      <label class="mb-1 flex cursor-pointer items-center justify-between gap-2 rounded-sm border border-line bg-surface-2/60 px-1.5 py-1.5 text-small font-medium text-ink hover:bg-hover">
        <span>{{ t('app.topBar.focusMode') }}</span>
        <input
          type="checkbox"
          data-testid="topbar-focus-mode-toggle"
          :class="CHECKBOX_CLASSES"
          :checked="shellLayout.isFocusMode"
          @change="shellLayout.toggleFocusMode()"
        />
      </label>
      <label class="flex cursor-pointer items-center justify-between gap-2 rounded-sm px-1.5 py-1 text-small text-ink hover:bg-hover has-disabled:cursor-not-allowed has-disabled:opacity-50">
        <span>{{ t('app.topBar.toggleSidePanel') }}</span>
        <input
          type="checkbox"
          data-testid="topbar-side-panel-toggle"
          :class="CHECKBOX_CLASSES"
          :checked="filesPanel.shown.value"
          :disabled="!filesPanel.available.value"
          @change="filesPanel.toggle()"
        />
      </label>
      <label
        v-for="item in VIEW_TOGGLES"
        :key="item.key"
        class="flex cursor-pointer items-center justify-between gap-2 rounded-sm px-1.5 py-1 text-small text-ink hover:bg-hover"
      >
        <span>{{ t(item.labelKey) }}</span>
        <input type="checkbox" :class="CHECKBOX_CLASSES" :checked="shellLayout[item.key]" @change="shellLayout.toggle(item.key)" />
      </label>
      <div class="mt-1 border-t border-line">
        <PagesPlacementOptions />
      </div>
      <div class="mt-1 border-t border-line pt-1.5">
        <button
          type="button"
          :class="`w-full cursor-pointer rounded-sm px-1.5 py-1 text-left text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="shellLayout.reset()"
        >
          {{ t('app.topBar.resetDefaults') }}
        </button>
      </div>
    </div>
  </div>
</template>
