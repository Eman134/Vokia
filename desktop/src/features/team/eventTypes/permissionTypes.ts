import type { ExecutionMode } from '../../permissions/executionModes'
import type { Agent } from './messageTypes'

export type PermissionOutcome = 'allowed' | 'denied' | 'expired'

export type PermissionResultOutcome = PermissionOutcome | 'project-rule' | AutoApprovalMode

/** Modos que aprovam pedidos sozinhos, sem regra salva. */

export type AutoApprovalMode = Extract<ExecutionMode, 'auto' | 'bypass'>

export interface FeedPermissionResult {
  type: 'permission-result'
  agent: Agent
  detail: string
  outcome: PermissionResultOutcome
  time: number
  channelId?: number
  itemId?: string
}

export interface VokiaPermission {
  type: 'permission'
  id: string
  agent: Agent
  tool: string
  detail: string
  projectId: number | null
  expiresAt: number
  approvedBefore: number
  suggestAlways: boolean
  rootCommand?: string | null
  channelId?: number
  itemId?: string
  roomId?: string
}

export interface VokiaPermissionClosed {
  type: 'permission-closed'
  id: string
  projectId: number | null
  outcome: PermissionOutcome
}

export interface VokiaPermissionByRule {
  type: 'permission-by-rule'
  agent: Agent
  detail: string
  projectId: number | null
  /** Presente quando a aprovação veio do modo de execução do projeto, e não de uma regra salva. */
  mode?: AutoApprovalMode
  channelId?: number
  itemId?: string
}

export interface VokiaExecutionModeChanged {
  type: 'execution-mode-changed'
  projectId: number
  itemId?: string
  channelId?: number
  roomId?: string
  mode: ExecutionMode
}
