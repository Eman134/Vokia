<script setup lang="ts">
import { LayoutGrid, List, Search, X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import type { StateFilter } from '../artifactBrowse'
import type { ArtifactsLayout, ArtifactsView } from '../artifactsView'

const SEARCH_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface pl-8 pr-7 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const SELECT_CLASSES = `h-8 cursor-pointer appearance-none rounded-md border border-line bg-surface pl-2.5 pr-7 text-caption text-ink transition-colors hover:border-faint ${INK_FOCUS_CLASSES}`
const LAYOUT_BTN_CLASSES = `grid size-7 cursor-pointer place-items-center rounded-sm transition-colors ${INK_FOCUS_CLASSES}`

defineProps<{
  filterOptions: readonly { value: string; label: string }[]
  stateOptions: readonly { value: StateFilter; label: string }[]
}>()
const filter = defineModel<string>('filter', { required: true })
const state = defineModel<StateFilter>('state', { required: true })
const view = defineModel<ArtifactsView>('view', { required: true })

const { t } = useI18n()

function setLayout(layout: ArtifactsLayout): void {
  view.value.layout = layout
}
</script>

<template>
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line/70 pb-2.5">
    <UiSegmented v-model="filter" :options="filterOptions" :label="t('artifacts.filterLabel')" wrap />

    <div class="flex min-w-0 flex-wrap items-center gap-1.5">
      <div class="relative w-48 max-w-full @xl/page:w-56">
        <UiIcon :icon="Search" :size="13" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
        <input
          v-model="view.query"
          type="text"
          :class="SEARCH_CLASSES"
          :aria-label="t('artifacts.searchLabel')"
          :placeholder="t('artifacts.searchPlaceholder')"
          data-testid="artifacts-search"
        />
        <button
          v-if="view.query"
          type="button"
          class="absolute right-1.5 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-sm text-muted hover:text-ink"
          :aria-label="t('artifacts.searchClear')"
          data-testid="artifacts-search-clear"
          @click="view.query = ''"
        >
          <UiIcon :icon="X" :size="12" />
        </button>
      </div>

      <div class="relative inline-flex min-w-0">
        <select
          v-model="state"
          :class="SELECT_CLASSES"
          :aria-label="t('artifacts.stateFilterLabel')"
          data-testid="artifacts-state"
        >
          <option v-for="opt in stateOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
        </select>
        <svg
          class="pointer-events-none absolute top-1/2 right-2 size-3.5 -translate-y-1/2 text-muted"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="m6 9 6 6 6-6" />
        </svg>
      </div>

      <div
        role="radiogroup"
        :aria-label="t('artifacts.layoutLabel')"
        data-testid="artifacts-layout"
        class="inline-flex items-center gap-0.5 rounded-md bg-surface-2 p-0.5"
      >
        <UiTooltip :text="t('artifacts.layout.grade')">
          <button
            type="button"
            role="radio"
            :aria-checked="view.layout === 'grade'"
            :aria-label="t('artifacts.layout.grade')"
            :class="[LAYOUT_BTN_CLASSES, view.layout === 'grade' ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink']"
            @click="setLayout('grade')"
          >
            <UiIcon :icon="LayoutGrid" :size="14" />
          </button>
        </UiTooltip>
        <UiTooltip :text="t('artifacts.layout.lista')">
          <button
            type="button"
            role="radio"
            :aria-checked="view.layout === 'lista'"
            :aria-label="t('artifacts.layout.lista')"
            :class="[LAYOUT_BTN_CLASSES, view.layout === 'lista' ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink']"
            @click="setLayout('lista')"
          >
            <UiIcon :icon="List" :size="14" />
          </button>
        </UiTooltip>
      </div>

      <span v-if="$slots.actions" class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
      <slot name="actions" />
    </div>
  </div>
</template>
