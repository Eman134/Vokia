import { invoke } from '@tauri-apps/api/core'

export interface CardUsageSummary {
  inputTokens: number
  outputTokens: number
  cachedInputTokens: number
  costUsd: number
  durationMs: number
  turns: number
}

export function getCardUsageSummary(projectId: number, itemId: string): Promise<CardUsageSummary> {
  return invoke<CardUsageSummary>('get_card_usage_summary', { args: { projectId, itemId } })
}
