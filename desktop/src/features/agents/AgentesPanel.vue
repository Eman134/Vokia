<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import ProviderModelPickerModal from '../providers/ProviderModelPickerModal.vue'
import { normalizeReasoningEffort } from '../providers/providerModelCatalog'
import type { AgentProfile } from '../team/teamApi'
import { useRoster } from '../team/useRoster'
import AgentSettingsSubpanel, { type AgentSubpanelId } from './AgentSettingsSubpanel.vue'
import NewAgentDialog from './NewAgentDialog.vue'
import { DEFAULT_SECTION_ID } from './agentSections'
import AgentListPane from './panel/AgentListPane.vue'
import AgentMiniCard from './panel/AgentMiniCard.vue'
import { ROW_BASE_CLASSES } from './panel/agentPanelClasses'
import AgentSheet from './panel/AgentSheet.vue'
import { useAgentEditing } from './panel/useAgentEditing'
import { useAgentSectionDrag } from './panel/useAgentSectionDrag'
import { useAgentSummaries } from './panel/useAgentSummaries'
import { useAgentSections } from './useAgentSections'

const COLUMNS_CLASSES =
  'grid min-h-0 min-w-0 flex-1 grid-cols-1 items-start gap-4 overflow-y-auto pb-16 @3xl/page:grid-cols-[minmax(0,1fr)_minmax(0,360px)] @5xl/page:grid-cols-[minmax(0,1fr)_minmax(0,440px)]'
const DRAG_GHOST_CLASSES = 'pointer-events-none fixed z-50 rotate-1 rounded-md bg-surface opacity-90 shadow-paper'

const { t } = useI18n()
const roster = useRoster()
const sections = useAgentSections()

const selectedId = ref<string | null>(null)
const selected = computed(() => roster.agents.find((agent) => agent.id === selectedId.value) ?? roster.agents[0] ?? null)
const drag = useAgentSectionDrag()
const summaries = useAgentSummaries(selected)
const editing = useAgentEditing(selected)

const dialog = ref<{ agent?: AgentProfile } | null>(null)
const modelPickerOpen = ref(false)
const activeSubpanel = ref<AgentSubpanelId | null>(null)
let subpanelTrigger: HTMLElement | null = null

watch(
  () => roster.agents,
  (agents) => {
    if (agents.length === 0) return
    sections.seedDefaultSection(
      t('agents.sections.defaultName'),
      agents.filter((agent) => agent.builtin).map((agent) => agent.id),
    )
  },
  { immediate: true },
)

watch(
  () => selected.value?.id,
  () => (activeSubpanel.value = null),
)

function openSubpanel(id: AgentSubpanelId, event: MouseEvent): void {
  subpanelTrigger = event.currentTarget instanceof HTMLElement ? event.currentTarget : null
  activeSubpanel.value = id
}

function closeSubpanel(): void {
  activeSubpanel.value = null
  void nextTick(() => {
    subpanelTrigger?.focus()
    subpanelTrigger = null
  })
}

function onSaved(profile: AgentProfile): void {
  if (!dialog.value?.agent) sections.assignAgent(profile.id, DEFAULT_SECTION_ID)
  selectedId.value = profile.id
}

async function removeSelected(): Promise<void> {
  if (!(await editing.remove())) return
  activeSubpanel.value = null
  selectedId.value = null
}
</script>

<template>
  <div :class="COLUMNS_CLASSES">
    <AgentListPane
      :selected-id="selected?.id ?? null"
      :drag="drag"
      :summaries="summaries"
      @select="selectedId = $event"
      @new-agent="dialog = {}"
    />

    <AgentSheet
      v-if="selected"
      :agent="selected"
      :editing="editing"
      :summaries="summaries"
      @subpanel="openSubpanel"
      @pick-model="modelPickerOpen = true"
    />

    <AgentSettingsSubpanel
      v-if="selected && activeSubpanel !== null"
      :agent="selected"
      :subpanel="activeSubpanel"
      :saving="editing.saving.value"
      :removing="editing.removing.value"
      :failure="editing.failure.value"
      @back="closeSubpanel()"
      @patch="editing.patch($event)"
      @remove="removeSelected()"
      @clear-failure="editing.failure.value = null"
    />

    <ProviderModelPickerModal
      v-if="selected"
      :open="modelPickerOpen"
      :title="t('agents.form.selectModelTitle')"
      :selected-provider-id="summaries.resolvedLlm.value?.providerId ?? selected.cli"
      :selected-model="summaries.resolvedLlm.value?.model ?? selected.model"
      :selected-model-tier="selected.modelTier ?? null"
      :selected-effort="normalizeReasoningEffort(selected.reasoningEffort)"
      :allowed-provider-ids="selected.builtin ? summaries.toolCapableProviderIds.value : null"
      :show-backup-shortcut="true"
      @close="modelPickerOpen = false"
      @select="editing.selectModel"
      @open-backup="modelPickerOpen = false; activeSubpanel = 'backup'"
    />

    <NewAgentDialog v-if="dialog" :agent="dialog.agent" @saved="onSaved" @close="dialog = null" />
    <Teleport to="body">
      <div
        v-if="drag.draggingAgent.value"
        :class="[ROW_BASE_CLASSES, DRAG_GHOST_CLASSES]"
        :style="{ left: `${drag.ghost.value.x}px`, top: `${drag.ghost.value.y}px`, width: `${drag.ghost.value.width}px`, height: `${drag.ghost.value.height}px` }"
        aria-hidden="true"
      >
        <AgentMiniCard :agent="drag.draggingAgent.value" plain />
      </div>
    </Teleport>
  </div>
</template>
