import { onBeforeUnmount, ref, watch, type Ref } from 'vue'
import { useErrorBalloon } from '../../balloon/useErrorBalloon'
import type { ModelSelectionPayload } from '../../providers/ProviderModelPickerModal.vue'
import { DEFAULT_MODEL_TIER, type AgentDraft, type AgentProfile, type LlmTarget, type ModelTier } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'
import { buildDraft } from './agentDraft'

const IDENTITY_SAVE_DELAY_MS = 450
const SAVED_FLASH_MS = 1500

// Edição do agente selecionado: rascunho da identidade com gravação adiada, e cada ajuste com o mesmo estado de
// gravação; a falha de qualquer ajuste sai no balão acima da ActionBar.
export function useAgentEditing(selected: Ref<AgentProfile | null>) {
  const roster = useRoster()
  const { reportError } = useErrorBalloon()
  const saving = ref(false)
  const removing = ref(false)
  const identitySaved = ref(false)
  const draft = ref({ name: '', title: '', description: '' })
  let identityTimer: ReturnType<typeof setTimeout> | null = null

  function cancelIdentitySave(): void {
    if (identityTimer) clearTimeout(identityTimer)
    identityTimer = null
  }

  watch(
    selected,
    (agent, previous) => {
      if (agent?.id !== previous?.id) {
        cancelIdentitySave()
      }
      draft.value = { name: agent?.name ?? '', title: agent?.title ?? '', description: agent?.description ?? '' }
    },
    { immediate: true },
  )

  async function run(task: () => Promise<unknown>, busy = saving): Promise<boolean> {
    busy.value = true
    try {
      await task()
      return true
    } catch (error) {
      reportError(error)
      return false
    } finally {
      busy.value = false
    }
  }

  async function patch(changes: Partial<AgentDraft>): Promise<void> {
    const agent = selected.value
    if (!agent) return
    if (await run(() => roster.update(agent.id, buildDraft(agent, changes)))) {
      identitySaved.value = true
      setTimeout(() => (identitySaved.value = false), SAVED_FLASH_MS)
    }
  }

  function identityChanges(agent: AgentProfile): Partial<AgentDraft> | null {
    const name = draft.value.name.trim()
    const title = draft.value.title.trim() || null
    const description = draft.value.description.trim() || null
    if (!name) return null
    if (name === agent.name && title === (agent.title ?? null) && description === (agent.description ?? null)) return null
    return { name, title, description }
  }

  // Agente embutido não muda de identidade; o próprio grava sozinho pouco depois da última tecla.
  function scheduleIdentitySave(): void {
    const agent = selected.value
    if (!agent || agent.builtin) return
    cancelIdentitySave()
    identityTimer = setTimeout(() => {
      const changes = identityChanges(agent)
      if (changes) void patch(changes)
    }, IDENTITY_SAVE_DELAY_MS)
  }

  async function setFollowPrimary(follow: boolean): Promise<void> {
    const agent = selected.value
    if (!agent) return
    // Quem passa a seguir o provedor principal precisa de um nível; o modelo próprio fica guardado para quando deixar de seguir.
    const modelTier = agent.modelTier ?? (follow ? DEFAULT_MODEL_TIER : null)
    if (!agent.builtin) return patch({ followDefaultLlm: follow, modelTier })
    await run(() =>
      roster.updateBuiltin(agent.id, {
        cli: agent.cli,
        modelTier,
        model: agent.modelTier ? null : agent.model,
        reasoningEffort: agent.reasoningEffort ?? null,
        fallback: agent.fallback,
        followDefaultLlm: follow,
        economyModel: agent.economyModel ?? null,
      }),
    )
  }

  // Quem segue o provedor principal escolhe só o nível; o modelo sai da tabela de níveis do provedor ativo.
  async function setFollowTier(tier: ModelTier): Promise<void> {
    const agent = selected.value
    if (!agent) return
    if (!agent.builtin) return patch({ modelTier: tier, model: '' })
    await run(() =>
      roster.updateBuiltin(agent.id, {
        cli: agent.cli,
        modelTier: tier,
        model: null,
        reasoningEffort: agent.reasoningEffort ?? null,
        fallback: agent.fallback,
        followDefaultLlm: true,
        economyModel: agent.economyModel ?? null,
      }),
    )
  }

  async function selectModel(payload: ModelSelectionPayload): Promise<void> {
    const agent = selected.value
    if (!agent) return
    await run(() => {
      if (agent.builtin) {
        return roster.updateBuiltin(agent.id, {
          cli: payload.cli,
          modelTier: null,
          model: payload.model,
          reasoningEffort: payload.reasoningEffort,
          fallback: agent.fallback,
          followDefaultLlm: false,
          economyModel: agent.economyModel ?? null,
        })
      }
      // Comando próprio vale só para a CLI em que foi escrito; ao trocar, volta ao padrão do provedor.
      const command = payload.cli !== agent.cli ? '' : agent.command
      return roster.update(
        agent.id,
        buildDraft(agent, { cli: payload.cli, model: payload.model, modelTier: null, reasoningEffort: payload.reasoningEffort, followDefaultLlm: false, command }),
      )
    })
  }

  async function setEconomyModel(target: LlmTarget | null): Promise<void> {
    const agent = selected.value
    if (!agent) return
    if (!agent.builtin) return patch({ economyModel: target })
    await run(() =>
      roster.updateBuiltin(agent.id, {
        cli: agent.cli,
        modelTier: agent.modelTier ?? null,
        model: agent.modelTier ? null : agent.model,
        reasoningEffort: agent.reasoningEffort ?? null,
        fallback: agent.fallback,
        followDefaultLlm: agent.followDefaultLlm,
        economyModel: target,
      }),
    )
  }

  async function selectEconomyModel(payload: ModelSelectionPayload): Promise<void> {
    await setEconomyModel({
      cli: payload.cli,
      modelTier: null,
      model: payload.model,
      reasoningEffort: payload.reasoningEffort,
    })
  }

  async function clearEconomyModel(): Promise<void> {
    await setEconomyModel(null)
  }

  async function remove(): Promise<boolean> {
    const agent = selected.value
    if (!agent || removing.value) return false
    return run(() => roster.remove(agent.id), removing)
  }

  onBeforeUnmount(cancelIdentitySave)

  return {
    saving,
    removing,
    identitySaved,
    draft,
    scheduleIdentitySave,
    patch,
    setFollowPrimary,
    setFollowTier,
    selectModel,
    selectEconomyModel,
    clearEconomyModel,
    remove,
  }
}

export type AgentEditing = ReturnType<typeof useAgentEditing>
