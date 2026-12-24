<script setup lang="ts">
import { ArrowRight, Globe, MoreHorizontal, Plus, Search, X } from 'lucide-vue-next'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useProjects } from '../projects/useProjects'
import { useGlobalCatalog } from './useGlobalCatalog'
import AgentPortrait from '../team/AgentPortrait.vue'
import type { Agent } from '../team/events'
import { normalizeName, useRoster } from '../team/useRoster'
import NewFlowDialog from './NewFlowDialog.vue'
import { VIEW_COPY } from './orchestrationLabels'
import type { OrchTeam } from './orchestrationTypes'
import TeamDeleteDialog from './TeamDeleteDialog.vue'
import TeamFlowThumb from './TeamFlowThumb.vue'
import TeamPresetPicker from './TeamPresetPicker.vue'
import TeamEditDialog, { type TeamEdit } from './TeamEditDialog.vue'
import { forgetFlowDraft, peekFlowDraft } from './useFlowDraft'
import { useOrchestration } from './useOrchestration'

const AVATAR_SIZE = 22
const SEARCH_THRESHOLD = 4
const SEARCH_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface pl-8 pr-7 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

type Dialog = { kind: 'new' } | { kind: 'edit'; team: OrchTeam | null } | { kind: 'delete'; team: OrchTeam }

defineProps<{ hideCreateButton?: boolean }>()
const emit = defineEmits<{ open: [teamId: string] }>()

const orchestration = useOrchestration()
const roster = useRoster()
const projects = useProjects()
const globalCatalog = useGlobalCatalog()
const { t } = useI18n()
const query = ref('')
const teams = computed<OrchTeam[]>(() => orchestration.snapshot?.teams ?? [])
const visibleTeams = computed<OrchTeam[]>(() => {
  const key = normalizeName(query.value.trim())
  if (!key) return teams.value
  return teams.value.filter((team) => normalizeName(team.name).includes(key))
})

// Os agentes do card são os nós do desenho do flow, não o elenco inteiro do flow.
function flowAgentsOf(teamId: string): Agent[] {
  return peekFlowDraft(teamId)?.agents.value ?? []
}

function isDirty(teamId: string): boolean {
  return peekFlowDraft(teamId)?.dirty.value === true
}

function isGlobalFlow(teamId: string): boolean {
  return globalCatalog.isGlobal('flow', projects.selected?.id, teamId)
}

const dialog = ref<Dialog | null>(null)
const openMenuId = ref<string | null>(null)

function toggleMenu(teamId: string): void {
  openMenuId.value = openMenuId.value === teamId ? null : teamId
}

function openCreate(): void {
  dialog.value = { kind: 'new' }
}

function openBlank(): void {
  dialog.value = { kind: 'edit', team: null }
}

defineExpose({ openCreate })

function openEdit(team: OrchTeam): void {
  openMenuId.value = null
  dialog.value = { kind: 'edit', team }
}

// Só quem está posicionado no flow pode liderá-lo (o Ember nunca é posicionado).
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
  const isNew = dialog.value.team === null
  const draft = { id: dialog.value.team?.id ?? null, name: edit.name, instructions: edit.instructions }
  if (await orchestration.saveTeam(draft, edit.leaderAgent)) {
    await orchestration.load()
    const projectId = projects.selected?.id ?? null
    const savedTeam = dialog.value.team?.id
      ? dialog.value.team
      : (orchestration.snapshot?.teams ?? []).find((item) => item.name === edit.name)
    if (savedTeam) {
      globalCatalog.setGlobal('flow', projectId, savedTeam.id, edit.isGlobal)
    }
    dialog.value = null
    if (isNew && savedTeam) emit('open', savedTeam.id)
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

function onKeyDown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && openMenuId.value !== null) {
    event.preventDefault()
    openMenuId.value = null
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
  window.addEventListener('keydown', onKeyDown)
})
onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
  window.removeEventListener('keydown', onKeyDown)
})
</script>

<template>
  <section class="flex min-w-0 flex-col gap-3">
    <div v-if="!hideCreateButton || teams.length >= SEARCH_THRESHOLD" class="flex flex-wrap items-center justify-between gap-2">
      <div v-if="teams.length >= SEARCH_THRESHOLD" class="relative w-64 max-w-full">
        <UiIcon :icon="Search" :size="13" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
        <input
          v-model="query"
          type="text"
          :class="SEARCH_CLASSES"
          :aria-label="t('orchestration.searchFlows')"
          :placeholder="t('orchestration.searchFlows')"
          @keydown.esc.prevent="query = ''"
        />
        <button
          v-if="query"
          type="button"
          class="absolute right-1.5 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-sm text-muted hover:text-ink"
          :aria-label="t('common.cancel')"
          @click="query = ''"
        >
          <UiIcon :icon="X" :size="12" />
        </button>
      </div>
      <div v-else />
      <UiCreateButton v-if="!hideCreateButton" @press="openCreate">{{ VIEW_COPY.newTeam }}</UiCreateButton>
    </div>

    <UiEmpty
      v-if="teams.length === 0"
      class="py-6"
      :title="VIEW_COPY.noTeams"
      :text="t('teamPresets.emptyHint')"
    >
      <template #mascot>
        <VokiaMascot look="tudo-em-dia" />
      </template>
      <template #action>
        <div class="mt-1 flex w-full max-w-[640px] flex-wrap items-center justify-center gap-2 rounded-md border border-line bg-surface/60 px-3 py-2 text-tiny">
          <div class="flex items-center gap-1.5">
            <span class="font-semibold text-ink">1. {{ t('teamPresets.steps.preset') }}</span>
            <span class="text-muted">{{ t('teamPresets.steps.presetHint') }}</span>
          </div>
          <span class="text-faint" aria-hidden="true">→</span>
          <div class="flex items-center gap-1.5">
            <span class="font-semibold text-ink">2. {{ t('teamPresets.steps.adjust') }}</span>
            <span class="text-muted">{{ t('teamPresets.steps.adjustHint') }}</span>
          </div>
          <span class="text-faint" aria-hidden="true">→</span>
          <div class="flex items-center gap-1.5">
            <span class="font-semibold text-ink">3. {{ t('teamPresets.steps.run') }}</span>
            <span class="text-muted">{{ t('teamPresets.steps.runHint') }}</span>
          </div>
        </div>

        <TeamPresetPicker wide class="mt-2 max-w-[640px]" />

        <div class="mt-2">
          <UiButton variant="quiet" size="sm" @press="openBlank">
            <UiIcon :icon="Plus" :size="14" />
            <span>{{ t('teamPresets.blank') }}</span>
          </UiButton>
        </div>
      </template>
    </UiEmpty>
    <UiEmpty v-else-if="visibleTeams.length === 0" class="py-6" :title="VIEW_COPY.noTeams">
      <template #action>
        <UiButton variant="quiet" size="sm" @press="query = ''">{{ t('agents.clearFilters') }}</UiButton>
      </template>
    </UiEmpty>
    <ul v-else class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-3 p-0">
      <li
        v-for="team in visibleTeams"
        :key="team.id"
        class="group flex min-w-0 flex-col rounded-md border border-line bg-surface transition-[border-color,box-shadow,background-color] duration-150 hover:border-graphite-soft hover:shadow-paper motion-reduce:transition-none"
      >
        <div class="flex min-w-0 items-center gap-1.5 px-3 pt-2.5">
          <button type="button" class="min-w-0 flex-1 cursor-pointer truncate text-left text-control font-semibold text-ink" @click="emit('open', team.id)">
            {{ team.name }}
          </button>
          <span
            v-if="isDirty(team.id)"
            class="shrink-0 rounded-full bg-warn-soft px-1.5 py-0.5 text-micro font-medium text-warn-text"
          >
            {{ VIEW_COPY.unsaved }}
          </span>
          <span
            v-else-if="isGlobalFlow(team.id)"
            class="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-surface-2 px-1.5 py-0.5 text-micro font-medium text-muted"
            :title="t('orchestration.globalBadge')"
          >
            <UiIcon :icon="Globe" :size="10" />
            <span>{{ t('orchestration.globalBadge') }}</span>
          </span>
          <div class="relative shrink-0" data-team-menu>
            <UiButton variant="quiet" size="sm" class="px-1.5" :aria-label="VIEW_COPY.teamMenu" :aria-expanded="openMenuId === team.id" :title="VIEW_COPY.teamMenu" @press="toggleMenu(team.id)">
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
          <div class="flex items-center justify-between gap-2">
            <span v-if="flowAgentsOf(team.id).length > 0" class="flex flex-wrap gap-1">
              <span v-for="agent in flowAgentsOf(team.id)" :key="agent" :title="roster.nameOf(agent)" class="inline-flex">
                <AgentPortrait :who="agent" :size="AVATAR_SIZE" />
              </span>
            </span>
            <span v-else />
            <span class="inline-flex shrink-0 items-center gap-1 text-tiny font-medium text-accent opacity-0 transition-opacity group-hover:opacity-100 motion-reduce:transition-none">
              <span>{{ t('orchestration.openFlow') }}</span>
              <UiIcon :icon="ArrowRight" :size="12" />
            </span>
          </div>
        </button>
      </li>
    </ul>

    <NewFlowDialog v-if="dialog?.kind === 'new'" @blank="openBlank" @close="dialog = null" />
    <TeamEditDialog
      v-else-if="dialog?.kind === 'edit'"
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
