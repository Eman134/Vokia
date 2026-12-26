<script setup lang="ts">
import { Columns2, LayoutGrid, Minus, PanelRight, Plus } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { useSidePanel } from '../../features/sidePanel/useSidePanel'
import { usePtyTerminals } from '../../features/terminal/usePtyTerminals'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'

const LAYOUT_MODES = [
  { mode: 'auto', labelKey: 'terminal.workspace.layoutAuto', icon: LayoutGrid },
  { mode: 'columns', labelKey: 'terminal.workspace.layoutColumns', icon: Columns2 },
] as const
const SEGMENT_BUTTON_CLASSES = `grid size-6 shrink-0 cursor-pointer place-items-center rounded-sm transition-colors ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const terminals = usePtyTerminals()
const panel = useSidePanel()
</script>

<template>
  <UiTooltip :text="t('terminal.workspace.newTerminal')">
    <button
      type="button"
      data-terminal-launcher
      :aria-label="t('terminal.workspace.newTerminal')"
      :class="`inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 whitespace-nowrap rounded-sm border border-ink bg-ink px-2 text-tiny font-medium text-bg transition-opacity hover:opacity-90 max-md:px-1.5 ${INK_FOCUS_CLASSES}`"
      @click="terminals.openPalette($event.currentTarget as HTMLElement)"
    >
      <UiIcon :icon="Plus" :size="13" />
      <span class="max-md:hidden">{{ t('terminal.workspace.newTerminal') }}</span>
    </button>
  </UiTooltip>
  <div
    role="group"
    :aria-label="t('terminal.workspace.title')"
    class="ml-0.5 inline-flex h-7 shrink-0 items-center gap-0.5 rounded-sm bg-surface-2 p-0.5"
  >
    <UiTooltip v-for="layout in LAYOUT_MODES" :key="layout.mode" :text="t(layout.labelKey)">
      <button
        type="button"
        :aria-label="t(layout.labelKey)"
        :aria-pressed="terminals.layoutMode === layout.mode"
        :class="[
          SEGMENT_BUTTON_CLASSES,
          terminals.layoutMode === layout.mode ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink',
        ]"
        @click="terminals.setLayoutMode(layout.mode)"
      >
        <UiIcon :icon="layout.icon" :size="13" />
      </button>
    </UiTooltip>
  </div>
  <UiTooltip :text="t('terminal.workspace.dock')">
    <button
      type="button"
      data-testid="terminal-move-to-panel"
      :aria-label="t('terminal.workspace.dock')"
      :class="[TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES]"
      @click="panel.openTerminal()"
    >
      <UiIcon :icon="PanelRight" :size="14" />
    </button>
  </UiTooltip>
  <UiTooltip :text="t('terminal.workspace.minimize')">
    <button
      type="button"
      :aria-label="t('terminal.workspace.minimize')"
      :class="[TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES]"
      @click="terminals.closeWorkspace()"
    >
      <UiIcon :icon="Minus" :size="14" />
    </button>
  </UiTooltip>
  <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
</template>
