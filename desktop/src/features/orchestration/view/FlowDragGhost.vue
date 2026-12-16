<script setup lang="ts">
import AgentPortrait from '../../team/AgentPortrait.vue'
import { GATEWAY_CHIP_ICON } from './flowViewShared'
import { gatewayKindOfDrag, type PaletteDragState } from './usePaletteDrag'

const GHOST_OFFSET_PX = 12
const GHOST_PORTRAIT_SIZE = 28

const props = defineProps<{ drag: PaletteDragState }>()
const drag = props.drag.drag
</script>

<template>
  <div
    v-if="drag?.dragging"
    class="pointer-events-none fixed z-50 flex items-center gap-2 rounded-md border border-line bg-surface px-2.5 py-1.5"
    :style="{ left: `${drag.x + GHOST_OFFSET_PX}px`, top: `${drag.y + GHOST_OFFSET_PX}px` }"
  >
    <svg v-if="gatewayKindOfDrag(drag.id)" width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <path :d="GATEWAY_CHIP_ICON" />
    </svg>
    <AgentPortrait v-else :who="drag.id" :size="GHOST_PORTRAIT_SIZE" />
    <span class="text-control font-semibold text-ink">{{ props.drag.label(drag.id) }}</span>
  </div>
</template>
