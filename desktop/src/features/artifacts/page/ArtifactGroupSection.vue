<script setup lang="ts">
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { ArtifactsLayout } from '../artifactsView'
import ArtifactEntries from './ArtifactEntries.vue'
import type { CatalogEntry } from './catalogEntry'

const TITLE_CLASSES = 'flex items-baseline gap-2 px-2 text-card-title text-ink'
const TOGGLE_CLASSES = `flex w-fit cursor-pointer disabled:cursor-not-allowed items-baseline gap-2 rounded-sm px-2 text-card-title text-ink ${INK_FOCUS_CLASSES}`
const COUNT_CLASSES = 'text-caption text-muted'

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
    <button
      v-if="collapsible"
      type="button"
      :class="TOGGLE_CLASSES"
      :aria-expanded="open"
      :aria-controls="`artifacts-group-body-${sectionId}`"
      :disabled="toggleDisabled"
      @click="emit('toggle')"
    >
      <span aria-hidden="true">{{ open ? '▾' : '▸' }}</span>
      {{ label }}
      <span :class="COUNT_CLASSES">{{ entries.length }}</span>
    </button>
    <h3 v-else-if="showTitle" :class="TITLE_CLASSES">
      {{ label }}
      <span :class="COUNT_CLASSES">{{ entries.length }}</span>
    </h3>
    <div v-show="open" :id="`artifacts-group-body-${sectionId}`">
      <ArtifactEntries :entries="entries" :layout="layout" @open="emit('openEntry', $event)" @menu="(event, entry) => emit('menu', event, entry)" />
    </div>
  </section>
</template>
