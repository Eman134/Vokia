<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { KIND_COLOR } from '../graph/graphStyle'
import type { ContextGraphNodeKind } from '../learningApi'
import type { KindFilter } from './useContextGraph'
import { useKindLabels } from './useKindLabels'

const FILTERABLE_KINDS: readonly ContextGraphNodeKind[] = ['decision', 'keyword', 'memory', 'card', 'file', 'artifact']
const BUTTON_CLASSES = 'cursor-pointer rounded-sm px-2 py-0.5 text-tiny font-medium transition-colors'
const ACTIVE_CLASSES = 'bg-accent-soft text-accent'
const IDLE_CLASSES = 'text-muted hover:text-ink'

defineProps<{ total: number; counts: Partial<Record<ContextGraphNodeKind, number>> }>()
const filter = defineModel<KindFilter>({ required: true })

const { t } = useI18n()
const kindLabel = useKindLabels()
</script>

<template>
  <div class="absolute left-3 top-3 z-[1] flex flex-wrap items-center gap-1 rounded-md border border-line bg-surface p-1 shadow-paper" data-testid="context-graph-kind-filter">
    <button type="button" :class="[BUTTON_CLASSES, filter === 'all' ? ACTIVE_CLASSES : IDLE_CLASSES]" :aria-pressed="filter === 'all'" data-kind="all" @click="filter = 'all'">
      {{ t('memory.graphPanel.allCount', { count: total }) }}
    </button>
    <button
      v-for="kind in FILTERABLE_KINDS"
      :key="kind"
      type="button"
      :class="[BUTTON_CLASSES, 'inline-flex items-center gap-1.5', filter === kind ? ACTIVE_CLASSES : IDLE_CLASSES]"
      :aria-pressed="filter === kind"
      :data-kind="kind"
      @click="filter = kind"
    >
      <span class="size-2.5 rounded-full border border-ink/40" :style="{ backgroundColor: KIND_COLOR[kind] }" />
      {{ kindLabel[kind] }} ({{ counts[kind] ?? 0 }})
    </button>
  </div>
</template>
