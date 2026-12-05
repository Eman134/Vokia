<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import type { GraphCompaction } from './learningApi'

defineProps<{ compaction: GraphCompaction | undefined }>()
const showAll = defineModel<boolean>('showAll', { required: true })

const { t } = useI18n()
</script>

<template>
  <div
    v-if="showAll || (compaction && compaction.groups.length > 0)"
    class="flex flex-wrap items-center gap-2 border-b border-line bg-surface-2/60 px-3.5 py-1.5 text-caption text-muted"
    data-testid="graph-compaction-bar"
  >
    <span v-if="!showAll && compaction" data-testid="graph-compaction-summary">
      {{ t('memory.graphCompaction.summary', { before: compaction.beforeNodes, after: compaction.afterNodes }) }}
    </span>
    <span v-else>{{ t('memory.graphCompaction.showingAll') }}</span>
    <UiButton variant="quiet" size="sm" data-testid="graph-compaction-toggle" @press="showAll = !showAll">
      {{ showAll ? t('memory.graphCompaction.compact') : t('memory.graphCompaction.showAll') }}
    </UiButton>
  </div>
</template>
