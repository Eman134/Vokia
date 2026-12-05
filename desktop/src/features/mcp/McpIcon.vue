<script lang="ts">
const ICON_PATHS: Record<string, string> = {
  context7: 'M3 2.5h8a2 2 0 0 1 2 2V13H5a2 2 0 0 1-2-2zM5 11h8',
  playwright: 'M2 3h12v10H2zM2 6h12M4 4.5h.01M6 4.5h.01',
  github: 'M5 2v8.5M3.5 12.5a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0M9.5 4.5a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0M11 6v1a3 3 0 0 1-3 3H5',
  filesystem: 'M2 4.5a1 1 0 0 1 1-1h3l1.5 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z',
  memory:
    'M2.8 4a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0M10.8 5a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0M6.8 12a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0M5.1 4.3l5.7.5M4.7 5l2.8 6M11.6 6.1 9 10.9',
  'sequential-thinking': 'M2 12.5h3.5v-3H9v-3h3.5v-3H14',
  fetch: 'M8 2v8M5 7l3 3 3-3M3 13h10',
  git: 'M2 8h4M10 8h4M6 8a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
  linear: 'M3 4h10M3 8h10M3 12h6',
  notion: 'M4 2h6l3 3v9H4zM10 2v3h3M6 8h5M6 11h5',
  sentry: 'M8 2l5 2v4c0 3-2.5 5-5 6-2.5-1-5-3-5-6V4zM8 6v3M8 11h.01',
  figma: 'M2 5V2h3M11 2h3v3M14 11v3h-3M5 14H2v-3M5 5h6v6H5z',
}
const CUSTOM_ICON_PATH = 'M6 2v3M10 2v3M4 5h8v3a4 4 0 0 1-8 0zM8 12v2'
const ICON_SIZE = 20
const TILE_CLASSES =
  'flex size-9 shrink-0 items-center justify-center rounded-md border border-line bg-surface-2 text-ink'
</script>

<script setup lang="ts">
import UiIcon from '../../ui/UiIcon.vue'

defineProps<{ catalogId: string | null }>()
</script>

<template>
  <span :class="TILE_CLASSES" aria-hidden="true">
    <UiIcon :path="(catalogId && ICON_PATHS[catalogId]) || CUSTOM_ICON_PATH" :size="ICON_SIZE" />
  </span>
</template>
