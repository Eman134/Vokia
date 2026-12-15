import { invoke } from '@tauri-apps/api/core'

export interface CardUsageSummary {
  inputTokens: number
  outputTokens: number
  cachedInputTokens: number
  costUsd: number
  durationMs: number
  turns: number
  budgetUsd: number | null
  preferredProvider: string | null
  preferredModel: string | null
}

export function getCardUsageSummary(projectId: number, itemId: string): Promise<CardUsageSummary> {
  return invoke<CardUsageSummary>('get_card_usage_summary', { args: { projectId, itemId } })
}

export function setCardBudgetAndModel(args: {
  projectId: number
  itemId: string
  budgetUsd: number | null
  preferredProvider: string | null
  preferredModel: string | null
}): Promise<void> {
  return invoke<void>('set_card_budget_and_model', { args })
}
