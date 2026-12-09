<script setup lang="ts">
import UiCloseButton from '../../ui/UiCloseButton.vue'
import FlowLineFields from './FlowLineFields.vue'
import type { LineKind } from './flowGraph'
import { VIEW_COPY } from './orchestrationLabels'
import type { EdgeAction } from './orchestrationTypes'
import type { FlowEdgeMeta } from './useFlowDraft'

const ICON_BTN_CLASSES =
  'inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-ink motion-reduce:transition-none'

// Uma ligação (ou várias, no caso do fim): título, os campos da ligação e a remoção.
export interface LineEditor {
  key: string
  label: string
  meta: FlowEdgeMeta
  kind: LineKind | null
  showEvent: boolean
  showLimit: boolean
  actions: readonly EdgeAction[]
  removable: boolean
}

defineProps<{ title: string; lines: readonly LineEditor[]; pairLimit: number }>()
const emit = defineEmits<{
  close: []
  update: [key: string, patch: Partial<FlowEdgeMeta>]
  setKind: [key: string, kind: LineKind]
  remove: [key: string]
}>()
</script>

<template>
  <section class="flex min-w-0 flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper">
    <header class="flex items-center justify-between gap-3 border-b border-line/60 pb-3">
      <div class="min-w-0">
        <h3 class="truncate text-control font-bold text-ink">{{ title }}</h3>
        <p v-if="lines.length === 1" class="truncate text-small text-muted">{{ lines[0]?.label }}</p>
      </div>
      <div class="flex shrink-0 items-center gap-1">
        <button
          v-if="lines.length === 1 && lines[0]?.removable"
          type="button"
          :class="ICON_BTN_CLASSES"
          :aria-label="VIEW_COPY.removeArrow"
          :title="VIEW_COPY.removeArrow"
          @click="emit('remove', lines[0].key)"
        >
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14" />
          </svg>
        </button>
        <UiCloseButton @press="emit('close')" />
      </div>
    </header>

    <p v-if="lines.length === 0" class="text-small text-muted">{{ VIEW_COPY.endNoLines }}</p>

    <div
      v-for="line in lines"
      :key="line.key"
      class="flex min-w-0 flex-col gap-3"
      :class="lines.length > 1 ? 'rounded-md border border-line/80 bg-paper/40 p-3.5' : ''"
    >
      <div v-if="lines.length > 1" class="flex items-center justify-between gap-2">
        <span class="truncate text-control font-semibold text-ink">{{ line.label }}</span>
        <button
          v-if="line.removable"
          type="button"
          :class="ICON_BTN_CLASSES"
          :aria-label="VIEW_COPY.removeArrow"
          :title="VIEW_COPY.removeArrow"
          @click="emit('remove', line.key)"
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14" />
          </svg>
        </button>
      </div>
      <FlowLineFields
        :meta="line.meta"
        :kind="line.kind"
        :show-event="line.showEvent"
        :show-limit="line.showLimit"
        :actions="line.actions"
        :pair-limit="pairLimit"
        @update="emit('update', line.key, $event)"
        @set-kind="emit('setKind', line.key, $event)"
      />
    </div>
  </section>
</template>
