<script setup lang="ts">
import { computed } from 'vue'
import type { BacklogColumn, BacklogItem } from '../backlogTypes'
import { effectivePlanState } from '../cardAction'
import TaskCard, { type CardDensity } from '../TaskCard.vue'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { useTriage } from '../useTriage'

// Tudo que o card do quadro deriva das stores (plano, proposta, sprint, fila de triagem) sai daqui, uma vez só.
const props = defineProps<{
  item: BacklogItem
  column: BacklogColumn
  density?: CardDensity
  selectable?: boolean
  selected?: boolean
  dragging?: boolean
  floating?: boolean
}>()

const backlog = useBacklog()
const itemPlan = useItemPlan()
const triage = useTriage()

const state = computed(() => effectivePlanState(itemPlan.stateFor(props.item), props.item))
</script>

<template>
  <TaskCard
    :item="item"
    :column="column"
    :state="state"
    :plan-line="itemPlan.lineFor(item)"
    :proposal="itemPlan.proposalFor(item)"
    :sprint-name="backlog.sprintById(item.sprintId)?.name"
    :queued="triage.isQueued(item.id)"
    :density="density"
    :selectable="selectable"
    :selected="selected"
    :dragging="dragging"
    :floating="floating"
  />
</template>
