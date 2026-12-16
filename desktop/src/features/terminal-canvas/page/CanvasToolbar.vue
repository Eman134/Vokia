<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import { useTerminalCanvas } from '../useTerminalCanvas'

const SEARCH_ICON = 'M7 2.5a4.5 4.5 0 100 9 4.5 4.5 0 000-9zM10.5 10.5L14 14'
const CLEAR_ICON = 'M4.5 4.5l7 7M11.5 4.5l-7 7'
const ACTION_CLASSES = `h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`

const search = defineModel<string>('search', { required: true })
const emit = defineEmits<{ focusFirstMatch: []; organize: [] }>()

const { t } = useI18n()
const canvas = useTerminalCanvas()
</script>

<template>
  <div data-canvas-chrome role="toolbar" :aria-label="t('liveCanvas.toolbarAria')" class="absolute top-5.5 right-6 z-15 flex flex-wrap items-center justify-end gap-2 select-none">
    <label class="flex h-9 w-72 items-center gap-2 rounded-md border border-line bg-surface px-2.5 shadow-paper focus-within:border-ink-pen">
      <UiIcon :path="SEARCH_ICON" :size="14" class="shrink-0 text-muted" />
      <input
        v-model="search"
        type="search"
        data-testid="live-canvas-search"
        class="min-w-0 flex-1 select-text bg-transparent text-small text-ink placeholder:text-faint focus:outline-none"
        :placeholder="t('liveCanvas.search.placeholder')"
        :aria-label="t('liveCanvas.search.aria')"
        @keydown.enter.prevent="emit('focusFirstMatch')"
        @keydown.escape.stop="search = ''"
      />
      <button
        v-if="search.trim().length > 0"
        type="button"
        class="grid size-5 shrink-0 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
        :aria-label="t('liveCanvas.search.clear')"
        @click="search = ''"
      >
        <UiIcon :path="CLEAR_ICON" :size="12" />
      </button>
    </label>

    <div class="flex items-center gap-1 rounded-md border border-line bg-surface p-1 shadow-paper">
      <button
        type="button"
        :class="['h-7 cursor-pointer rounded-sm px-2.5 text-small font-medium transition-colors', INK_FOCUS_CLASSES, canvas.showConnections ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink']"
        :aria-pressed="canvas.showConnections"
        data-testid="live-canvas-connections"
        @click="canvas.toggleConnections()"
      >
        {{ t('liveCanvas.toolbar.connections') }}
      </button>
      <span class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
      <button type="button" :class="ACTION_CLASSES" data-testid="live-canvas-collapse-all" @click="canvas.collapseAll()">{{ t('liveCanvas.toolbar.collapseAll') }}</button>
      <button type="button" :class="ACTION_CLASSES" data-testid="live-canvas-organize" @click="emit('organize')">{{ t('liveCanvas.toolbar.organize') }}</button>
    </div>
  </div>
</template>
