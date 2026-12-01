import { invoke } from '@tauri-apps/api/core'

export interface DecisionScore {
  score: number
  maxScore: number
  confidence: number
  issues: string[]
  suggestions: string[]
}

export async function evaluatePromptQuality(text: string): Promise<DecisionScore> {
  return invoke<DecisionScore>('evaluate_prompt_quality', { text })
}

export async function evaluatePlanQuality(text: string): Promise<DecisionScore> {
  return invoke<DecisionScore>('evaluate_plan_quality', { text })
}
