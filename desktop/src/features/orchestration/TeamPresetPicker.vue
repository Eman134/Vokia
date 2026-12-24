<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { PROJECT_TEAM_PRESETS, applyTeamPresetToProject, type ProjectPlaybook } from '../projects/projectTeamPresets'
import { useProjects } from '../projects/useProjects'
import { useRoles } from '../agents/useRoles'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import { useOrchestration } from './useOrchestration'

const PORTRAIT_SIZE = 18
const MAX_PORTRAITS = 4

// Três colunas só onde há largura: no diálogo cabem duas.
defineProps<{ wide?: boolean }>()
const emit = defineEmits<{ applied: [] }>()

const { t } = useI18n()
const orchestration = useOrchestration()
const roster = useRoster()
const roles = useRoles()
const projects = useProjects()
const applying = ref<ProjectPlaybook | null>(null)
const error = ref<string | null>(null)

async function apply(playbook: ProjectPlaybook): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || applying.value) return
  applying.value = playbook
  error.value = null
  try {
    await applyTeamPresetToProject(projectId, playbook)
    await Promise.all([orchestration.load(), roster.load(), roles.load()])
    emit('applied')
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  } finally {
    applying.value = null
  }
}
</script>

<template>
  <div class="flex w-full flex-col gap-2">
    <div class="grid w-full grid-cols-1 gap-2 sm:grid-cols-2" :class="wide && 'lg:grid-cols-3'">
      <button
        v-for="preset in PROJECT_TEAM_PRESETS"
        :key="preset.id"
        type="button"
        :data-testid="`team-preset-${preset.id}`"
        :disabled="applying !== null"
        class="group flex cursor-pointer flex-col items-start gap-2 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover disabled:cursor-wait disabled:opacity-60"
        @click="apply(preset.id)"
      >
        <span class="flex w-full items-center justify-between gap-2">
          <span class="text-small font-semibold text-ink">{{ t(`teamPresets.items.${preset.id}.label`) }}</span>
          <span class="flex -space-x-1.5">
            <AgentPortrait v-for="agent in preset.agents.slice(0, MAX_PORTRAITS)" :key="agent.slug" :who="agent.avatar" :size="PORTRAIT_SIZE" />
          </span>
        </span>
        <span class="line-clamp-2 text-tiny text-muted">{{ t(`teamPresets.items.${preset.id}.hint`) }}</span>
        <span class="font-mono text-micro text-faint">
          {{ applying === preset.id ? t('teamPresets.applying') : t('teamPresets.counts', { agents: preset.agents.length, roles: preset.roles.length }) }}
        </span>
      </button>
    </div>
    <p v-if="error" role="alert" class="text-tiny text-danger">{{ error }}</p>
  </div>
</template>
