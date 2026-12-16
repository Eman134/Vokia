<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { BacklogItem } from '../../backlog/backlogTypes'

defineProps<{ items: readonly BacklogItem[] }>()
const emit = defineEmits<{ select: [itemId: string] }>()

const { t } = useI18n()
</script>

<template>
  <ul
    role="listbox"
    :aria-label="t('team.composer.selectTask')"
    class="absolute bottom-full left-0 z-30 mb-1.5 max-h-56 w-80 max-w-full overflow-y-auto rounded-md border border-line bg-surface p-1 shadow-paper"
  >
    <li v-for="item in items" :key="item.id">
      <button
        type="button"
        class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink hover:bg-hover"
        @click="emit('select', item.id)"
      >
        <span class="shrink-0 font-mono text-meta text-muted">{{ item.id }}</span>
        <span class="min-w-0 truncate">{{ item.title }}</span>
      </button>
    </li>
  </ul>
</template>
