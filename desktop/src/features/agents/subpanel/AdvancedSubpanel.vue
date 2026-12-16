<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiConfirm from '../../../ui/UiConfirm.vue'
import UiField from '../../../ui/UiField.vue'
import { useRoster } from '../../team/useRoster'
import { COMMAND_LABEL, DELETE_AGENT_CONFIRM_LABEL, DELETE_AGENT_MESSAGE, DELETE_LABEL, RESTORE_DEFAULT_LABEL } from '../agentesCopy'
import type { AgentPatch, SubpanelProps } from './subpanelTypes'

const props = defineProps<SubpanelProps>()
const emit = defineEmits<{ patch: [changes: AgentPatch]; remove: [] }>()
const { t } = useI18n()
const roster = useRoster()
const commandDraft = ref(props.agent.command)
const defaultCommand = computed(() => roster.presets.find((preset) => preset.id === props.agent.cli)?.defaultCommand ?? '')

watch(
  () => props.agent.command,
  (command) => {
    commandDraft.value = command
  },
)

function save(): void {
  const command = commandDraft.value.trim()
  if (command !== props.agent.command) emit('patch', { command })
}

// Comando vazio volta a usar o padrão do provedor.
function restoreDefault(): void {
  commandDraft.value = ''
  if (props.agent.command !== '') emit('patch', { command: '' })
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between gap-2">
        <span class="text-label font-medium text-muted">{{ COMMAND_LABEL }}</span>
        <button
          v-if="!agent.builtin && agent.command !== ''"
          type="button"
          :class="['cursor-pointer text-caption text-accent hover:underline', INK_FOCUS_CLASSES]"
          @click="restoreDefault"
        >
          {{ RESTORE_DEFAULT_LABEL }}
        </button>
      </div>
      <div class="flex items-end gap-2">
        <UiField v-model="commandDraft" class="min-w-0 flex-1" :label="COMMAND_LABEL" :placeholder="defaultCommand" :disabled="agent.builtin || saving" />
        <UiButton v-if="!agent.builtin" variant="quiet" size="sm" :disabled="saving || commandDraft.trim() === agent.command" @press="save">
          {{ t('common.save') }}
        </UiButton>
      </div>
    </div>

    <div class="rounded-md border border-line bg-surface-2 px-3.5 py-2.5 text-caption text-muted">
      <p class="font-medium text-ink">{{ t('agents.subpanel.queueOrSteerTitle') }}</p>
      <p class="mt-1">{{ t('agents.subpanel.queueOrSteerHint') }}</p>
    </div>

    <div v-if="!agent.builtin" class="mt-2 flex items-center justify-between border-t border-line pt-4">
      <span class="text-caption text-muted">{{ t('agents.subpanel.dangerZone') }}</span>
      <UiConfirm :label="DELETE_LABEL" :message="DELETE_AGENT_MESSAGE" :confirm-label="DELETE_AGENT_CONFIRM_LABEL" :busy="removing" @confirm="emit('remove')" />
    </div>
  </div>
</template>
