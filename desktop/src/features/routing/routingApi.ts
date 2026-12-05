import { invoke } from '@tauri-apps/api/core'
import type { ModelTier } from '../team/teamApi'

export type StepClass = 'research' | 'simple' | 'standard' | 'complex'
export const STEP_CLASSES: readonly StepClass[] = ['research', 'simple', 'standard', 'complex']
export type RouteReason =
  | 'research'
  | 'small-change'
  | 'regular'
  | 'large'
  | 'returned-twice'
  | 'low-first-approval'
  | 'user-choice'
  | 'advisor'

export interface RouteRule {
  tier: ModelTier | null
  effort: string | null
}

export interface RoutingTable {
  enabled: boolean
  research: RouteRule
  simple: RouteRule
  standard: RouteRule
  complex: RouteRule
}

export function fetchRoutingTable(): Promise<RoutingTable> {
  return invoke<RoutingTable>('get_routing_table')
}

export function saveRoutingTable(table: RoutingTable): Promise<RoutingTable> {
  return invoke<RoutingTable>('set_routing_table', { table })
}

export function saveStepModel(
  projectId: number,
  itemId: string,
  agent: string,
  choice: { tier: ModelTier | null; effort: string | null },
): Promise<void> {
  return invoke<void>('set_step_model', { projectId, itemId, agent, ...choice })
}
