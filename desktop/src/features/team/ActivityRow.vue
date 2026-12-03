<script setup lang="ts">
import { nextTick, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiTooltip from '../../ui/UiTooltip.vue'
import type { ActivityRowModel } from './activitySummary'
import { ACTIVITY_ICON_PATHS as ICON_PATHS } from './activityIcons'


import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
defineProps<{ row: ActivityRowModel }>()

const SVG_CLASSES = 'size-3.5 shrink-0 fill-none stroke-current stroke-2'
// Alinhado ao texto, depois do ícone (size-3.5 + gap-1.5), como o "└" sob a frase no terminal.
const COMMAND_LINE_CLASSES = 'flex min-w-0 items-baseline gap-1 pl-5 font-mono text-muted'
const COMMAND_PREFIX = '└ $'
const CHIP_CLASSES = 'inline-flex min-w-0 max-w-full items-center gap-1 rounded-sm bg-surface-2 px-1.5 py-0.5 text-ink'
const COUNT_CLASSES = 'shrink-0 rounded-sm bg-surface-2 px-1.5 text-caption font-semibold text-muted'
const { t } = useI18n()
const PREVIEW_CLASSES =
  'absolute left-0 z-10 flex w-96 max-w-full flex-col gap-1.5 rounded-md border border-line bg-surface p-3 text-caption shadow-paper'
const PREVIEW_OFFSET_PX = 4
const PREVIEW_BELOW_CLASSES = 'top-full mt-1'
const PREVIEW_ABOVE_CLASSES = 'bottom-full mb-1'

const open = ref(false)
const listId = useId()
const itemEl = ref<HTMLElement | null>(null)
const panelEl = ref<HTMLElement | null>(null)
const hovering = ref(false)
const openUp = ref(false)

// O painel é cortado pela área de rolagem da conversa, então o espaço útil é o dela, não a janela.
function scrollAreaOf(element: HTMLElement): HTMLElement | null {
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    const { overflowY } = getComputedStyle(parent)
    if (overflowY === 'auto' || overflowY === 'scroll' || overflowY === 'hidden') return parent
  }
  return null
}

function fitsBelow(item: HTMLElement, panel: HTMLElement): boolean {
  const limit = scrollAreaOf(item)?.getBoundingClientRect().bottom ?? window.innerHeight
  return item.getBoundingClientRect().bottom + PREVIEW_OFFSET_PX + panel.offsetHeight <= limit
}

// O painel só existe com o mouse em cima: medido já aberto, a direção vem do espaço real antes de pintar.
async function showPreview(): Promise<void> {
  hovering.value = true
  await nextTick()
  if (itemEl.value && panelEl.value) {
    openUp.value = !fitsBelow(itemEl.value, panelEl.value)
  }
}
</script>

<template>
  <li
    ref="itemEl"
    class="relative flex min-w-0 flex-col gap-0.5"
    :data-icon="row.icon"
    data-testid="activity-row"
    @pointerenter="showPreview"
    @pointerleave="hovering = false"
  >
    <div
      class="flex min-w-0 max-w-full items-center gap-1.5"
      :class="[row.failed ? 'text-danger' : '', row.items?.length && 'cursor-pointer']"
      @click="row.items?.length && (open = !open)"
    >
      <svg :class="SVG_CLASSES" viewBox="0 0 24 24" aria-hidden="true">
        <path :d="ICON_PATHS[row.icon]" />
      </svg>
      <UiTooltip v-if="row.command" :text="row.verb" class="min-w-0 truncate font-semibold text-ink">{{ row.verb }}</UiTooltip>
      <span v-else class="shrink-0 font-semibold text-ink">{{ row.verb }}</span>
      <UiTooltip v-if="row.chip && row.chip.title" :text="row.chip.title" :class="CHIP_CLASSES" data-testid="activity-chip">
        <svg :class="SVG_CLASSES" viewBox="0 0 24 24" aria-hidden="true" :data-icon="row.chip.icon">
          <path :d="ICON_PATHS[row.chip.icon]" />
        </svg>
        <span class="truncate">{{ row.chip.label }}</span>
      </UiTooltip>
      <span v-else-if="row.chip" :class="CHIP_CLASSES" data-testid="activity-chip">
        <svg :class="SVG_CLASSES" viewBox="0 0 24 24" aria-hidden="true" :data-icon="row.chip.icon">
          <path :d="ICON_PATHS[row.chip.icon]" />
        </svg>
        <span class="truncate">{{ row.chip.label }}</span>
      </span>
      <UiTooltip v-else-if="row.text" :text="row.text" class="min-w-0 truncate text-ink">{{ row.text }}</UiTooltip>
      <span v-if="row.meta" class="shrink-0 text-muted">{{ row.meta }}</span>
      <span v-if="row.count && row.count > 1" :class="COUNT_CLASSES" :title="t('team.activity.occurrences', { count: row.count })" data-testid="activity-count">{{ row.count }}x</span>
      <button
        v-if="row.items"
        type="button"
        class="shrink-0 cursor-pointer text-muted hover:text-ink" :class="INK_FOCUS_CLASSES"
        :aria-expanded="open"
        :aria-controls="listId"
        @click.stop="open = !open"
      >
        <span aria-hidden="true">{{ open ? '▾' : '▸' }}</span>
      </button>
      <slot />
    </div>
    <div v-if="row.command" :class="COMMAND_LINE_CLASSES" data-testid="activity-command">
      <span class="shrink-0" aria-hidden="true">{{ COMMAND_PREFIX }}</span>
      <UiTooltip :text="row.command" class="min-w-0 truncate">{{ row.command }}</UiTooltip>
    </div>
    <slot name="details" />
    <ul v-if="row.items?.length && open" :id="listId" class="flex min-w-0 flex-col gap-0.5 pl-6 text-muted">
      <li v-for="item in row.items" :key="item" class="truncate">
        <UiTooltip :text="item" class="block truncate">{{ item }}</UiTooltip>
      </li>
    </ul>
    <div
      v-if="row.preview && hovering"
      ref="panelEl"
      :class="[PREVIEW_CLASSES, openUp ? PREVIEW_ABOVE_CLASSES : PREVIEW_BELOW_CLASSES]"
      data-testid="activity-preview"
    >
      <p v-if="row.preview.removed" class="line-clamp-4 wrap-break-word whitespace-pre-wrap text-muted line-through">{{ row.preview.removed }}</p>
      <p v-if="row.preview.added" class="line-clamp-4 wrap-break-word whitespace-pre-wrap text-ink">{{ row.preview.added }}</p>
      <span class="text-muted">{{ t('team.activity.openHint') }}</span>
    </div>
  </li>
</template>
