import { computed, ref, watch } from 'vue'
import { useErrorBalloon } from '../../balloon/useErrorBalloon'
import { AVATAR_PROFILES } from '../../identities/avatarProfiles'
import { DEFAULT_MODEL_TIER, type AgentDraft, type AgentProfile, type LlmTarget, type ModelTier } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'
import { useRoles } from '../useRoles'
import { useAgentModelChoice } from './useAgentModelChoice'

// O backend recusa o comando com mensagens que citam o comando ou a flag, em qualquer dos idiomas.
const COMMAND_ERROR_MARKERS = ['comando', 'command', 'flag']

function isCommandError(text: string): boolean {
  const lowered = text.toLowerCase()
  return COMMAND_ERROR_MARKERS.some((marker) => lowered.includes(marker))
}

function firstFreeAvatar(usedAvatars: ReadonlySet<string>): string {
  return (AVATAR_PROFILES.find((profile) => !usedAvatars.has(profile.id)) ?? AVATAR_PROFILES[0]).id
}

// Estado e gravação do diálogo de agente: identidade, modelo (via useAgentModelChoice) e provedor reserva.
export function useAgentForm(agent: AgentProfile | undefined) {
  const roster = useRoster()
  const roles = useRoles()
  const { reportError } = useErrorBalloon()
  const choice = useAgentModelChoice(agent)

  const name = ref(agent?.name ?? '')
  // O agente aponta para o papel pelo id; o nome é só o que se mostra.
  const roleId = ref(agent?.roleId ?? roles.roles.find((candidate) => candidate.name === agent?.role)?.id ?? '')
  const role = computed(() => roles.roles.find((candidate) => candidate.id === roleId.value)?.name ?? agent?.role ?? '')
  const title = ref(agent?.title ?? '')
  const description = ref(agent?.description ?? '')
  const avatar = ref(agent?.avatar ?? firstFreeAvatar(new Set(roster.agents.map((candidate) => candidate.avatar))))
  const fallbackCli = ref(agent?.fallback[0]?.cli ?? '')
  const fallbackTier = ref<ModelTier>(agent?.fallback[0]?.modelTier ?? DEFAULT_MODEL_TIER)
  const submitting = ref(false)
  // Erro de comando recusado pelo backend: o único que fica junto do campo.
  const failure = ref<string | null>(null)

  // O próprio agente em edição mantém o avatar dele; os demais aparecem como em uso.
  const avatarOwners = computed<Record<string, string>>(() =>
    Object.fromEntries(roster.agents.filter((candidate) => candidate.id !== agent?.id).map((candidate) => [candidate.avatar, candidate.name])),
  )

  const commandError = computed(() => failure.value ?? undefined)

  watch(choice.command, () => {
    if (commandError.value) failure.value = null
  })

  const hasModel = computed(() => choice.followDefaultLlm.value || (choice.cli.value !== '' && choice.effectiveModel.value !== ''))
  const canSave = computed(() => {
    if (submitting.value) return false
    if (choice.isBuiltin) return hasModel.value
    return name.value.trim() !== '' && roleId.value !== '' && hasModel.value
  })

  function fallbackList(): LlmTarget[] {
    if (!fallbackCli.value) return []
    const target = roster.presets.find((candidate) => candidate.id === fallbackCli.value)
    const model = target?.tiers?.[fallbackTier.value]?.trim() || target?.defaultModel || ''
    return [{ cli: fallbackCli.value, modelTier: fallbackTier.value, model }]
  }

  // Campos que o diálogo não edita (cor, pastas, notificações, reserva) seguem como estavam no agente.
  function draft(fallback: LlmTarget[]): AgentDraft {
    return {
      name: name.value,
      role: role.value,
      roleId: roleId.value || null,
      avatar: avatar.value,
      cli: choice.cli.value,
      model: choice.effectiveModel.value,
      modelTier: choice.selectedTier.value,
      reasoningEffort: choice.effectiveEffort.value,
      command: choice.command.value.trim(),
      followDefaultLlm: choice.followDefaultLlm.value,
      fallback,
      economyModel: choice.economyModel.value,
      title: title.value.trim() || null,
      description: description.value.trim() || null,
      chatColor: agent?.chatColor ?? null,
      extraDirs: agent?.extraDirs ?? [],
      notificationMode: agent?.notificationMode ?? null,
      backupMode: agent?.backupMode ?? null,
    }
  }

  function persist(): Promise<AgentProfile> {
    const fallback = fallbackList()
    if (agent?.builtin) {
      return roster.updateBuiltin(agent.id, {
        cli: choice.cli.value,
        modelTier: choice.selectedTier.value,
        model: choice.effectiveModel.value,
        reasoningEffort: choice.effectiveEffort.value,
        fallback,
        followDefaultLlm: choice.followDefaultLlm.value,
        economyModel: choice.economyModel.value,
      })
    }
    return agent ? roster.update(agent.id, draft(fallback)) : roster.create(draft(fallback))
  }

  // Devolve o perfil gravado, ou null com a falha em `failure`.
  async function save(): Promise<AgentProfile | null> {
    if (!canSave.value) return null
    submitting.value = true
    failure.value = null
    try {
      return await persist()
    } catch (cause) {
      const text = String(cause)
      // Só o erro do comando fica junto do campo; as demais falhas saem no balão.
      if (isCommandError(text)) failure.value = text
      else reportError(text)
      return null
    } finally {
      submitting.value = false
    }
  }

  function restoreDefaultCommand(): void {
    choice.command.value = ''
    failure.value = null
  }

  return {
    choice,
    name,
    role,
    roleId,
    title,
    description,
    avatar,
    avatarOwners,
    fallbackCli,
    fallbackTier,
    submitting,
    commandError,
    canSave,
    save,
    restoreDefaultCommand,
  }
}

export type AgentForm = ReturnType<typeof useAgentForm>
