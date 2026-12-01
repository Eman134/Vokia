import { invoke } from '@tauri-apps/api/core'

export interface DecisionScore {
  score: number
  maxScore: number
  confidence: number
  issues: string[]
  suggestions: string[]
  modelName: string
  samplesLearned: number
}

export async function evaluatePromptQuality(text: string): Promise<DecisionScore> {
  return invoke<DecisionScore>('evaluate_prompt_quality', { text })
}

export async function evaluatePlanQuality(text: string): Promise<DecisionScore> {
  return invoke<DecisionScore>('evaluate_plan_quality', { text })
}

export async function recordDecisionOutcome(text: string, success: boolean): Promise<number> {
  return invoke<number>('record_decision_outcome', { text, success })
}
