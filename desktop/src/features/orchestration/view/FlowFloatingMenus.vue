<script setup lang="ts">
import { computed } from 'vue'
import UiButton from '../../../ui/UiButton.vue'
import { VIEW_COPY } from '../orchestrationLabels'
import type { AlignAxis, AlignMode, FlowDraft } from '../useFlowDraft'
import { floatingMenuStyle } from './flowViewShared'
import type { FlowSelection } from './useFlowSelection'

const NODE_MENU_WIDTH_PX = 148
const ALIGN_MENU_WIDTH_PX = 184
const ALIGN_ICON_SIZE = 16
const MENU_CLASSES = 'fixed z-40 rounded-md border border-line bg-surface p-1 shadow-paper'

const props = defineProps<{ selection: FlowSelection; draft: FlowDraft }>()
const selection = props.selection

const alignActions = computed<{ mode: AlignMode; axis: AlignAxis; label: string; path: string }[]>(() => [
  { mode: 'center', axis: 'vertical', label: VIEW_COPY.alignCenterVertical, path: 'M12 2v20M7 6h10v4H7zM9 14h6v4H9z' },
  { mode: 'center', axis: 'horizontal', label: VIEW_COPY.alignCenterHorizontal, path: 'M2 12h20M6 7v10h4V7zM14 9v6h4V9z' },
  { mode: 'border', axis: 'vertical', label: VIEW_COPY.alignBorderVertical, path: 'M4 2v20M8 6h10v4H8zM8 14h6v4H8z' },
  { mode: 'border', axis: 'horizontal', label: VIEW_COPY.alignBorderHorizontal, path: 'M2 4h20M6 8h4v10H6zM14 8h4v6h-4z' },
])

function organize(mode: AlignMode, axis: AlignAxis): void {
  props.draft.alignAgents(mode, axis, selection.group.value)
}
</script>

<template>
  <div v-if="selection.nodeActionMenu.value" :class="MENU_CLASSES" :style="floatingMenuStyle(selection.nodeActionMenu.value, NODE_MENU_WIDTH_PX)" @pointerdown.stop>
    <UiButton variant="quiet" size="sm" @press="selection.openNodeConfig">{{ VIEW_COPY.configure }}</UiButton>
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
  </div>
</template>
