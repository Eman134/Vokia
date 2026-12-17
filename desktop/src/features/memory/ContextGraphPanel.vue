<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { useProjects } from '../projects/useProjects'
import ContextGraphCanvas from './ContextGraphCanvas.vue'
import { PANEL_GRAPH_LAYOUT } from './graph/graphLayout'
import GraphKindFilter from './graphPanel/GraphKindFilter.vue'
import GraphNodeDetails from './graphPanel/GraphNodeDetails.vue'
import GraphOptimizations from './graphPanel/GraphOptimizations.vue'
import { useContextGraph } from './graphPanel/useContextGraph'
import GraphCompactionBar from './GraphCompactionBar.vue'

const { t } = useI18n()
const projects = useProjects()
const canvas = ref<InstanceType<typeof ContextGraphCanvas>>()
const graphState = useContextGraph(() => canvas.value?.resetView())
const { graph, loading, error, showAll, selectedNodeId, kindFilter, staleEvidence, staleNodeIds, hasNodes, visibleNodes, visibleEdges, matchedIds, selectedNode, selectedNeighbors, kindCounts } = graphState
</script>

<template>
  <div class="flex h-full min-h-0 flex-col">
    <div class="flex shrink-0 flex-wrap items-baseline justify-between gap-2 px-4.5 py-3">
      <div class="flex flex-wrap items-baseline gap-2">
        <h2 class="text-lead text-ink">{{ t('memory.graphPanel.title') }}</h2>
        <p class="text-caption text-muted">{{ t('memory.sample.graphDescription') }}</p>
      </div>
      <UiButton v-if="projects.selected" variant="quiet" size="sm" :disabled="loading" data-testid="context-graph-refresh" @press="graphState.reload()">
        {{ loading ? t('memory.graphPanel.refreshing') : t('memory.graphPanel.refresh') }}
      </UiButton>
    </div>
    <GraphCompactionBar v-model:show-all="showAll" :compaction="graph?.compaction" />

    <p v-if="error" class="px-4.5 pb-4 text-caption text-danger">{{ error }}</p>
    <UiSkeleton v-else-if="loading && !hasNodes" type="block" class="p-4.5" />
    <UiEmpty v-else-if="!hasNodes && !loading" class="px-4.5 pb-6" :title="t('memory.sample.graphEmptyTitle')" :text="t('memory.graphPanel.emptyText')" />

    <template v-else-if="hasNodes">
      <div class="flex min-h-0 flex-1 flex-col border-t border-line @3xl/page:flex-row">
        <ContextGraphCanvas
          ref="canvas"
          v-model:selected-node-id="selectedNodeId"
          class="min-h-[380px] flex-1"
          :nodes="visibleNodes"
          :edges="visibleEdges"
          :stale-node-ids="staleNodeIds"
          :layout="PANEL_GRAPH_LAYOUT"
          :matched-ids="matchedIds"
          dim-unfocused
        >
          <template #overlay>
            <GraphKindFilter v-model="kindFilter" :total="graph?.nodes.length ?? 0" :counts="kindCounts" />
          </template>
        </ContextGraphCanvas>

        <GraphNodeDetails
          v-if="selectedNode"
          :node="selectedNode"
          :neighbors="selectedNeighbors"
          :compaction="graph?.compaction"
          :stale="staleEvidence"
          @select="selectedNodeId = $event"
        />
      </div>

      <GraphOptimizations :optimizations="graph?.optimizations ?? []" @focus-node="selectedNodeId = $event" />
    </template>
  </div>
</template>
