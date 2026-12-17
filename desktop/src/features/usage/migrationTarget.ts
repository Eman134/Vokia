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
  needsTools: boolean
}

function usable(preset: CliPreset | undefined, candidates: MigrationCandidates): preset is CliPreset {
  if (preset === undefined || preset.enabled === false) return false
  if (preset.id === candidates.currentCli || !candidates.installed.includes(preset.id)) return false
  return !candidates.needsTools || preset.toolTransport !== 'none'
}

function targetFor(preset: CliPreset, entry: LlmTarget | undefined, agentTier: ModelTier | null): MigrationTarget {
  const explicitModel = entry?.model?.trim()
  const modelTier = entry?.modelTier ?? (explicitModel ? null : agentTier)
  const model = explicitModel || (modelTier ? preset.tiers[modelTier] : '') || preset.defaultModel
  return { preset, model, modelTier }
}

// A reserva configurada (do agente, depois a global) vem primeiro; sem ela, qualquer outro provedor instalado
// serve de opção, para o usuário nunca ficar só com "esperar" quando há onde continuar.
export function pickMigrationTargets(candidates: MigrationCandidates): MigrationTarget[] {
  const targets = new Map<string, MigrationTarget>()
  for (const entry of [...candidates.profileFallback, ...candidates.globalChain]) {
    const preset = candidates.presets.find((item) => item.id === entry.cli)
    if (usable(preset, candidates) && !targets.has(preset.id)) {
      targets.set(preset.id, targetFor(preset, entry, candidates.agentTier))
    }
  }
  for (const preset of candidates.presets) {
    if (usable(preset, candidates) && !targets.has(preset.id)) {
      targets.set(preset.id, targetFor(preset, undefined, candidates.agentTier))
    }
  }
  return [...targets.values()]
}
