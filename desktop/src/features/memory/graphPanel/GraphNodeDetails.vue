<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../../team/AgentPortrait.vue'
import MarkdownText from '../../team/MarkdownText.vue'
import GraphClusterMembers from '../GraphClusterMembers.vue'
import { nodeColor } from '../graph/graphStyle'
import type { ContextGraphNode, GraphCompaction, MemoryEvidenceReport } from '../learningApi'
import MemoryEvidenceNotice from '../MemoryEvidenceNotice.vue'
import type { GraphNeighbor } from './useContextGraph'
import { useKindLabels } from './useKindLabels'

defineProps<{
  node: ContextGraphNode
  neighbors: readonly GraphNeighbor[]
  compaction: GraphCompaction | undefined
  stale: ReadonlyMap<string, MemoryEvidenceReport[]>
}>()
const emit = defineEmits<{ select: [id: string | null] }>()

const { t } = useI18n()
const kindLabel = useKindLabels()
</script>

<template>
  <aside class="flex w-full flex-col gap-3 border-t border-line bg-surface p-4 @3xl/page:w-80 @3xl/page:border-t-0 @3xl/page:border-l" data-testid="context-graph-node-details">
    <div class="flex items-start justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1.5">
        <span class="inline-flex items-center gap-1 rounded-sm border border-ink/20 px-1.5 py-0.5 text-tiny font-semibold text-mark-ink" :style="{ backgroundColor: nodeColor(node) }">
          {{ kindLabel[node.kind] }}
        </span>
        <span v-if="node.wing" class="rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny text-muted">
          {{ node.wing }}<template v-if="node.room"> / {{ node.room }}</template>
        </span>
      </div>
      <button type="button" class="cursor-pointer text-meta text-muted hover:text-ink" data-testid="context-graph-node-close" @click="emit('select', null)">
        {{ t('common.close') }}
      </button>
    </div>

    <h3 class="wrap-break-word text-label font-semibold text-ink">{{ node.label }}</h3>
    <GraphClusterMembers :compaction="compaction" :node-id="node.id" />
    <MemoryEvidenceNotice :stale="stale" :node-id="node.id" />
    <MarkdownText v-if="node.subtitle || node.path" :text="(node.subtitle ?? node.path)!" class="wrap-break-word text-small text-muted" />

    <div v-if="node.agents.length > 0" class="flex flex-wrap items-center gap-1.5">
      <span class="text-tiny text-muted">{{ t('memory.graphPanel.agentsLabel') }}</span>
      <span v-for="agent in node.agents" :key="agent" class="inline-flex items-center gap-1 rounded-sm border border-line px-1.5 py-0.5 text-tiny text-ink">
        <AgentPortrait :who="agent" :size="14" />
        {{ agent }}
      </span>
    </div>

    <div class="flex flex-col gap-1.5 border-t border-line pt-3">
      <span class="text-tiny font-semibold text-muted">{{ t('memory.graphPanel.connectionsCount', { count: neighbors.length }) }}</span>
      <p v-if="neighbors.length === 0" class="text-tiny text-muted">{{ t('memory.graphPanel.isolatedNode') }}</p>
      <div v-else class="flex max-h-56 flex-col gap-1 overflow-y-auto">
        <button
          v-for="item in neighbors"
          :key="item.node.id"
          type="button"
          class="flex cursor-pointer items-center justify-between gap-2 rounded-sm border border-line bg-surface-2 px-2 py-1 text-left text-tiny text-ink hover:border-accent"
          :data-neighbor-id="item.node.id"
          @click="emit('select', item.node.id)"
        >
          <span class="truncate font-medium">{{ item.node.label }}</span>
          <span class="shrink-0 text-muted">{{ item.relation }}</span>
        </button>
      </div>
    </div>
  </aside>
</template>
