<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { AgentProfile } from '../../team/teamApi'
import type { GroupedAgentSection } from '../agentSections'
import AgentMiniCard from './AgentMiniCard.vue'
import { MINI_CARDS_GRID_CLASSES, ROW_ACTIVE_CLASSES, ROW_BASE_CLASSES, ROW_INACTIVE_CLASSES } from './agentPanelClasses'
import AgentSectionHeader from './AgentSectionHeader.vue'
import { sectionDropKey, type AgentSectionDrag } from './useAgentSectionDrag'
import type { SectionEditing } from './useSectionEditing'

const DROP_ACTIVE_CLASSES = 'rounded-md bg-accent-soft/20 ring-1 ring-accent'
const DROP_PREVIEW_CLASSES =
  'pointer-events-none flex min-w-0 items-center gap-2.5 rounded-md border-[1.5px] border-dashed border-accent bg-accent-soft/20 px-2.5 py-2 opacity-70'
const DRAGGED_ORIGIN_CLASSES = 'opacity-40'

defineProps<{
  group: GroupedAgentSection<AgentProfile>
  index: number
  selectedId: string | null
  drag: AgentSectionDrag
  editing: SectionEditing
}>()
const emit = defineEmits<{ select: [agentId: string] }>()

const { t } = useI18n()
</script>

<template>
  <section
    class="flex flex-col gap-2 p-1 transition-colors"
    :class="drag.overKey.value === sectionDropKey(group.id) && DROP_ACTIVE_CLASSES"
    :data-testid="group.id ? `agent-section-${group.id}` : 'agent-section-uncategorized'"
    :data-section-key="sectionDropKey(group.id)"
  >
    <AgentSectionHeader :group="group" :index="index" :editing="editing" />
    <template v-if="!group.collapsed">
      <div v-if="group.agents.length > 0 || drag.previewsIn(group)" :class="MINI_CARDS_GRID_CLASSES" data-testid="agents-mini-cards">
        <button
          v-for="agent in group.agents"
          :key="agent.id"
          type="button"
          :class="[
            ROW_BASE_CLASSES,
            drag.draggingId.value !== null && 'select-none',
            drag.draggingId.value === agent.id && DRAGGED_ORIGIN_CLASSES,
            selectedId === agent.id ? ROW_ACTIVE_CLASSES : ROW_INACTIVE_CLASSES,
          ]"
          :aria-pressed="selectedId === agent.id"
          @click="!drag.consumesClick() && emit('select', agent.id)"
          @pointerdown="drag.start(agent.id, $event)"
        >
          <AgentMiniCard :agent="agent" />
        </button>
        <div v-if="drag.previewsIn(group) && drag.draggingAgent.value" :class="DROP_PREVIEW_CLASSES" data-testid="agent-drop-preview">
          <AgentMiniCard :agent="drag.draggingAgent.value" plain />
        </div>
      </div>
      <p v-else class="rounded-md border border-dashed border-line px-3 py-2.5 text-caption text-faint">
        {{ t('agents.sections.emptyDropHint') }}
      </p>
    </template>
  </section>
</template>
