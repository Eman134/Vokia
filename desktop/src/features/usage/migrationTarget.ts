import type { CliPreset, LlmTarget, ModelTier } from '../team/teamApi'

export interface MigrationTarget {
  preset: CliPreset
  model: string
  modelTier: ModelTier | null
}

export interface MigrationCandidates {
  currentCli: string
  installed: readonly string[]
  presets: readonly CliPreset[]
  profileFallback: readonly LlmTarget[]
  globalChain: readonly LlmTarget[]
  agentTier: ModelTier | null
}

// Só a reserva configurada (do agente, depois a global) é sugerida: sem ela, o balão oferece apenas esperar.
export function pickMigrationTarget(candidates: MigrationCandidates): MigrationTarget | undefined {
  for (const entry of [...candidates.profileFallback, ...candidates.globalChain]) {
    if (entry.cli === candidates.currentCli || !candidates.installed.includes(entry.cli)) continue
    const preset = candidates.presets.find((item) => item.id === entry.cli)
    if (preset === undefined || preset.enabled === false) continue
    const explicitModel = entry.model?.trim()
    const modelTier = entry.modelTier ?? (explicitModel ? null : candidates.agentTier)
    const model = explicitModel || (modelTier ? preset.tiers[modelTier] : '') || preset.defaultModel
    return { preset, model, modelTier }
  }
  return undefined
}
