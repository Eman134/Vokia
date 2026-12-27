<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import DiffLineRow from '../../diff/DiffLineRow.vue'
import { changeLines } from './changeLines'
import type { FileEdit } from './fileEdit'

const props = defineProps<{ edit: FileEdit }>()
const { t } = useI18n()

const blocks = computed(() => props.edit.changes.map((change) => ({ lines: changeLines(change), hidden: change.hiddenLines ?? 0 })))
</script>

<template>
  <div class="flex max-h-72 min-w-0 flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper">
    <div class="flex shrink-0 items-center gap-2 border-b border-line px-3 py-1.5 text-tiny">
      <span class="min-w-0 flex-1 truncate font-mono text-ink">{{ edit.path }}</span>
      <span v-if="edit.added !== undefined" class="shrink-0 tabular-nums text-git-added">+{{ edit.added }}</span>
      <span v-if="edit.removed !== undefined" class="shrink-0 tabular-nums text-git-deleted">−{{ edit.removed }}</span>
    </div>
    <div class="min-h-0 overflow-auto font-mono text-tiny">
      <div class="w-max min-w-full">
        <div v-for="(block, index) in blocks" :key="index" class="border-line" :class="index > 0 && 'border-t-4'">
          <DiffLineRow v-for="(line, position) in block.lines" :key="position" :line="line" />
          <p v-if="block.hidden" class="px-3 py-1 text-faint">{{ t('team.activity.hiddenLines', { count: block.hidden }) }}</p>
        </div>
      </div>
    </div>
  </div>
</template>
