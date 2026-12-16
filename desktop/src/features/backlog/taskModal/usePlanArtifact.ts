import { ref, watch } from 'vue'
import { fetchPlanArtifact, setArtifactCriterion, type PlanArtifactDetail } from '../../artifacts/artifactApi'
import type { BreakdownStepPatch } from '../PlanBreakdown.vue'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { applyStepPatch } from './microtaskPatch'
import type { TaskItemState } from './useTaskItem'

// Documento de plano do card: carregado só com proposta ou plano vinculado, editado por etapa.
export function usePlanArtifact(task: TaskItemState) {
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const artifact = ref<PlanArtifactDetail | null>(null)
  const savingStepId = ref<string | null>(null)
  const editError = ref<string | null>(null)
  // Descarta respostas de cargas anteriores que chegam depois de uma mais nova.
  let loadSeq = 0

  async function load(): Promise<void> {
    const current = task.item.value
    const projectId = backlog.loadedProjectId
    if (!current || projectId === null || !task.hasPlan.value) {
      artifact.value = null
      return
    }
    const seq = (loadSeq += 1)
    try {
      const fresh = await fetchPlanArtifact(projectId, current.id)
      if (seq === loadSeq && task.item.value?.id === current.id) artifact.value = fresh
    } catch {
      if (seq === loadSeq) artifact.value = null
    }
  }

  watch([() => task.item.value?.id, task.planState, () => backlog.items], () => void load(), { immediate: true })

  async function toggleCriterion(criterionId: string): Promise<void> {
    const projectId = backlog.loadedProjectId
    const current = artifact.value
    const target = current?.criteria.find((criterion) => criterion.id === criterionId)
    if (projectId === null || !current || !target) return
    const done = !target.done
    target.done = done
    try {
      await setArtifactCriterion(projectId, current.id, criterionId, done)
    } catch {
      target.done = !done
    }
  }

  async function saveStep(patch: BreakdownStepPatch): Promise<void> {
    const current = task.item.value
    const rawProposal = current ? itemPlan.planOf(current.id).proposal : undefined
    if (!current || !rawProposal || savingStepId.value) return
    savingStepId.value = patch.stepId
    editError.value = null
    try {
      const serialized = applyStepPatch(rawProposal, patch)
      if (serialized !== null) artifact.value = await itemPlan.edit(current.id, serialized, artifact.value?.updatedAt)
    } catch (error) {
      editError.value = error instanceof Error ? error.message : String(error)
    } finally {
      savingStepId.value = null
    }
  }

  return { artifact, savingStepId, editError, toggleCriterion, saveStep }
}
