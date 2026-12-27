<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiField from '../../ui/UiField.vue'
import { SELECTED_CHOICE_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from '../team/AgentPortrait.vue'
import ProjectExecutionModeField from './ProjectExecutionModeField.vue'
import { PROJECT_TEAM_PRESETS, presetById } from './projectTeamPresets'
import { useNovoProjeto, type TeamSetupMode } from './useNovoProjeto'
import { useProjects } from './useProjects'

const { t } = useI18n()
const wizard = useNovoProjeto()
const projects = useProjects()
const { executionMode, playbook, teamSetupMode, copySourceProjectId, importBundleJson, setupCommand, verificationCommands, autoScanGraph } = storeToRefs(wizard)

const TEAM_SETUP_MODES: readonly TeamSetupMode[] = ['preset', 'copy', 'import']
const BUNDLE_SCHEMA = 'vokia/flow@1'
const BUNDLE_PLACEHOLDER = `{"schema": "${BUNDLE_SCHEMA}", ...}`

function onImportFile(event: Event): void {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  const reader = new FileReader()
  reader.onload = () => {
    importBundleJson.value = typeof reader.result === 'string' ? reader.result : ''
  }
  reader.readAsText(file)
  input.value = ''
}

const playbookOptions = computed(() =>
  PROJECT_TEAM_PRESETS.map((preset) => ({
    id: preset.id,
    label: t(`teamPresets.items.${preset.id}.label`),
    hint: t(`teamPresets.items.${preset.id}.hint`),
    count: preset.agents.length,
    flowName: preset.flowName,
  })),
)
const activePreset = computed(() => presetById(playbook.value))
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex flex-col gap-2">
      <span class="text-label font-medium text-ink">{{ t('projects.wizard.playbookLabel') }}</span>
      <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
        <button
          v-for="option in playbookOptions"
          :key="option.id"
          type="button"
          :aria-pressed="playbook === option.id"
          :class="[
            'flex cursor-pointer flex-col gap-0.5 rounded-md border p-3 text-left transition-colors',
            playbook === option.id
              ? SELECTED_CHOICE_CLASSES
              : 'border-line bg-surface-2 text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="wizard.selectPlaybook(option.id)"
        >
          <span class="text-caption font-semibold text-ink">{{ option.label }}</span>
          <span class="text-tiny text-muted">{{ option.hint }}</span>
        </button>
      </div>
    </div>

    <ProjectExecutionModeField v-model="executionMode" />

    <div class="grid grid-cols-1 gap-3 rounded-md border border-line bg-surface-2/50 p-3.5 sm:grid-cols-2">
      <UiField
        v-model="setupCommand"
        mono
        :label="t('projects.edit.setupCommandLabel')"
        :placeholder="t('projects.edit.setupCommandPlaceholder')"
        data-testid="wizard-setup-command"
      />
      <UiField
        v-model="verificationCommands"
        mono
        :label="t('projects.wizard.verificationGateLabel')"
        :placeholder="t('projects.wizard.verificationGatePlaceholder')"
        data-testid="wizard-verification-commands"
      />
    </div>

    <div class="flex flex-col gap-2.5 rounded-md border border-line bg-surface-2/40 p-3.5">
      <span class="text-label font-medium text-ink">{{ t('projects.wizard.teamSetup.title') }}</span>
      <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
        <button
          v-for="option in TEAM_SETUP_MODES"
          :key="option"
          type="button"
          :aria-pressed="teamSetupMode === option"
          :class="[
            'cursor-pointer rounded-md border p-2.5 text-left transition-colors',
            teamSetupMode === option
              ? SELECTED_CHOICE_CLASSES
              : 'border-line bg-surface text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="teamSetupMode = option"
        >
          <div class="text-caption font-semibold text-ink">{{ t(`projects.wizard.teamSetup.${option}.label`) }}</div>
          <div class="text-tiny text-muted">{{ t(`projects.wizard.teamSetup.${option}.hint`, { schema: BUNDLE_SCHEMA }) }}</div>
        </button>
      </div>

      <div v-if="teamSetupMode === 'copy'" class="flex flex-col gap-1.5 pt-1">
        <label for="wizard-copy-source" class="text-caption font-medium text-ink">{{ t('projects.wizard.teamSetup.sourceProject') }}</label>
        <select
          id="wizard-copy-source"
          v-model="copySourceProjectId"
          class="w-full rounded-md border border-line bg-surface px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
        >
          <option :value="null">{{ t('projects.wizard.teamSetup.selectProject') }}</option>
          <option v-for="proj in projects.projects" :key="proj.id" :value="proj.id">
            {{ proj.name }}
          </option>
        </select>
      </div>

      <div v-else-if="teamSetupMode === 'import'" class="flex flex-col gap-2 pt-1">
        <div class="flex items-center justify-between gap-2">
          <span class="text-tiny text-muted">{{ t('projects.wizard.teamSetup.pasteJson') }}</span>
          <label class="inline-flex cursor-pointer items-center gap-1 rounded border border-line bg-surface px-2 py-1 text-tiny font-medium text-ink hover:bg-hover">
            <span>{{ t('projects.wizard.teamSetup.chooseFile') }}</span>
            <input type="file" accept=".json,application/json" class="sr-only" @change="onImportFile" />
          </label>
        </div>
        <textarea
          v-model="importBundleJson"
          rows="4"
          :placeholder="BUNDLE_PLACEHOLDER"
          :aria-label="t('projects.wizard.teamSetup.import.label')"
          class="w-full rounded-md border border-line bg-surface p-2 font-mono text-tiny text-ink outline-none focus:border-accent"
        />
      </div>

      <div v-else class="flex flex-wrap items-center gap-2 pt-1">
        <div class="flex">
          <AgentPortrait
            v-for="(agent, i) in activePreset.agents"
            :key="agent.slug"
            :who="agent.avatar"
            :size="24"
            :class="i > 0 && '-ml-1.5'"
          />
        </div>
        <span class="text-caption text-muted">
          {{ t('projects.wizard.teamSetup.presetSummary', { flow: activePreset.flowName, agents: activePreset.agents.length, roles: activePreset.roles.length }) }}
        </span>
      </div>
    </div>

    <label class="flex cursor-pointer items-start gap-2.5 rounded-md border border-line bg-surface-2/40 px-3.5 py-2.5">
      <input
        v-model="autoScanGraph"
        type="checkbox"
        class="mt-0.5 size-4 cursor-pointer accent-accent"
        data-testid="wizard-auto-scan"
      />
      <span class="flex flex-col gap-0.5">
        <span class="text-caption font-medium text-ink">{{ t('projects.wizard.step2AutoScanLabel') }}</span>
        <span class="text-tiny text-muted">{{ t('projects.wizard.step2AutoScanHint') }}</span>
      </span>
    </label>

    <div class="flex items-center justify-end gap-2 pt-1">
      <UiButton variant="quiet" size="lg" data-testid="step-back" @press="wizard.back">
        {{ t('common.back') }}
      </UiButton>
      <UiButton variant="primary" size="lg" data-testid="step-next" @press="wizard.next">
        {{ t('projects.wizard.next') }}
      </UiButton>
    </div>
  </div>
</template>
