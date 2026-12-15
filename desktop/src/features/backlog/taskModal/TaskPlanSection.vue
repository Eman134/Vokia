<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import PlanDocumentEditor from '../../artifacts/PlanDocumentEditor.vue'
import type { PlanArtifactDetail } from '../../artifacts/artifactApi'
import { useProjects } from '../../projects/useProjects'
import type { ItemUsage } from '../../team/itemUsage'
import AcceptanceCriteria from '../AcceptanceCriteria.vue'
import { DONE_COLUMN_NAME } from '../backlogLabels'
import type { BacklogItem } from '../backlogTypes'
import { firstPendingStepId } from '../breakdownAccordion'
import PlanBreakdown from '../PlanBreakdown.vue'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { usePlanArtifact } from './usePlanArtifact'
import { useTaskItem } from './useTaskItem'

const props = defineProps<{ item: BacklogItem; leader: string; stageUsage: Readonly<Record<string, ItemUsage>> }>()
const emit = defineEmits<{ openStage: [stageId: string] }>()

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const projects = useProjects()
const task = useTaskItem(() => props.item)
const plan = usePlanArtifact(task)
const editingFullPlan = ref(false)
// Montado por card: abre a primeira etapa pendente.
const firstPending = task.breakdown.value ? firstPendingStepId(task.breakdown.value.steps) : undefined
const expanded = ref(new Set<string>(firstPending ? [firstPending] : []))

const stages = computed(() => backlog.items.filter((entry) => entry.parent === props.item.id))
const canEditMicrotasks = computed(
  () =>
    Boolean(itemPlan.planOf(props.item.id).proposal?.trim()) &&
    !task.isActiveRun.value &&
    !task.isPlanBusy.value &&
    task.column.value !== DONE_COLUMN_NAME &&
    task.hasPlan.value,
)

function onFullPlanSaved(fresh: PlanArtifactDetail): void {
  plan.artifact.value = fresh
  editingFullPlan.value = false
}
</script>

<template>
  <div v-if="canEditMicrotasks && plan.artifact.value && !editingFullPlan" class="flex justify-end">
    <UiButton variant="quiet" size="sm" data-testid="card-edit-full-plan" @click="editingFullPlan = true">
      {{ t('backlog.modal.editFullPlan') }}
    </UiButton>
  </div>

  <PlanDocumentEditor
    v-if="editingFullPlan && plan.artifact.value"
    :item="item"
    :artifact="plan.artifact.value"
    :stages="stages"
    @close="editingFullPlan = false"
    @saved="onFullPlanSaved"
  />

  <PlanBreakdown
    v-else-if="task.breakdown.value && task.breakdown.value.steps.length > 0"
    v-model:expanded="expanded"
    :breakdown="task.breakdown.value"
    :leader="leader"
    :project-id="projects.selected?.id"
    :item-id="item.id"
    :stage-usage="stageUsage"
    :editable="canEditMicrotasks"
    :saving-step-id="plan.savingStepId.value"
    :edit-error="plan.editError.value"
    @open-stage="emit('openStage', $event)"
    @save-step="plan.saveStep"
  />

  <AcceptanceCriteria
    v-if="plan.artifact.value?.criteria.length"
    :title="t('backlog.plan.planCriteriaTitle')"
    :criteria="plan.artifact.value.criteria"
    data-testid="plan-criteria-in-card"
    @toggle="plan.toggleCriterion"
  />
</template>
