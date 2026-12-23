<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import BatchProgressList from './BatchProgressList.vue'
import FlowDiagram from './FlowDiagram.vue'
import { useFlowDraft } from './useFlowDraft'
import FlowDragGhost from './view/FlowDragGhost.vue'
import FlowFloatingMenus from './view/FlowFloatingMenus.vue'
import FlowPalette from './view/FlowPalette.vue'
import FlowPanels from './view/FlowPanels.vue'
import FlowToolbar from './view/FlowToolbar.vue'
import { useFlowEditing } from './view/useFlowEditing'
import { useFlowLineEditors } from './view/useFlowLineEditors'
import { useFlowSave } from './view/useFlowSave'
import { useFlowSelection } from './view/useFlowSelection'
import { useFlowShortcuts } from './view/useFlowShortcuts'
import { usePaletteDrag } from './view/usePaletteDrag'

const props = defineProps<{ teamId: string }>()

const draft = useFlowDraft(props.teamId)
const flowRef = ref<InstanceType<typeof FlowDiagram> | null>(null)
const selection = useFlowSelection(draft)
const lines = useFlowLineEditors(draft, selection)
const editing = useFlowEditing(draft, selection, lines)
const save = useFlowSave(draft, props.teamId, selection.clear)
const drag = usePaletteDrag(draft, flowRef, (id) => selection.highlight(id))
useFlowShortcuts(selection, editing, save)

const pairLimit = computed(() => save.snapshot.value?.settings.pairTurnLimit ?? 0)
const { agents, gateways, positions, endpoints, completed, curves, configOf, dirty } = draft
const { group, selectedNode, selectedLineKey } = selection
const { hint } = editing
const canAutoLayout = computed(() => agents.value.length + gateways.value.length > 0)

function focusNode(nodeId: string): void {
  selection.select(nodeId, false)
}

watch(save.snapshot, (next) => {
  if (next === null) selection.clear()
})
</script>

<template>
  <section class="relative grid min-h-0 min-w-0 flex-1 grid-cols-[minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)] gap-3">
    <BatchProgressList />
    <div class="row-start-2 flex min-h-0 min-w-0 flex-col gap-2.5">
      <FlowPalette :drag="drag" />
      <FlowToolbar
        :save="save"
        :dirty="dirty"
        :hint="hint"
        :can-auto-layout="canAutoLayout"
        :node-ids="draft.nodeIds.value"
        @auto-layout="draft.autoLayout()"
        @focus-node="focusNode"
      />
      <FlowDiagram
        ref="flowRef"
        class="min-h-0 flex-1"
        :agents="agents"
        :gateways="gateways"
        :positions="positions"
        :endpoints="endpoints"
        :links="completed"
        :curves="curves"
        :selected-agent="selectedNode"
        :group-selected="group"
        :selected-line="selectedLineKey"
        :config-of="configOf"
        :problems="save.problemMessages.value"
        @select="selection.select"
        @move-nodes="draft.moveAgents"
        @move-endpoint="draft.moveEndpoint"
        @marquee="selection.marquee"
        @clear-selection="selection.clear"
        @link="editing.link"
        @link-communication="editing.linkCommunication"
        @select-line="selection.openLine"
        @select-endpoint="selection.selectEndpoint"
        @bend="draft.setCurve"
        @set-kind="editing.setEdgeKind"
        @unlink="editing.removeEdge"
        @remove-line="editing.removeEndpointLine"
        @link-start="editing.linkStart"
        @link-end="editing.linkEnd"
      />
    </div>

    <FlowPanels :draft="draft" :selection="selection" :lines="lines" :editing="editing" :pair-limit="pairLimit" />
    <FlowFloatingMenus :selection="selection" :draft="draft" :editing="editing" />
    <FlowDragGhost :drag="drag" />
  </section>
</template>
