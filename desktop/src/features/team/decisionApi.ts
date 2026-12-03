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

export interface DecisionModelSnapshot {
  modelName: string
  version: number
  weights: Record<string, number>
  samplesLearned: number
  graphSignalsUsed: number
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

export async function saveDecisionModel(): Promise<string> {
  return invoke<string>('save_decision_model')
}

export async function exportDecisionModel(): Promise<string> {
  return invoke<string>('export_decision_model')
}

export async function importDecisionModel(json: string): Promise<DecisionModelSnapshot> {
  return invoke<DecisionModelSnapshot>('import_decision_model', { json })
}

export interface InvalidAgentModel {
  agent: string
  agentName: string
  provider: string
  model: string
  availableModels: string[]
}

export async function validateAgentModels(): Promise<InvalidAgentModel[]> {
  return invoke<InvalidAgentModel[]>('validate_agent_models')
}

export async function calibrateDecisionFromGraph(projectId: number): Promise<DecisionModelSnapshot> {
  return invoke<DecisionModelSnapshot>('calibrate_decision_from_graph', { projectId })
}

export interface RoutingCandidate {
  id: string
  name: string
  role: string
  instructions: string
}

export interface RoutingScore {
  agentId: string
  score: number
}

export interface RoutingDecision {
  agentId: string | null
  confidence: number
  scores: RoutingScore[]
  modelName: string
  samplesLearned: number
}

export async function routeMessageDecision(
  text: string,
  candidates: readonly RoutingCandidate[],
): Promise<RoutingDecision> {
  return invoke<RoutingDecision>('route_message_decision', { text, candidates })
}

export async function recordRoutingDecision(
  text: string,
  agentId: string,
  positive = true,
): Promise<number> {
  return invoke<number>('record_routing_decision', { text, agentId, positive })
}
