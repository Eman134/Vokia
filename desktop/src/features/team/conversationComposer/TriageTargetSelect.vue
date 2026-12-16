<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { BacklogItem } from '../../backlog/backlogTypes'

defineProps<{ items: readonly BacklogItem[]; selectedId: string }>()
const emit = defineEmits<{ select: [itemId: string] }>()

const SELECT_CLASSES =
  'h-6 max-w-xs cursor-pointer rounded-sm border border-line bg-surface px-1.5 text-tiny text-ink focus:border-ink focus:outline-none'

const { t } = useI18n()
</script>

<template>
  <div class="flex items-center gap-2 text-tiny text-muted">
    <span class="shrink-0 font-medium">{{ t('team.composer.triageLabel') }}</span>
    <select
      :value="selectedId"
      :class="SELECT_CLASSES"
      :aria-label="t('team.composer.selectTriage')"
      data-testid="triage-target-select"
      @change="emit('select', ($event.target as HTMLSelectElement).value)"
    >
      <option v-for="item in items" :key="item.id" :value="item.id">{{ item.publicId ?? item.id }} · {{ item.title }}</option>
    </select>
  </div>
</template>
