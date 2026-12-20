import type { Agent } from './messageTypes'

export interface UsageWindow {
  percent: number
  resetsAt: number
}

export interface VokiaPlanUsage {
  type: 'plan-usage'
  fiveHour: UsageWindow
  sevenDay: UsageWindow
}

export type UsageWindowKind =
  | 'five-hour'
  | 'daily'
  | 'weekly'
  | 'monthly'
  | { custom: number }

export type PaceStatus = 'sustainable' | 'above-pace'

export interface ProviderUsageWindow {
  percent: number
  resetsAt: number
  durationMins: number
  kind: UsageWindowKind
  label?: string
  rejected?: boolean
}

export interface ProviderUsageGroup {
  id: string
  label: string
  models?: string[]
  window: ProviderUsageWindow
}

export interface ProviderPlanUsage {
  providerId: string
  label?: string
  primary?: ProviderUsageWindow
  secondary?: ProviderUsageWindow
  tertiary?: ProviderUsageWindow
  groups?: ProviderUsageGroup[]
  creditsAvailable?: boolean
  resetCreditsAvailable?: number
  updatedAtMs: number
  readFailed: boolean
}

export interface UsageLimitEntry {
  providerId: string
  model: string
  resetsAt?: number
  releaseAtMs: number
  markedAtMs: number
}

export interface UsageLimitReturn {
  agent: Agent
  originalProviderId: string
  originalModel: string
  originalTier?: string | null
  fallbackProviderId: string
  fallbackModel: string
  releaseAtMs: number
}

export interface PlanUsageSnapshot {
  providers: ProviderPlanUsage[]
  activeLimits: UsageLimitEntry[]
  pendingReturns: UsageLimitReturn[]
  warnThreshold: number
  pauseThreshold: number
  fetchedAtMs: number
}

export interface VokiaProviderUsageUpdated {
  type: 'provider-usage-updated'
  usage: ProviderPlanUsage
}

export type UsageLimitWindow = 'five-hour' | 'seven-day'

export interface VokiaUsageLimit {
  type: 'usage-limit'
  agent: Agent
  projectId: number
  window: UsageLimitWindow
  resetsAt: number
  runId: number | null
}

export interface VokiaUsageLimitFailed {
  type: 'usage-limit-failed'
  agent: Agent
  projectId: number
  window?: UsageLimitWindow
  resetsAt?: number
  message: string
  channelId?: number
  itemId?: string
}

export interface FeedUsageLimitFailed extends VokiaUsageLimitFailed {
  time: number
}

export type OverrideReason = 'usage-limit' | 'model-unavailable' | 'manual-temp'

export interface TemporaryOverride {
  agent: Agent
  cli: string
  model: string
  modelTier?: string | null
  command: string
  originalCli: string
  originalModel: string
  originalTier?: string | null
  reason: OverrideReason
  appliedAt: number
  expiresAt?: number | null
}

export interface VokiaAgentRunningOn {
  type: 'agent-running-on'
  projectId: number
  agent: Agent
  cli: string
  model: string
}

export interface VokiaTemporaryOverridesChanged {
  type: 'temporary-overrides-changed'
  overrides: TemporaryOverride[]
}

export interface VokiaModelUnavailable {
  type: 'model-unavailable'
  agent: Agent
  provider: string
  model: string
  detail: string
}

export interface VokiaProviderDisabled {
  type: 'provider-disabled'
  provider: string
  label: string
  reason: string
}

export interface VokiaProvidersChanged {
  type: 'providers-changed'
}
