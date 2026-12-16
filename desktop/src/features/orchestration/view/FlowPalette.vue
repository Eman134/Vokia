<script setup lang="ts">
import { computed } from 'vue'
import UiEmpty from '../../../ui/UiEmpty.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { placeableAgents } from '../../team/agents'
import { useRoster } from '../../team/useRoster'
import { gatewayKindLabel, gatewayLabel } from '../gatewayLabels'
import { VIEW_COPY } from '../orchestrationLabels'
import { GATEWAY_KIND_VALUES } from '../orchestrationTypes'
import DragHandleIcon from './DragHandleIcon.vue'
import { GATEWAY_CHIP_ICON } from './flowViewShared'
import type { PaletteDragState } from './usePaletteDrag'

const CHIP_PORTRAIT_SIZE = 24
const CHIP_CLASSES = 'group flex touch-none select-none items-center gap-2 rounded-md border border-line bg-surface px-2.5 py-1.5 text-left'

const props = defineProps<{ drag: PaletteDragState }>()
const roster = useRoster()
// O Ember é o orquestrador: fica no início e no fim do fluxo, não no elenco que se arrasta.
const agents = computed(() => placeableAgents(roster.agents))
const drag = props.drag
</script>

<template>
  <section class="flex flex-col gap-2">
    <h3 class="text-label font-medium text-muted">{{ VIEW_COPY.agentsTitle }}</h3>
    <UiEmpty v-if="agents.length === 0" :title="VIEW_COPY.noAgents" />
    <ul v-else class="m-0 flex list-none flex-wrap gap-2 p-0">
      <li v-for="agent in agents" :key="agent.id">
        <button
          type="button"
          :class="[CHIP_CLASSES, drag.isGreyed(agent.id) ? 'cursor-default opacity-40' : 'cursor-grab']"
          :aria-label="agent.name"
          @pointerdown="drag.startAgent(agent.id, $event)"
        >
          <DragHandleIcon class="cursor-grab" />
          <AgentPortrait :who="agent.id" :size="CHIP_PORTRAIT_SIZE" />
          <span class="text-control font-semibold text-ink">{{ agent.name }}</span>
        </button>
      </li>
      <li v-for="kind in GATEWAY_KIND_VALUES" :key="kind">
        <button type="button" :class="[CHIP_CLASSES, 'cursor-grab']" :aria-label="gatewayLabel(kind)" @pointerdown="drag.startGateway(kind, $event)">
          <DragHandleIcon />
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" class="text-ink" aria-hidden="true">
            <path :d="GATEWAY_CHIP_ICON" />
            <path v-if="kind === 'paralelo'" d="M12 8v8M8 12h8" stroke-linecap="round" />
            <path v-else d="M9 9l6 6M15 9l-6 6" stroke-linecap="round" />
          </svg>
          <span class="text-control font-semibold text-ink">{{ gatewayKindLabel(kind) }}</span>
        </button>
      </li>
    </ul>
  </section>
</template>
