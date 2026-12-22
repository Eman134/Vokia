<script setup lang="ts">
import { MoreHorizontal, Plus } from 'lucide-vue-next'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import UiButton from '../../ui/UiButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { PROJECT_TEAM_PRESETS, applyTeamPresetToProject, type ProjectPlaybook } from '../projects/projectTeamPresets'
import { useProjects } from '../projects/useProjects'
import { useGlobalCatalog } from './useGlobalCatalog'
import AgentPortrait from '../team/AgentPortrait.vue'
import type { Agent } from '../team/events'
import { useRoster } from '../team/useRoster'
import { VIEW_COPY } from './orchestrationLabels'
import type { OrchTeam } from './orchestrationTypes'
import TeamDeleteDialog from './TeamDeleteDialog.vue'
import TeamFlowThumb from './TeamFlowThumb.vue'
import TeamEditDialog, { type TeamEdit } from './TeamEditDialog.vue'
import { forgetFlowDraft, peekFlowDraft } from './useFlowDraft'
import { useOrchestration } from './useOrchestration'

const AVATAR_SIZE = 22

type Dialog = { kind: 'edit'; team: OrchTeam | null } | { kind: 'delete'; team: OrchTeam }

defineProps<{ hideCreateButton?: boolean }>()
const emit = defineEmits<{ open: [teamId: string] }>()

const orchestration = useOrchestration()
const roster = useRoster()
const projects = useProjects()
const globalCatalog = useGlobalCatalog()
const applyingPreset = ref<ProjectPlaybook | null>(null)
const presetError = ref<string | null>(null)
const teams = computed<OrchTeam[]>(() => orchestration.snapshot?.teams ?? [])

async function applyPreset(playbook: ProjectPlaybook): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || applyingPreset.value) return
  applyingPreset.value = playbook
  presetError.value = null
  try {
    await applyTeamPresetToProject(projectId, playbook)
    await Promise.all([orchestration.load(), roster.load()])
  } catch (err) {
    presetError.value = err instanceof Error ? err.message : String(err)
  } finally {
    applyingPreset.value = null
  }
}
// Os agentes do card são os nós do fluxo do time, não o elenco inteiro do time.
function flowAgentsOf(teamId: string): Agent[] {
  return peekFlowDraft(teamId)?.agents.value ?? []
}

const dialog = ref<Dialog | null>(null)
const openMenuId = ref<string | null>(null)

function toggleMenu(teamId: string): void {
  openMenuId.value = openMenuId.value === teamId ? null : teamId
}

function openCreate(): void {
  dialog.value = { kind: 'edit', team: null }
}

defineExpose({ openCreate })

function openEdit(team: OrchTeam): void {
  openMenuId.value = null
  dialog.value = { kind: 'edit', team }
}

// Só quem está posicionado no time pode liderá-lo (o Ember nunca é posicionado).
function membersOf(teamId: string): Agent[] {
  return (orchestration.snapshot?.placements ?? [])
    .filter((placement) => placement.teamId === teamId)
    .map((placement) => placement.agentId)
}

function openDelete(team: OrchTeam): void {
  openMenuId.value = null
  dialog.value = { kind: 'delete', team }
}

async function saveEdit(edit: TeamEdit): Promise<void> {
  if (dialog.value?.kind !== 'edit') return
  const draft = { id: dialog.value.team?.id ?? null, name: edit.name, instructions: edit.instructions }
  if (await orchestration.saveTeam(draft, edit.leaderAgent)) {
    const projectId = projects.selected?.id ?? null
    const savedTeam = dialog.value.team?.id
      ? dialog.value.team
      : (orchestration.snapshot?.teams ?? []).find((item) => item.name === edit.name)
    if (savedTeam) {
      globalCatalog.setGlobal('flow', projectId, savedTeam.id, edit.isGlobal)
    }
    dialog.value = null
  }
}

// Única porta de exclusão: só o modal de confirmação chama esta função.
async function confirmDelete(): Promise<void> {
  if (dialog.value?.kind !== 'delete') return
  const { id } = dialog.value.team
  if (await orchestration.deleteTeam(id)) {
    forgetFlowDraft(id)
    dialog.value = null
  }
}

function leaderLabel(agent: Agent | null): string {
  return agent === null ? VIEW_COPY.noLeader : `${VIEW_COPY.leaderBadge}: ${roster.nameOf(agent)}`
}

function agentCountLabel(count: number): string {
  return `${count} ${count === 1 ? VIEW_COPY.agentSingular : VIEW_COPY.agentPlural}`
}

function onPointerDown(event: PointerEvent): void {
  if (openMenuId.value === null) return
  if (event.target instanceof Element && event.target.closest('[data-team-menu]')) return
  openMenuId.value = null
}

onMounted(() => window.addEventListener('pointerdown', onPointerDown))
onUnmounted(() => window.removeEventListener('pointerdown', onPointerDown))
</script>

<template>
  <section class="flex min-w-0 flex-col gap-3">
    <div v-if="!hideCreateButton" class="flex justify-end">
      <UiCreateButton @press="openCreate">{{ VIEW_COPY.newTeam }}</UiCreateButton>
    </div>

    <UiEmpty
      v-if="teams.length === 0"
      class="py-6"
      :title="VIEW_COPY.noTeams"
      text="Escolha um time pré-configurado com flow, agentes e papéis prontos — ou crie um fluxo em branco."
    >
      <template #mascot>
        <VokiaMascot look="tudo-em-dia" />
      </template>
      <template #action>
        <div class="mt-1 flex w-full max-w-[640px] flex-wrap items-center justify-center gap-2 rounded-md border border-line bg-surface/60 px-3 py-2 text-tiny">
          <div class="flex items-center gap-1.5">
            <span class="font-semibold text-ink">1. Preset</span>
            <span class="text-muted">Escolher tipo de time</span>
          </div>
          <span class="text-faint" aria-hidden="true">→</span>
          <div class="flex items-center gap-1.5">
            <span class="font-semibold text-ink">2. Ajustar</span>
            <span class="text-muted">Editar papéis e prompts</span>
          </div>
          <span class="text-faint" aria-hidden="true">→</span>
          <div class="flex items-center gap-1.5">
            <span class="font-semibold text-ink">3. Executar</span>
            <span class="text-muted">Rodar tasks no fluxo</span>
          </div>
        </div>

        <div class="mt-2 grid w-full max-w-[640px] grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
          <button
            v-for="preset in PROJECT_TEAM_PRESETS"
            :key="preset.id"
            type="button"
            :disabled="applyingPreset !== null"
            class="group flex cursor-pointer flex-col items-start gap-2 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover disabled:cursor-wait disabled:opacity-60"
            @click="applyPreset(preset.id)"
          >
            <div class="flex w-full items-center justify-between gap-2">
              <span class="text-small font-semibold text-ink">{{ preset.label }}</span>
              <div class="flex -space-x-1.5">
                <AgentPortrait
                  v-for="agent in preset.agents.slice(0, 4)"
                  :key="agent.slug"
                  :who="agent.avatar"
                  :size="18"
                />
              </div>
            </div>
            <span class="line-clamp-2 text-tiny text-muted">{{ preset.hint }}</span>
            <span class="font-mono text-[10px] text-faint">
              {{ applyingPreset === preset.id ? 'Aplicando...' : `${preset.agents.length} agentes · ${preset.roles.length} roles` }}
            </span>
          </button>
        </div>

        <p v-if="presetError" role="alert" class="mt-2 text-tiny text-danger">{{ presetError }}</p>

        <div class="mt-2">
          <UiButton variant="quiet" size="sm" @press="openCreate">
            <UiIcon :icon="Plus" :size="14" />
            <span>{{ VIEW_COPY.newTeam }}</span>
          </UiButton>
        </div>
      </template>
    </UiEmpty>
    <ul v-else class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-2.5 p-0">
      <li
        v-for="team in teams"
        :key="team.id"
        class="group flex min-w-0 flex-col rounded-md border border-line bg-surface transition-[border-color,box-shadow,background-color] duration-150 hover:border-graphite-soft hover:shadow-paper motion-reduce:transition-none"
      >
        <div class="flex min-w-0 items-center gap-2 px-3 pt-2.5">
          <button type="button" class="min-w-0 flex-1 cursor-pointer truncate text-left text-control font-semibold text-ink" @click="emit('open', team.id)">
            {{ team.name }}
          </button>
          <div class="relative shrink-0" data-team-menu>
            <UiButton variant="quiet" size="sm" class="px-1.5" :aria-label="VIEW_COPY.teamMenu" :title="VIEW_COPY.teamMenu" @press="toggleMenu(team.id)">
              <UiIcon :icon="MoreHorizontal" :size="15" />
            </UiButton>
            <div
              v-if="openMenuId === team.id"
              role="menu"
              class="absolute right-0 top-full z-20 mt-1 flex min-w-36 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
            >
              <button
                type="button"
                role="menuitem"
                class="cursor-pointer rounded-sm px-2.5 py-1.5 text-left text-caption text-ink hover:bg-hover"
                @click="openEdit(team)"
              >
                {{ VIEW_COPY.editTeam }}
              </button>
              <button
                type="button"
                role="menuitem"
                class="cursor-pointer rounded-sm px-2.5 py-1.5 text-left text-caption text-danger hover:bg-hover"
                @click="openDelete(team)"
              >
                {{ VIEW_COPY.removeTeam }}
              </button>
            </div>
          </div>
        </div>
        <button type="button" class="flex min-w-0 flex-1 cursor-pointer flex-col gap-2.5 px-3 pb-3 pt-2 text-left" @click="emit('open', team.id)">
          <TeamFlowThumb :draft="peekFlowDraft(team.id)" />
          <div class="flex items-center justify-between gap-2 text-meta text-muted">
            <span class="truncate">{{ leaderLabel(team.leaderAgent) }}</span>
            <span class="shrink-0 tabular-nums">{{ agentCountLabel(flowAgentsOf(team.id).length) }}</span>
          </div>
          <span v-if="flowAgentsOf(team.id).length > 0" class="flex flex-wrap gap-1">
            <span v-for="agent in flowAgentsOf(team.id)" :key="agent" :title="roster.nameOf(agent)" class="inline-flex">
              <AgentPortrait :who="agent" :size="AVATAR_SIZE" />
            </span>
          </span>
        </button>
      </li>
    </ul>

    <TeamEditDialog
      v-if="dialog?.kind === 'edit'"
      :title="dialog.team === null ? VIEW_COPY.newTeam : VIEW_COPY.editTeamTitle"
      :initial-name="dialog.team?.name ?? ''"
      :initial-instructions="dialog.team?.instructions ?? ''"
      :initial-leader="dialog.team?.leaderAgent ?? null"
      :initial-global="dialog.team ? globalCatalog.isGlobal('flow', projects.selected?.id, dialog.team.id) : false"
      :members="dialog.team === null ? [] : membersOf(dialog.team.id)"
      @save="saveEdit"
      @cancel="dialog = null"
    />
    <TeamDeleteDialog
      v-else-if="dialog?.kind === 'delete'"
      :team-name="dialog.team.name"
      @confirm="confirmDelete"
      @cancel="dialog = null"
    />
  </section>
</template>
