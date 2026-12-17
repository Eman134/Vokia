<script setup lang="ts">
import { Code2, Download, History, Layers, Minus, Play, Plus, SlidersHorizontal, SquarePlus } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { DEVICE_PRESETS } from './prototypeTypes'
import { usePrototypeEditor, ZOOM_STEP, type PrototypePanel, type PrototypeTool } from './usePrototypeEditor'

const ICON_BUTTON_CLASSES = 'grid size-7 shrink-0 cursor-pointer place-items-center rounded-full transition-colors'
const TEXT_BUTTON_CLASSES = 'h-7 shrink-0 cursor-pointer rounded-full px-2.5 text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink'
const ACTIVE_CLASSES = 'bg-accent-soft text-accent'
const IDLE_CLASSES = 'text-muted hover:bg-hover hover:text-ink'
const SEPARATOR_CLASSES = 'mx-0.5 h-4 w-px shrink-0 bg-line'
const MENU_CLASSES = 'absolute bottom-full left-0 z-30 mb-3 flex w-44 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper'

const { t } = useI18n()
const editor = usePrototypeEditor()
const menuRoot = ref<HTMLElement>()
const menuTrigger = ref<HTMLElement>()
const addMenu = usePopoverMenu(menuRoot, menuTrigger)

const TOOLS: ReadonlyArray<{ id: PrototypeTool; titleKey: string; testId?: string }> = [
  { id: 'interact', titleKey: 'prototype.toolInteract', testId: 'prototype-tool-interact' },
  { id: 'pan', titleKey: 'prototype.toolPan' },
]
const PANELS: ReadonlyArray<{ id: PrototypePanel; titleKey: string; icon: typeof Layers }> = [
  { id: 'layers', titleKey: 'prototype.layersTitle', icon: Layers },
  { id: 'history', titleKey: 'prototype.history.title', icon: History },
]
const ACTIONS: ReadonlyArray<{ id: 'copyHtml' | 'createCard' | 'exportHtml'; titleKey: string; icon: typeof Layers; testId: string }> = [
  { id: 'copyHtml', titleKey: 'prototype.copyHtml', icon: Code2, testId: 'prototype-copy-html' },
  { id: 'createCard', titleKey: 'prototype.createCard', icon: SquarePlus, testId: 'prototype-create-card' },
  { id: 'exportHtml', titleKey: 'prototype.export', icon: Download, testId: 'prototype-export' },
]
const PAN_ICON_PATH = 'M18 11V6a2 2 0 0 0-4 0v4M14 10V4a2 2 0 0 0-4 0v6M10 10.5V6a2 2 0 0 0-4 0v8l-2-2a2 2 0 0 0-2.8 2.8L7 21h9a6 6 0 0 0 6-6v-5a2 2 0 1 0-4 0'

const zoomPercent = computed(() => Math.round(editor.zoom * 100))

function toggleClasses(on: boolean): string {
  return on ? ACTIVE_CLASSES : IDLE_CLASSES
}

function addFrame(preset: (typeof DEVICE_PRESETS)[number]): void {
  addMenu.open.value = false
  editor.actions?.addFrame(preset)
}
</script>

<template>
  <div class="flex min-w-0 shrink-0 items-center gap-0.5" data-testid="action-bar-prototype-tools" @keydown.escape="addMenu.onEscape">
    <button
      v-for="item in TOOLS"
      :key="item.id"
      type="button"
      :class="[ICON_BUTTON_CLASSES, toggleClasses(editor.tool === item.id), INK_FOCUS_CLASSES]"
      :title="t(item.titleKey)"
      :aria-label="t(item.titleKey)"
      :aria-pressed="editor.tool === item.id"
      :data-testid="item.testId"
      @click="editor.setTool(item.id)"
    >
      <UiIcon v-if="item.id === 'interact'" :icon="Play" :size="13.5" />
      <svg v-else viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2"><path :d="PAN_ICON_PATH" /></svg>
    </button>

    <span :class="SEPARATOR_CLASSES" aria-hidden="true" />

    <button type="button" :class="[ICON_BUTTON_CLASSES, IDLE_CLASSES, INK_FOCUS_CLASSES]" :title="t('prototype.zoomOut')" :aria-label="t('prototype.zoomOut')" @click="editor.zoomBy(-ZOOM_STEP)">
      <UiIcon :icon="Minus" :size="13" />
    </button>
    <button
      type="button"
      class="h-7 min-w-11 shrink-0 cursor-pointer rounded-full px-1 font-mono text-[11px] text-muted tabular-nums hover:bg-hover hover:text-ink"
      :class="INK_FOCUS_CLASSES"
      :title="t('prototype.resetCamera')"
      @click="editor.actions?.resetCamera()"
    >
      {{ zoomPercent }}%
    </button>
    <button type="button" :class="[ICON_BUTTON_CLASSES, IDLE_CLASSES, INK_FOCUS_CLASSES]" :title="t('prototype.zoomIn')" :aria-label="t('prototype.zoomIn')" @click="editor.zoomBy(ZOOM_STEP)">
      <UiIcon :icon="Plus" :size="13" />
    </button>

    <span :class="SEPARATOR_CLASSES" aria-hidden="true" />

    <div ref="menuRoot" class="relative shrink-0">
      <button
        ref="menuTrigger"
        type="button"
        :class="[TEXT_BUTTON_CLASSES, 'inline-flex items-center gap-1 text-ink', INK_FOCUS_CLASSES]"
        :aria-expanded="addMenu.open.value"
        data-testid="prototype-add-frame"
        @click="addMenu.toggle"
      >
        <UiIcon :icon="Plus" :size="13" />
        <span>{{ t('prototype.addFrame') }}</span>
      </button>
      <div v-if="addMenu.open.value" :class="MENU_CLASSES">
        <button
          v-for="preset in DEVICE_PRESETS"
          :key="preset.id"
          type="button"
          class="flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-caption text-ink hover:bg-hover"
          @click="addFrame(preset)"
        >
          <span>{{ preset.label }}</span>
          <span class="font-mono text-tiny text-muted">{{ preset.width }}×{{ preset.height }}</span>
        </button>
      </div>
    </div>

    <button
      type="button"
      :class="[ICON_BUTTON_CLASSES, toggleClasses(editor.showSliders), INK_FOCUS_CLASSES]"
      :title="t('prototype.slidersTitle')"
      :aria-label="t('prototype.slidersTitle')"
      :aria-pressed="editor.showSliders"
      @click="editor.showSliders = !editor.showSliders"
    >
      <UiIcon :icon="SlidersHorizontal" :size="13.5" />
    </button>
    <button
      v-for="item in PANELS"
      :key="item.id"
      type="button"
      :class="[ICON_BUTTON_CLASSES, toggleClasses(editor.panel === item.id), INK_FOCUS_CLASSES]"
      :title="t(item.titleKey)"
      :aria-label="t(item.titleKey)"
      :aria-pressed="editor.panel === item.id"
      :data-testid="`prototype-panel-${item.id}`"
      @click="editor.togglePanel(item.id)"
    >
      <UiIcon :icon="item.icon" :size="13.5" />
    </button>

    <span :class="SEPARATOR_CLASSES" aria-hidden="true" />

    <button
      v-for="item in ACTIONS"
      :key="item.id"
      type="button"
      :class="[ICON_BUTTON_CLASSES, IDLE_CLASSES, INK_FOCUS_CLASSES]"
      :title="t(item.titleKey)"
      :aria-label="t(item.titleKey)"
      :data-testid="item.testId"
      @click="editor.actions?.[item.id]()"
    >
      <UiIcon :icon="item.icon" :size="13.5" />
    </button>
  </div>
</template>
