import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjects } from '../../projects/useProjects'
import { getContextGraph, staleEvidenceByNode, type ContextGraph, type ContextGraphNode, type ContextGraphNodeKind } from '../learningApi'
import { useLearningSuggestions } from '../useLearningSuggestions'

export type KindFilter = ContextGraphNodeKind | 'all'

export interface GraphNeighbor {
  node: ContextGraphNode
  relation: string
}

function searchableText(node: ContextGraphNode): string {
  return `${node.label} ${node.subtitle ?? ''} ${node.path ?? ''} ${node.wing ?? ''} ${node.room ?? ''}`.toLowerCase()
}

// Grafo do projeto atual: recarrega ao trocar de projeto, ao alternar a compactação e quando surgem memórias novas.
export function useContextGraph(onLoaded: () => void) {
  const { t } = useI18n()
  const projects = useProjects()
  const learning = useLearningSuggestions()
  const graph = ref<ContextGraph | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)
  const showAll = ref(false)
  const selectedNodeId = ref<string | null>(null)
  const kindFilter = ref<KindFilter>('all')

  async function load(projectId: number | undefined): Promise<void> {
    if (projectId === undefined) {
      graph.value = null
      return
    }
    loading.value = true
    error.value = null
    try {
      graph.value = await getContextGraph(projectId, !showAll.value)
      selectedNodeId.value = null
      onLoaded()
    } catch (err) {
      error.value = t('memory.graphPanel.loadError', { error: String(err) })
      graph.value = null
    } finally {
      loading.value = false
    }
  }

  const reload = () => load(projects.selected?.id)

  const staleEvidence = computed(() => staleEvidenceByNode(graph.value?.evidence))
  const staleNodeIds = computed(() => new Set(staleEvidence.value.keys()))
  const hasNodes = computed(() => (graph.value?.nodes.length ?? 0) > 0)
  const visibleNodes = computed(() => {
    const all = graph.value?.nodes ?? []
    return kindFilter.value === 'all' ? all : all.filter((node) => node.kind === kindFilter.value)
  })
  const visibleEdges = computed(() => {
    const ids = new Set(visibleNodes.value.map((node) => node.id))
    return (graph.value?.edges ?? []).filter((edge) => ids.has(edge.source) && ids.has(edge.target))
  })

  const matchedIds = computed<ReadonlySet<string> | null>(() => {
    const agent = learning.agentFilter
    const query = learning.searchQuery.trim().toLowerCase()
    if (!agent && !query) return null
    const matches = (node: ContextGraphNode) => (!agent || node.agents.includes(agent)) && (!query || searchableText(node).includes(query))
    return new Set(visibleNodes.value.filter(matches).map((node) => node.id))
  })

  const selectedNode = computed(() => graph.value?.nodes.find((node) => node.id === selectedNodeId.value) ?? null)

  const selectedNeighbors = computed<GraphNeighbor[]>(() => {
    const active = selectedNodeId.value
    const current = graph.value
    if (!active || !current) return []
    const byId = new Map(current.nodes.map((node) => [node.id, node]))
    const neighbors = new Map<string, GraphNeighbor>()
    for (const edge of current.edges) {
      const otherId = edge.source === active ? edge.target : edge.target === active ? edge.source : null
      const other = otherId ? byId.get(otherId) : undefined
      if (other && !neighbors.has(other.id)) neighbors.set(other.id, { node: other, relation: edge.kind })
    }
    return [...neighbors.values()]
  })

  const kindCounts = computed(() => {
    const counts: Partial<Record<ContextGraphNodeKind, number>> = {}
    for (const node of graph.value?.nodes ?? []) counts[node.kind] = (counts[node.kind] ?? 0) + 1
    return counts
  })

  watch(() => [projects.selected?.id, showAll.value] as const, ([projectId]) => void load(projectId), { immediate: true })
  watch(
    () => learning.memories.length,
    () => {
      if (projects.selected?.id !== undefined) void reload()
    },
  )

  return { graph, loading, error, showAll, selectedNodeId, kindFilter, staleEvidence, staleNodeIds, hasNodes, visibleNodes, visibleEdges, matchedIds, selectedNode, selectedNeighbors, kindCounts, reload }
}
