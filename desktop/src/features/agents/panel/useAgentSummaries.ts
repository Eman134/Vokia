import { computed, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { EXECUTION_MODE_INFO } from '../../permissions/executionModes'
import { useExecutionMode } from '../../permissions/useExecutionMode'
import { useProjects } from '../../projects/useProjects'
import { EFFORT_LABELS, normalizeReasoningEffort } from '../../providers/providerModelCatalog'
import { useActiveLlm } from '../../providers/useActiveLlm'
import { hasToolTransport, toolTransportOf } from '../../team/presetTransport'
import type { AgentProfile } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'
import { findChatColor } from '../agentChatColors'
import { resolveAgentLlm } from '../agentPicker'

const NO_PROVIDER = '—'

// Resumo de uma linha de cada ajuste do agente, mostrado ao lado do rótulo na ficha.
export function useAgentSummaries(selected: Ref<AgentProfile | null>) {
  const { t } = useI18n()
  const roster = useRoster()
  const activeLlm = useActiveLlm()
  if (!activeLlm.loaded) void activeLlm.load()
  const executionMode = useExecutionMode()
  const projects = useProjects()

  const presetOf = (cli: string) => roster.presets.find((preset) => preset.id === cli)
  const providerLabelOf = (cli: string): string => presetOf(cli)?.label ?? cli

  const primaryProvider = computed(() => providerLabelOf(activeLlm.active.cli) || NO_PROVIDER)
  const backupProviders = computed(() =>
    activeLlm.fallback.enabled ? activeLlm.fallback.chain.map((item) => providerLabelOf(item.cli)) : [],
  )

  // Quem segue o provedor global usa o dele, não o cli/model guardados no perfil.
  const resolvedLlm = computed(() =>
    selected.value ? resolveAgentLlm(selected.value, { presets: roster.presets, activeLlm: activeLlm.active }) : null,
  )

  const model = computed(() => {
    const agent = selected.value
    const resolved = resolvedLlm.value
    if (!agent || !resolved) return ''
    const effort = normalizeReasoningEffort(agent.reasoningEffort)
    const effortText = effort ? ` · ${EFFORT_LABELS[effort]}` : ''
    const prefix = agent.followDefaultLlm ? t('agents.panel.globalDefaultPrefix') : ''
    return `${prefix}${resolved.providerLabel} · ${resolved.model}${effortText}`
  })

  const backup = computed(() => {
    const agent = selected.value
    if (!agent) return t('agents.panel.backupGlobal')
    const count = agent.fallback.length
    const models = t('agents.panel.modelsCount', { count }, count)
    if (agent.backupMode === 'ask') return t('agents.panel.backupAsk')
    if (agent.backupMode === 'auto') return t('agents.panel.backupAuto', { models })
    return count > 0 ? models : t('agents.panel.backupGlobal')
  })

  const chatColor = computed(() => findChatColor(selected.value?.chatColor))

  const notification = computed(() => {
    const mode = selected.value?.notificationMode
    if (mode === 'needs_me') return t('agents.panel.notifyNeedsMe')
    if (mode === 'mute') return t('agents.panel.notifyMute')
    return t('agents.panel.notifyDefault')
  })

  const transport = computed(() => {
    const agent = selected.value
    if (!agent) return ''
    const kind = toolTransportOf(presetOf(agent.cli))
    if (kind === 'mcp-native') return t('agents.panel.transportMcp')
    if (kind === 'vokia-cli') return t('agents.panel.transportCli')
    return t('agents.panel.transportTextOnly')
  })

  const permissions = computed(
    () => EXECUTION_MODE_INFO[executionMode.modeOf(projects.selected?.id)]?.label ?? t('agents.panel.permReadFallback'),
  )

  const folders = computed(() => {
    const count = selected.value?.extraDirs?.length ?? 0
    return count === 0 ? t('agents.panel.foldersNone') : t('agents.panel.foldersCount', { count }, count)
  })

  const instructions = computed(() => {
    const length = selected.value?.extraInstructions.trim().length ?? 0
    return length > 0 ? t('agents.panel.charsCount', { count: length }) : t('agents.panel.defaultWord')
  })

  const toolCapableProviderIds = computed(() =>
    roster.presets.filter(hasToolTransport).map((preset) => preset.id),
  )

  return {
    primaryProvider,
    backupProviders,
    model,
    resolvedLlm,
    backup,
    chatColor,
    notification,
    transport,
    permissions,
    folders,
    instructions,
    toolCapableProviderIds,
  }
}

export type AgentSummaries = ReturnType<typeof useAgentSummaries>
