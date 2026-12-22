<script setup lang="ts">
import { ChevronDown, ChevronRight } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import type { ArtifactsLayout } from '../artifactsView'
import ArtifactEntries from './ArtifactEntries.vue'
import type { CatalogEntry } from './catalogEntry'

const TITLE_CLASSES = 'inline-flex items-center gap-1.5 text-tiny font-semibold uppercase tracking-wider text-muted'
const TOGGLE_CLASSES = `inline-flex w-fit cursor-pointer disabled:cursor-not-allowed items-center gap-1.5 rounded-sm px-1 py-0.5 text-tiny font-semibold uppercase tracking-wider text-muted hover:text-ink ${INK_FOCUS_CLASSES}`
const COUNT_CLASSES = 'font-normal tabular-nums text-faint'

defineProps<{
  sectionId: string
  label: string
  entries: readonly CatalogEntry[]
  layout: ArtifactsLayout
  collapsible: boolean
  open: boolean
  toggleDisabled?: boolean
  showTitle: boolean
}>()
const emit = defineEmits<{ toggle: []; openEntry: [entry: CatalogEntry]; menu: [event: MouseEvent, entry: CatalogEntry] }>()
</script>

<template>
  <section class="flex flex-col gap-2" :aria-label="label" :data-testid="`artifacts-group-${sectionId}`">
    <header v-if="collapsible || showTitle" class="flex items-center gap-2 px-1">
      <button
        v-if="collapsible"
        type="button"
        :class="TOGGLE_CLASSES"
        :aria-expanded="open"
        :aria-controls="`artifacts-group-body-${sectionId}`"
        :disabled="toggleDisabled"
        @click="emit('toggle')"
      >
        <UiIcon :icon="open ? ChevronDown : ChevronRight" :size="13" />
        <span>{{ label }}</span>
        <span :class="COUNT_CLASSES">{{ entries.length }}</span>
      </button>
      <h3 v-else :class="TITLE_CLASSES">
        <span>{{ label }}</span>
        <span :class="COUNT_CLASSES">{{ entries.length }}</span>
      </h3>
      <span class="h-px flex-1 bg-line/70" aria-hidden="true" />
    </header>
    <div v-show="open" :id="`artifacts-group-body-${sectionId}`">
      <ArtifactEntries :entries="entries" :layout="layout" @open="emit('openEntry', $event)" @menu="(event, entry) => emit('menu', event, entry)" />
    </div>
  </section>
</template>
