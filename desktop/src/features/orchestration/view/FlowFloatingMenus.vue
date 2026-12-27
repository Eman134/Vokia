<script setup lang="ts">
import { Crown, SlidersHorizontal, Trash2 } from 'lucide-vue-next'
import { computed } from 'vue'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { VIEW_COPY } from '../orchestrationLabels'
import type { AlignAxis, AlignMode, FlowDraft } from '../useFlowDraft'
import { floatingMenuStyle } from './flowViewShared'
import type { FlowEditing } from './useFlowEditing'
import type { FlowSelection } from './useFlowSelection'

const NODE_MENU_WIDTH_PX = 242
const ALIGN_MENU_WIDTH_PX = 212
const ALIGN_ICON_SIZE = 16
const MENU_CLASSES = 'fixed z-40 rounded-md border border-line bg-surface p-1 shadow-paper'

const props = defineProps<{ selection: FlowSelection; draft: FlowDraft; editing: FlowEditing }>()
const selection = props.selection

const isSelectedLeader = computed(
  () => selection.nodeActionMenu.value !== null && props.draft.completed.value.startAgent === selection.nodeActionMenu.value.agent,
)

const alignActions = computed<{ mode: AlignMode; axis: AlignAxis; label: string; path: string }[]>(() => [
  { mode: 'center', axis: 'vertical', label: VIEW_COPY.alignCenterVertical, path: 'M12 2v20M7 6h10v4H7zM9 14h6v4H9z' },
  { mode: 'center', axis: 'horizontal', label: VIEW_COPY.alignCenterHorizontal, path: 'M2 12h20M6 7v10h4V7zM14 9v6h4V9z' },
  { mode: 'border', axis: 'vertical', label: VIEW_COPY.alignBorderVertical, path: 'M4 2v20M8 6h10v4H8zM8 14h6v4H8z' },
  { mode: 'border', axis: 'horizontal', label: VIEW_COPY.alignBorderHorizontal, path: 'M2 4h20M6 8h4v10H6zM14 8h4v6h-4z' },
])

function organize(mode: AlignMode, axis: AlignAxis): void {
  props.draft.alignAgents(mode, axis, selection.group.value)
}

function promoteLeader(): void {
  const menu = selection.nodeActionMenu.value
  if (!menu) return
  props.draft.setLeader(menu.agent)
  selection.clear()
}

function removeNode(): void {
  const menu = selection.nodeActionMenu.value
  if (!menu) return
  props.editing.removeFromFlow(menu.agent)
}
</script>

<template>
  <div
    v-if="selection.nodeActionMenu.value"
    :class="[MENU_CLASSES, 'flex items-center gap-0.5']"
    :style="floatingMenuStyle(selection.nodeActionMenu.value, NODE_MENU_WIDTH_PX)"
    @pointerdown.stop
  >
    <UiButton variant="quiet" size="sm" @press="selection.openNodeConfig">
      <UiIcon :icon="SlidersHorizontal" :size="13" />
      <span>{{ VIEW_COPY.configure }}</span>
    </UiButton>
    <UiTooltip v-if="!isSelectedLeader" :text="VIEW_COPY.setLeader">
      <UiButton variant="quiet" size="sm" class="px-2" :aria-label="VIEW_COPY.setLeader" @press="promoteLeader">
        <UiIcon :icon="Crown" :size="13" />
      </UiButton>
    </UiTooltip>
    <UiTooltip :text="VIEW_COPY.removeAgent">
      <UiButton variant="quiet" size="sm" class="px-2 text-danger" :aria-label="VIEW_COPY.removeAgent" @press="removeNode">
        <UiIcon :icon="Trash2" :size="13" />
      </UiButton>
    </UiTooltip>
    <UiCloseButton compact @press="selection.clear()" />
  </div>

  <div
    v-if="selection.group.value.length >= 2 && selection.alignMenuPoint.value"
    role="group"
    :aria-label="VIEW_COPY.organize"
    :class="[MENU_CLASSES, 'flex items-center gap-1']"
    :style="floatingMenuStyle(selection.alignMenuPoint.value, ALIGN_MENU_WIDTH_PX)"
    @pointerdown.stop
  >
    <UiButton
      v-for="action in alignActions"
      :key="`${action.mode}-${action.axis}`"
      variant="quiet"
      size="sm"
      :aria-label="action.label"
      :title="action.label"
      @press="organize(action.mode, action.axis)"
    >
      <svg :width="ALIGN_ICON_SIZE" :height="ALIGN_ICON_SIZE" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path :d="action.path" />
      </svg>
    </UiButton>
    <UiCloseButton compact @press="selection.clear()" />
  </div>
</template>
