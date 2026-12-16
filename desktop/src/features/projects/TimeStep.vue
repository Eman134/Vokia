<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiField from '../../ui/UiField.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import { handReveal } from '../../ui/handDrawn'
import {
  SEGMENTED_ACTIVE_CLASSES,
  SEGMENTED_GROUP_CLASSES,
  SEGMENTED_INACTIVE_CLASSES,
  SEGMENTED_MARK_CLASSES,
  SEGMENTED_OPTION_CLASSES,
} from '../../ui/UiSegmented.vue'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import type { PermissionLevel } from './projectsApi'
import { useNovoProjeto, type ProjectPlaybook } from './useNovoProjeto'

const { t } = useI18n()
const wizard = useNovoProjeto()
const roster = useRoster()
const { permissionLevel, playbook, setupCommand, verificationCommands, autoScanGraph } = storeToRefs(wizard)

const playbookOptions = computed<{ id: ProjectPlaybook; label: string; hint: string }[]>(() => [
  { id: 'general', label: t('projects.wizard.playbooks.general.label'), hint: t('projects.wizard.playbooks.general.hint') },
  { id: 'dev', label: t('projects.wizard.playbooks.dev.label'), hint: t('projects.wizard.playbooks.dev.hint') },
  { id: 'research', label: t('projects.wizard.playbooks.research.label'), hint: t('projects.wizard.playbooks.research.hint') },
  { id: 'ops', label: t('projects.wizard.playbooks.ops.label'), hint: t('projects.wizard.playbooks.ops.hint') },
])

const permissionOptions = computed<{ label: string; value: PermissionLevel; hint: string }[]>(() => [
  { label: t('projects.edit.permissionRead'), value: 'leitura', hint: t('projects.edit.permissionReadHint') },
  { label: t('projects.edit.permissionEdit'), value: 'edicao', hint: t('projects.edit.permissionEditHint') },
  { label: t('projects.edit.permissionFull'), value: 'liberado', hint: t('projects.edit.permissionFullHint') },
])
const activeHint = computed(
  () => permissionOptions.value.find((o) => o.value === permissionLevel.value)?.hint ?? '',
)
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
              ? 'border-accent bg-accent-soft/70 text-ink'
              : 'border-line bg-surface-2 text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="wizard.selectPlaybook(option.id)"
        >
          <span class="text-caption font-semibold text-ink">{{ option.label }}</span>
          <span class="text-tiny text-muted">{{ option.hint }}</span>
        </button>
      </div>
    </div>

    <div class="flex flex-col gap-2">
      <span class="text-label font-medium text-ink">{{ t('projects.wizard.step2PermissionLabel') }}</span>
      <div role="group" :aria-label="t('projects.wizard.step2PermissionLabel')" :class="`${SEGMENTED_GROUP_CLASSES} w-fit`">
        <button
          v-for="option in permissionOptions"
          :key="option.value"
          type="button"
          :data-testid="`wizard-permission-${option.value}`"
          :aria-pressed="permissionLevel === option.value"
          :class="[
            `cursor-pointer ${SEGMENTED_OPTION_CLASSES}`,
            permissionLevel === option.value ? SEGMENTED_ACTIVE_CLASSES : SEGMENTED_INACTIVE_CLASSES,
          ]"
          @click="permissionLevel = option.value"
        >
          {{ option.label }}
          <UiHandLine :class="[SEGMENTED_MARK_CLASSES, handReveal(permissionLevel === option.value)]" />
        </button>
      </div>
      <p class="text-caption text-muted">{{ activeHint }}</p>
    </div>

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

    <div class="flex items-center justify-between gap-3 rounded-md border border-line bg-surface-2/40 px-3.5 py-2.5">
      <div class="flex items-center gap-2">
        <div class="flex">
          <AgentPortrait
            v-for="(agent, i) in roster.agents.slice(0, 6)"
            :key="agent.id"
            :who="agent.id"
            :size="24"
            :class="i > 0 && '-ml-1.5'"
          />
        </div>
        <span class="text-caption text-muted">
          {{ t('projects.wizard.teamCompactHint', { count: roster.agents.length }) }}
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
