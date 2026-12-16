<script setup lang="ts">
import UiButton from '../../../ui/UiButton.vue'
import { ROW_CLASSES } from './subpanelTypes'

// Resumo de algo que se edita em outra página: o texto, até alguns itens e o botão que leva até lá.
export interface LinkedItem {
  id: string
  title: string
  detail?: string | null
}

const PREVIEW_LIMIT = 8
const STACKED_CLASSES = 'rounded-md border border-line bg-surface-2 px-3 py-2 text-caption text-ink'

withDefaults(defineProps<{ summary: string; items?: readonly LinkedItem[]; actionLabel: string; stacked?: boolean }>(), { items: () => [], stacked: false })
const emit = defineEmits<{ open: [] }>()
</script>

<template>
  <div class="flex flex-col gap-3">
    <p class="text-caption text-muted">{{ summary }}</p>
    <ul v-if="items.length > 0" class="flex max-h-56 flex-col gap-1.5 overflow-y-auto">
      <template v-for="item in items.slice(0, PREVIEW_LIMIT)" :key="item.id">
        <li v-if="stacked" :class="STACKED_CLASSES">
          <p class="font-medium">{{ item.title }}</p>
          <p v-if="item.detail" class="mt-0.5 truncate text-small text-muted">{{ item.detail }}</p>
        </li>
        <li v-else :class="ROW_CLASSES">
          <span class="truncate font-medium text-ink">{{ item.title }}</span>
          <span v-if="item.detail" class="shrink-0 text-small text-muted">{{ item.detail }}</span>
        </li>
      </template>
    </ul>
    <div class="flex justify-end">
      <UiButton variant="quiet" size="sm" @press="emit('open')">{{ actionLabel }}</UiButton>
    </div>
  </div>
</template>
