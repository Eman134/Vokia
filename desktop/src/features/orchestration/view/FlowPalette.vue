<script setup lang="ts">
import { Check, Plus } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiEmpty from '../../../ui/UiEmpty.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { placeableAgents } from '../../team/agents'
import { useRoster } from '../../team/useRoster'
import { gatewayKindLabel, gatewayLabel } from '../gatewayLabels'
import { VIEW_COPY } from '../orchestrationLabels'
import { GATEWAY_KIND_VALUES, type GatewayKind } from '../orchestrationTypes'
import DragHandleIcon from './DragHandleIcon.vue'
import { GATEWAY_CHIP_ICON } from './flowViewShared'
import type { PaletteDragState } from './usePaletteDrag'

const CHIP_PORTRAIT_SIZE = 22
const CHIP_CLASSES =
  'group flex touch-none select-none items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 py-1.5 text-left transition-colors hover:border-graphite-soft hover:bg-surface-2/60'

const props = defineProps<{ drag: PaletteDragState }>()
const { t } = useI18n()
const roster = useRoster()
// O Ember é o orquestrador: fica no início e no fim do fluxo, não no elenco que se arrasta.
const agents = computed(() => placeableAgents(roster.agents))
const drag = props.drag

function gatewayHint(kind: GatewayKind): string {
  return kind === 'paralelo' ? t('orchestration.gatewayParallelHint') : t('orchestration.gatewayExclusiveHint')
}
</script>

<template>
  <section class="flex flex-col gap-1.5">
    <div class="flex flex-wrap items-baseline justify-between gap-2">
      <h3 class="text-label font-medium text-muted">{{ VIEW_COPY.agentsTitle }}</h3>
      <span class="text-tiny text-faint">{{ t('orchestration.paletteHint') }}</span>
    </div>
    <UiEmpty v-if="agents.length === 0" :title="VIEW_COPY.noAgents" />
    <ul v-else class="m-0 flex list-none flex-wrap gap-1.5 p-0">
      <li v-for="agent in agents" :key="agent.id">
        <UiTooltip :text="drag.isGreyed(agent.id) ? t('orchestration.paletteInFlowHint') : t('orchestration.paletteHint')">
          <button
            type="button"
            :class="[
              CHIP_CLASSES,
              drag.isGreyed(agent.id) ? 'cursor-pointer border-dashed opacity-60' : 'cursor-grab active:cursor-grabbing',
            ]"
            :aria-label="agent.name"
            @pointerdown="drag.startAgent(agent.id, $event)"
          >
            <DragHandleIcon v-if="!drag.isGreyed(agent.id)" class="cursor-grab" />
            <UiIcon v-else :icon="Check" :size="12" class="text-ok" />
            <AgentPortrait :who="agent.id" :size="CHIP_PORTRAIT_SIZE" />
            <span class="text-caption font-semibold text-ink">{{ agent.name }}</span>
            <UiIcon v-if="!drag.isGreyed(agent.id)" :icon="Plus" :size="12" class="text-faint opacity-0 transition-opacity group-hover:opacity-100" />
          </button>
        </UiTooltip>
      </li>
      <li v-for="kind in GATEWAY_KIND_VALUES" :key="kind">
        <UiTooltip :text="gatewayHint(kind)">
          <button type="button" :class="[CHIP_CLASSES, 'cursor-grab active:cursor-grabbing']" :aria-label="gatewayLabel(kind)" @pointerdown="drag.startGateway(kind, $event)">
            <DragHandleIcon />
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" class="text-ink" aria-hidden="true">
              <path :d="GATEWAY_CHIP_ICON" />
              <path v-if="kind === 'paralelo'" d="M12 8v8M8 12h8" stroke-linecap="round" />
              <path v-else d="M9 9l6 6M15 9l-6 6" stroke-linecap="round" />
            </svg>
            <span class="text-caption font-semibold text-ink">{{ gatewayKindLabel(kind) }}</span>
            <UiIcon :icon="Plus" :size="12" class="text-faint opacity-0 transition-opacity group-hover:opacity-100" />
          </button>
        </UiTooltip>
      </li>
    </ul>
  </section>
</template>
