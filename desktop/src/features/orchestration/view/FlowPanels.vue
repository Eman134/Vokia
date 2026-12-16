<script setup lang="ts">
import FlowGatewayPanel from '../FlowGatewayPanel.vue'
import FlowLinePanel from '../FlowLinePanel.vue'
import FlowNodePanel from '../FlowNodePanel.vue'
import PanelOverlay from '../PanelOverlay.vue'
import { VIEW_COPY } from '../orchestrationLabels'
import type { FlowDraft } from '../useFlowDraft'
import type { FlowEditing } from './useFlowEditing'
import type { FlowLineEditors } from './useFlowLineEditors'
import type { FlowSelection } from './useFlowSelection'

// Painel só existe com algo selecionado; no celular ele se sobrepõe ao canvas em vez de empurrar a página.
const props = defineProps<{ draft: FlowDraft; selection: FlowSelection; lines: FlowLineEditors; editing: FlowEditing; pairLimit: number }>()
const { draft, selection, lines, editing } = props
</script>

<template>
  <PanelOverlay v-if="lines.lineEditors.value.length > 0" hide-close @close="selection.clear()">
    <FlowLinePanel
      :title="VIEW_COPY.lineTitle"
      :lines="lines.lineEditors.value"
      :pair-limit="pairLimit"
      @close="selection.clear()"
      @update="draft.setMeta"
      @set-kind="editing.setLineKind"
      @remove="editing.removeLine"
    />
  </PanelOverlay>
  <PanelOverlay v-else-if="selection.editingEnd.value" hide-close @close="selection.clear()">
    <FlowLinePanel
      :title="VIEW_COPY.endTitle"
      :lines="lines.endEditors.value"
      :pair-limit="pairLimit"
      @close="selection.clear()"
      @update="draft.setMeta"
      @set-kind="editing.setLineKind"
      @remove="editing.removeLine"
    />
  </PanelOverlay>
  <PanelOverlay v-else-if="selection.selectedNode.value && selection.nodeConfigOpen.value" hide-close @close="selection.clear()">
    <FlowNodePanel
      :key="selection.selectedNode.value"
      :agent="selection.selectedNode.value"
      :is-leader="draft.completed.value.startAgent === selection.selectedNode.value"
      :config="draft.configOf(selection.selectedNode.value)"
      @close="selection.clear()"
      @update="editing.updateSelectedConfig"
      @set-leader="editing.makeSelectedLeader"
      @remove="editing.removeFromFlow(selection.selectedNode.value)"
    />
  </PanelOverlay>
  <PanelOverlay v-else-if="selection.selectedGateway.value" hide-close @close="selection.clear()">
    <FlowGatewayPanel
      :key="selection.selectedGateway.value.id"
      :kind="selection.selectedGateway.value.kind"
      :exits="lines.gatewayExits.value"
      @close="selection.clear()"
      @set-kind="draft.setGatewayKind(selection.selectedGateway.value.id, $event)"
      @set-event="editing.setExitEvent"
      @set-default="draft.setDefaultExit(selection.selectedGateway.value.id, $event)"
      @remove="editing.removeSelectedGateway"
    />
  </PanelOverlay>
</template>
