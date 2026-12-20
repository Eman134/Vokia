export type * from './eventTypes/agentTypes'
export type * from './eventTypes/changeTypes'
export type * from './eventTypes/messageTypes'
export type * from './eventTypes/orchestrationTypes'
export type * from './eventTypes/permissionTypes'
export type * from './eventTypes/usageTypes'
import type { VokiaAgentActivity, VokiaAgentChildren, VokiaAgentNamed, VokiaAgentPausesChanged, VokiaAgentState, VokiaTurnContinuation, VokiaTurnPlanUpdated } from './eventTypes/agentTypes'
import type {
  VokiaArtifactsChanged,
  VokiaBacklogChanged,
  VokiaLearningSuggestionsChanged,
  VokiaOrchestrationChanged,
  VokiaProjectsChanged,
  VokiaPrototypeChanged,
  VokiaPrototypeInspectRequested,
} from './eventTypes/changeTypes'
import type { VokiaError, VokiaMessage } from './eventTypes/messageTypes'
import type { VokiaBatchProgress, VokiaConsoleLine, VokiaContextCompacted, VokiaDecision, VokiaDecisionResolved, VokiaEconomyLevelChanged, VokiaGoalState, VokiaRequestSettled, VokiaStepRouted, VokiaTaskCardUpdated, VokiaTaskResult, VokiaTaskStage } from './eventTypes/orchestrationTypes'
import type { VokiaExecutionModeChanged, VokiaPermission, VokiaPermissionByRule, VokiaPermissionClosed } from './eventTypes/permissionTypes'
import type { VokiaModelUnavailable, VokiaPlanUsage, VokiaAgentRunningOn, VokiaProviderDisabled, VokiaProviderUsageUpdated, VokiaProvidersChanged, VokiaTemporaryOverridesChanged, VokiaUsageLimit, VokiaUsageLimitFailed } from './eventTypes/usageTypes'

export const VOKIA_EVENT = 'vokia://event'

export type VokiaEvent =
  | VokiaMessage
  | VokiaAgentState
  | VokiaAgentChildren
  | VokiaAgentActivity
  | VokiaTurnPlanUpdated
  | VokiaTurnContinuation
  | VokiaError
  | VokiaPermission
  | VokiaPermissionClosed
  | VokiaPermissionByRule
  | VokiaContextCompacted
  | VokiaStepRouted
  | VokiaEconomyLevelChanged
  | VokiaExecutionModeChanged
  | VokiaDecision
  | VokiaDecisionResolved
  | VokiaPlanUsage
  | VokiaProviderUsageUpdated
  | VokiaUsageLimit
  | VokiaUsageLimitFailed
  | VokiaAgentPausesChanged
  | VokiaRequestSettled
  | VokiaConsoleLine
  | VokiaTaskResult
  | VokiaGoalState
  | VokiaBacklogChanged
  | VokiaArtifactsChanged
  | VokiaPrototypeChanged
  | VokiaPrototypeInspectRequested
  | VokiaOrchestrationChanged
  | VokiaProjectsChanged
  | VokiaAgentNamed
  | VokiaBatchProgress
  | VokiaTaskStage
  | VokiaTaskCardUpdated
  | VokiaTemporaryOverridesChanged
  | VokiaAgentRunningOn
  | VokiaModelUnavailable
  | VokiaProviderDisabled
  | VokiaProvidersChanged
  | VokiaLearningSuggestionsChanged

