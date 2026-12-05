import { invoke } from '@tauri-apps/api/core'
import type { ModelTier } from '../team/teamApi'

export type EconomyLevel = 'normal' | 'economic'
export type EconomyAuto = 'ask' | 'on' | 'off'

export interface EconomyStatus {
  level: EconomyLevel
  auto: EconomyAuto
  engagedByAuto: boolean
}

export function fetchEconomy(): Promise<EconomyStatus> {
  return invoke<EconomyStatus>('get_economy_level')
}

export function saveEconomyLevel(level: EconomyLevel): Promise<EconomyStatus> {
  return invoke<EconomyStatus>('set_economy_level', { level })
}

export type WorktreeOverride = 'paralelo' | 'nunca'

export interface AgentEconomy {
  exempt: boolean
  tierCap: ModelTier | null
  effortCap: string | null
}

export interface EconomyConfig {
  tierCap: ModelTier | null
  effortCap: string | null
  agents: Record<string, AgentEconomy>
  maxParallel: number | null
  maxInstances: number | null
  turnGapSecs: number
  memoryContextChars: number
  worktreePolicy: WorktreeOverride | null
}

export function fetchEconomyConfig(): Promise<EconomyConfig> {
  return invoke<EconomyConfig>('get_economy_config')
}

export function saveEconomyConfig(config: EconomyConfig): Promise<EconomyConfig> {
  return invoke<EconomyConfig>('set_economy_config', { config })
}
