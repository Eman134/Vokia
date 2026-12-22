<script setup lang="ts">
import { Minus, PanelRight, Plus } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { useSidePanel } from '../../features/sidePanel/useSidePanel'
import { usePtyTerminals } from '../../features/terminal/usePtyTerminals'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { TOOL_ACTIVE_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'

const LAYOUT_MODES = [
  { mode: 'auto', labelKey: 'terminal.workspace.layoutAuto' },
  { mode: 'columns', labelKey: 'terminal.workspace.layoutColumns' },
] as const
const LAYOUT_BUTTON_CLASSES = `h-7 cursor-pointer rounded-sm px-2 text-tiny font-medium transition-colors max-md:hidden ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const terminals = usePtyTerminals()
const panel = useSidePanel()
</script>

<template>
  <button
    type="button"
    data-terminal-launcher
    :class="`inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm border border-ink bg-ink px-2 text-tiny font-medium text-bg transition-opacity hover:opacity-90 ${INK_FOCUS_CLASSES}`"
    @click="terminals.openPalette($event.currentTarget as HTMLElement)"
  >
    <UiIcon :icon="Plus" :size="12" />
    <span class="max-sm:hidden">{{ t('terminal.workspace.newTerminal') }}</span>
  </button>
  <button
    v-for="layout in LAYOUT_MODES"
    :key="layout.mode"
    type="button"
    :class="[LAYOUT_BUTTON_CLASSES, terminals.layoutMode === layout.mode ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES]"
    @click="terminals.setLayoutMode(layout.mode)"
  >
    {{ t(layout.labelKey) }}
  </button>
  <button
    type="button"
    :class="`inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm px-2 text-tiny font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
    :title="t('terminal.workspace.dock')"
    data-testid="terminal-move-to-panel"
    @click="panel.openTerminal()"
  >
    <UiIcon :icon="PanelRight" :size="13" />
    <span class="max-sm:hidden">{{ t('terminal.workspace.dock') }}</span>
  </button>
  <button
    type="button"
    :class="`grid size-7 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
    :aria-label="t('terminal.workspace.minimize')"
    :title="t('terminal.workspace.minimize')"
    @click="terminals.closeWorkspace()"
  >
    <UiIcon :icon="Minus" :size="13" />
  </button>
  <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
</template>
