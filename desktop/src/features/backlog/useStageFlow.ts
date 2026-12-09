import { computed, type ComputedRef } from 'vue'
import { useOrchestration } from '../orchestration/useOrchestration'
import { useProjects } from '../projects/useProjects'
import type { StageFlow } from './planBreakdown'

export function useStageFlow(): ComputedRef<StageFlow> {
  const orchestration = useOrchestration()
  const projects = useProjects()
  return computed<StageFlow>(() => ({
    stages: (orchestration.snapshot?.taskStages ?? []).filter((stage) => stage.projectId === projects.selected?.id),
    layerName: (layerId) => orchestration.snapshot?.layers.find((layer) => layer.id === layerId)?.name,
    edgeLabel: (edgeId) => {
      const edge = orchestration.snapshot?.edges.find((candidate) => candidate.id === edgeId)
      return edge === undefined ? undefined : `${edge.fromNode} → ${edge.toNode}`
    },
  }))
}
