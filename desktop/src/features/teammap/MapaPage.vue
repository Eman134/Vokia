<script setup lang="ts">
import { ArrowLeft } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { useProjects } from '../projects/useProjects'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { flowSourceFrom } from '../orchestration/flowSync'
import ModalPanel from '../orchestration/ModalPanel.vue'
import OrchestrationView from '../orchestration/OrchestrationView.vue'
import AgentActivityPanel from './AgentActivityPanel.vue'
import TeamsList from '../orchestration/TeamsList.vue'
import { VIEW_COPY } from '../orchestration/orchestrationLabels'
import { peekFlowDraft } from '../orchestration/useFlowDraft'
import { useOrchestration } from '../orchestration/useOrchestration'

const props = defineProps<{ embedded?: boolean }>()

const PAGE_BASE_CLASSES = `flex min-h-0 min-w-0 flex-1 flex-col gap-3 ${PAGE_INSET_CLASSES}`
const EMBEDDED_BASE_CLASSES = 'flex min-h-0 min-w-0 flex-1 flex-col gap-3'

const projects = useProjects()
const orchestration = useOrchestration()
const selectedTeamId = ref<string | null>(null)
const teamsListRef = ref<InstanceType<typeof TeamsList>>()
const selectedTeam = computed(
  () => orchestration.snapshot?.teams.find((team) => team.id === selectedTeamId.value) ?? null,
)
const hasSelectedTeam = computed(() => selectedTeam.value !== null)
const selectedDirty = computed(() => (selectedTeamId.value ? peekFlowDraft(selectedTeamId.value)?.dirty.value === true : false))
// Agentes posicionados em algum time: a atividade do mapa mostra todos eles.
const placedAgents = computed(() => [...new Set((orchestration.snapshot?.placements ?? []).map((placement) => placement.agentId))])
const confirmingLeave = ref(false)

watch(
  () => projects.selected?.id ?? null,
  (nextId, prevId) => {
    if (nextId !== prevId) {
      confirmingLeave.value = false
      selectedTeamId.value = null
    }
  },
)

function openCreateFlow(): void {
  teamsListRef.value?.openCreate()
}

function openTeam(teamId: string): void {
  selectedTeamId.value = teamId
}

defineExpose({ openCreateFlow, openTeam, hasSelectedTeam })

// Sair do flow com o fluxo alterado e não salvo pede confirmação; descartar volta o desenho ao que está gravado.
function backToTeams(): void {
  const teamId = selectedTeamId.value
  if (teamId !== null && peekFlowDraft(teamId)?.dirty.value) {
    confirmingLeave.value = true
    return
  }
  selectedTeamId.value = null
}

function discardAndLeave(): void {
  const teamId = selectedTeamId.value
  const snapshot = orchestration.snapshot
  if (teamId !== null && snapshot !== null) peekFlowDraft(teamId)?.load(flowSourceFrom(snapshot, teamId))
  confirmingLeave.value = false
  selectedTeamId.value = null
}
</script>

<template>
  <section :class="[props.embedded ? EMBEDDED_BASE_CLASSES : PAGE_BASE_CLASSES, selectedTeam ? 'overflow-hidden' : 'overflow-y-auto']">
    <UiPageHeader v-if="!props.embedded" :title="selectedTeam ? VIEW_COPY.flowTitle : VIEW_COPY.teamsTitle" class="shrink-0" />
    <div v-if="orchestration.snapshot === null" class="flex flex-col gap-3 py-4" :aria-label="VIEW_COPY.loadingTeams">
      <UiSkeleton class="h-24 w-full" />
      <UiSkeleton class="h-24 w-full" />
    </div>
    <template v-else-if="selectedTeam">
      <div class="flex min-w-0 shrink-0 items-center gap-2.5">
        <UiButton variant="quiet" size="sm" @press="backToTeams">
          <UiIcon :icon="ArrowLeft" :size="14" />
          <span>{{ VIEW_COPY.backToTeams }}</span>
        </UiButton>
        <span class="text-faint" aria-hidden="true">/</span>
        <h2 class="min-w-0 truncate text-control font-bold text-ink">{{ selectedTeam.name }}</h2>
        <span
          v-if="selectedDirty"
          class="shrink-0 rounded-full bg-warn-soft px-2 py-0.5 text-micro font-medium text-warn-text"
        >
          {{ VIEW_COPY.unsaved }}
        </span>
      </div>
      <OrchestrationView :key="selectedTeam.id" :team-id="selectedTeam.id" />
    </template>
    <template v-else>
      <TeamsList ref="teamsListRef" :hide-create-button="props.embedded" class="shrink-0" @open="selectedTeamId = $event" />
      <AgentActivityPanel class="shrink-0" :agents="placedAgents" />
    </template>
    <ModalPanel v-if="confirmingLeave" :title="VIEW_COPY.discardTitle" @close="confirmingLeave = false">
      <div class="flex justify-end gap-2">
        <UiButton variant="quiet" size="lg" @press="confirmingLeave = false">{{ VIEW_COPY.discardKeep }}</UiButton>
        <UiButton variant="danger" size="lg" @press="discardAndLeave">{{ VIEW_COPY.discardConfirm }}</UiButton>
      </div>
    </ModalPanel>
  </section>
</template>
