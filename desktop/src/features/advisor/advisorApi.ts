import { invoke } from '@tauri-apps/api/core'
import type { ModelTier } from '../team/teamApi'

export type AdvisorMode = 'off' | 'ask' | 'auto'

export interface AdvisorSettings {
  mode: AdvisorMode
  triage: boolean
  delegationReview: boolean
  review: boolean
  reevaluate: boolean
  handoffQa: boolean
  lightTier: ModelTier
  consultTier: ModelTier
  maxConsultsPerStep: number
  maxReviewRounds: number
}

export interface AdvisorConfig {
  defaults: AdvisorSettings
  projects: Record<string, AdvisorSettings>
}

export function fetchAdvisorConfig(): Promise<AdvisorConfig> {
  return invoke<AdvisorConfig>('get_advisor_config')
}

// Sem projeto, altera o padrão do app; com projeto e sem ajustes, devolve o projeto ao padrão.
export function saveAdvisorConfig(projectId: number | null, settings: AdvisorSettings | null): Promise<AdvisorConfig> {
  return invoke<AdvisorConfig>('set_advisor_config', { projectId, settings })
}
