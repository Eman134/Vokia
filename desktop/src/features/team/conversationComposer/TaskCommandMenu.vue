<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { BacklogItem } from '../../backlog/backlogTypes'

defineProps<{ items: readonly BacklogItem[] }>()
const emit = defineEmits<{ select: [itemId: string] }>()

const { t } = useI18n()
</script>

<template>
  <div
    class="absolute bottom-full left-0 z-40 mb-2 flex w-[22rem] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border-[1.5px] border-ink/85 bg-surface shadow-paper"
  >
    <div class="flex items-center justify-between border-b border-line bg-paper/80 px-2.5 py-1.5">
      <span class="text-[11px] font-semibold tracking-tight text-ink">{{ t('team.composer.selectTask') }}</span>
      <span class="font-mono text-[10px] text-faint tabular-nums">{{ items.length }}</span>
    </div>
    <ul
      role="listbox"
      :aria-label="t('team.composer.selectTask')"
      class="flex max-h-56 flex-col gap-0.5 overflow-y-auto p-1"
    >
      <li v-for="item in items" :key="item.id">
        <button
          type="button"
          class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-caption text-ink transition-colors duration-100 hover:bg-surface-2"
          @click="emit('select', item.id)"
        >
          <span class="shrink-0 rounded-sm border border-line bg-paper px-1.5 py-0.5 font-mono text-[10px] font-semibold text-ink">
            {{ item.publicId ?? item.id }}
          </span>
          <span class="min-w-0 flex-1 truncate">{{ item.title }}</span>
        </button>
      </li>
    </ul>
  </div>
</template>
