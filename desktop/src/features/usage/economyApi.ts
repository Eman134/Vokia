import { invoke } from '@tauri-apps/api/core'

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
