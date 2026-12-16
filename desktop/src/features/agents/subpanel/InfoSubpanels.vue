<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import UiButton from '../../../ui/UiButton.vue'
import { EXECUTION_MODE_INFO } from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { useProjects } from '../../projects/useProjects'
import { PERMISSIONS_SECTION_TITLE } from '../../settings/configuracoesSample'
import { toolTransportOf } from '../../team/presetTransport'
import { useRoster } from '../../team/useRoster'
import { INFO_BOX_CLASSES, type SubpanelProps } from './subpanelTypes'

// Seções só informativas: o que vale para o agente hoje e onde mudar.
const props = defineProps<SubpanelProps & { kind: 'files' | 'routines' | 'mcp' | 'permissions' }>()
const { t } = useI18n()
const roster = useRoster()
const projects = useProjects()
const executionMode = useExecutionMode()
const navigation = useNavigation()

const preset = computed(() => roster.presets.find((candidate) => candidate.id === props.agent.cli))
const transportLabel = computed(() => {
  const transport = toolTransportOf(preset.value)
  if (transport === 'mcp-native') return t('agents.panel.transportMcp')
  if (transport === 'vokia-cli') return t('agents.panel.transportCli')
  return t('agents.panel.transportTextOnly')
})
const permissionLabel = computed(() => EXECUTION_MODE_INFO[executionMode.modeOf(projects.selected?.id)]?.label ?? t('agents.panel.permReadFallback'))
</script>

<template>
  <div class="flex flex-col gap-3">
    <p v-if="kind === 'files'" class="text-caption text-muted">{{ t('agents.subpanel.filesHint') }}</p>
    <div v-else-if="kind === 'routines'" :class="[INFO_BOX_CLASSES, 'text-muted']">
      <p class="font-medium text-ink">{{ t('agents.subpanel.routinesZero') }}</p>
      <p class="mt-1">{{ t('agents.subpanel.routinesHint') }}</p>
    </div>
    <div v-else-if="kind === 'mcp'" :class="INFO_BOX_CLASSES">
      <p class="font-medium text-ink">{{ t('agents.subpanel.activeTransport', { transport: transportLabel }) }}</p>
      <p class="mt-1 text-muted">{{ t('agents.subpanel.mcpHint', { provider: preset?.label ?? agent.cli }) }}</p>
    </div>
    <template v-else>
      <div :class="INFO_BOX_CLASSES">
        <p class="font-medium text-ink">{{ t('agents.subpanel.projectMode', { mode: permissionLabel }) }}</p>
        <p class="mt-1 text-muted">{{ t('agents.subpanel.permissionsHint') }}</p>
      </div>
      <div class="flex justify-end">
        <UiButton variant="quiet" size="sm" @press="navigation.openSettingsSection(PERMISSIONS_SECTION_TITLE)">{{ t('agents.subpanel.configurePermissions') }}</UiButton>
      </div>
    </template>
  </div>
</template>
