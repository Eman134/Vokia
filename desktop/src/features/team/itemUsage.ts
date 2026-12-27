import type { ThreadSummary } from '../projects/projectsApi'
import type { Agent, AgentState } from './events'
import { formatCostUsd, formatThinkingDuration } from './messageUsageFormat'
import type { FeedEntry } from './timeline'

export interface ItemUsage {
  costUsd: number
  workMs: number
  turns: number
}

export interface AgentItemUsage extends ItemUsage {
  agent: Agent
}

export interface ItemUsageBreakdown {
  total: ItemUsage
  byAgent: AgentItemUsage[]
  byStage: Record<string, ItemUsage>
}

export type StoredItemUsage = Pick<ThreadSummary, 'itemId' | 'usage'>

export interface ActiveThinkingInput {
  itemId: string
  projectId: number | null | undefined
  states: Readonly<Partial<Record<Agent, AgentState>>>
  stateSince: Readonly<Partial<Record<Agent, number>>>
  stateItem: Readonly<Partial<Record<Agent, string | undefined>>>
  lastProject: Readonly<Partial<Record<Agent, number | null>>>
  now?: number
}

export const EMPTY_ITEM_USAGE: ItemUsage = { costUsd: 0, workMs: 0, turns: 0 }
export const EMPTY_ITEM_USAGE_BREAKDOWN: ItemUsageBreakdown = {
  total: EMPTY_ITEM_USAGE,
  byAgent: [],
  byStage: {},
}

function finitePositive(value: number | undefined): number {
  return value !== undefined && Number.isFinite(value) && value > 0 ? value : 0
}

function matchesItem(entryItemId: string | undefined, itemId: string): boolean {
  return entryItemId === itemId || (entryItemId?.startsWith(`${itemId}.`) ?? false)
}

function baseAgentId(agent: string): Agent {
  return agent.replace(/-\d+$/, '') as Agent
}

function addUsage(bucket: ItemUsage, costUsd: number, workMs: number, turns: number): void {
  bucket.costUsd += costUsd
  bucket.workMs += workMs
  bucket.turns += turns
}

interface UsageBuckets {
  total: ItemUsage
  byAgent: Map<Agent, ItemUsage>
  byStage: Record<string, ItemUsage>
}

function recordTurns(buckets: UsageBuckets, itemId: string, entryItemId: string, agent: string, usage: ItemUsage): void {
  const targets = [buckets.total]
  if (agent && agent !== 'user') {
    const base = baseAgentId(agent)
    const bucket = buckets.byAgent.get(base) ?? { ...EMPTY_ITEM_USAGE }
    buckets.byAgent.set(base, bucket)
    targets.push(bucket)
  }
  if (entryItemId !== itemId) targets.push((buckets.byStage[entryItemId] ??= { ...EMPTY_ITEM_USAGE }))
  for (const target of targets) addUsage(target, usage.costUsd, usage.workMs, usage.turns)
}

function messageUsage(entry: Extract<FeedEntry, { type: 'message' }>): ItemUsage {
  const thinkingMs = finitePositive(entry.activity?.thinkingMs)
  const toolsMs = (entry.activity?.tools ?? []).reduce((sum, tool) => sum + finitePositive(tool.durationMs), 0)
  return {
    costUsd: finitePositive(entry.usage?.costUsd),
    workMs: Math.max(finitePositive(entry.usage?.durationMs), thinkingMs + toolsMs),
    turns: 1,
  }
}

// O feed só tem as páginas já abertas: o total parte do que o banco somou e acrescenta as mensagens que chegaram depois.
export function itemUsageBreakdownIn(
  feed: readonly FeedEntry[],
  itemId: string,
  active?: ActiveThinkingInput,
  stored: readonly StoredItemUsage[] = [],
): ItemUsageBreakdown {
  const buckets: UsageBuckets = { total: { ...EMPTY_ITEM_USAGE }, byAgent: new Map(), byStage: {} }
  const { total, byAgent: agentMap, byStage } = buckets
  const storedUntil = new Map<string, number>()

  for (const summary of stored) {
    if (!matchesItem(summary.itemId, itemId)) continue
    for (const usage of summary.usage) {
      storedUntil.set(`${summary.itemId}/${usage.agent}`, usage.lastAt)
      recordTurns(buckets, itemId, summary.itemId, usage.agent, usage)
    }
  }

  for (const entry of feed) {
    if (entry.type !== 'message' || entry.itemId === undefined || !matchesItem(entry.itemId, itemId)) continue
    if (entry.time <= (storedUntil.get(`${entry.itemId}/${entry.from}`) ?? -1)) continue
    const usage = messageUsage(entry)
    if (usage.costUsd === 0 && usage.workMs === 0) continue
    recordTurns(buckets, itemId, entry.itemId, entry.from, usage)
  }

  if (active && active.projectId !== null && active.projectId !== undefined) {
    const now = active.now ?? Date.now()
    for (const [agent, state] of Object.entries(active.states)) {
      if (state !== 'thinking' && state !== 'sending') continue
      const targetItem = active.stateItem[agent]
      if (!matchesItem(targetItem, itemId)) continue
      if (active.lastProject[agent] !== active.projectId) continue
      const since = active.stateSince[agent]
      if (since === undefined || !Number.isFinite(since)) continue
      const liveMs = Math.max(0, now - since)
      if (liveMs <= 0) continue

      total.workMs += liveMs
      const base = baseAgentId(agent)
      let bucket = agentMap.get(base)
      if (!bucket) {
        bucket = { costUsd: 0, workMs: 0, turns: 0 }
        agentMap.set(base, bucket)
      }
      bucket.workMs += liveMs

      if (targetItem && targetItem.startsWith(`${itemId}.`)) {
        const stageBucket = (byStage[targetItem] ??= { costUsd: 0, workMs: 0, turns: 0 })
        stageBucket.workMs += liveMs
      }
    }
  }

  const byAgent: AgentItemUsage[] = Array.from(agentMap.entries())
    .map(([agent, usage]) => ({ agent, ...usage }))
    .filter((entry) => entry.workMs > 0 || entry.costUsd > 0)
    .sort((a, b) => b.workMs - a.workMs || b.costUsd - a.costUsd)

  return { total, byAgent, byStage }
}

// Soma custo e tempo de trabalho de todas as mensagens do item (e suas etapas delegadas), de qualquer agente; só turnos com uso ou duração contam.
export function itemUsageIn(
  feed: readonly FeedEntry[],
  itemId: string,
  stored: readonly StoredItemUsage[] = [],
): ItemUsage {
  return itemUsageBreakdownIn(feed, itemId, undefined, stored).total
}

// Soma o tempo pensando ao vivo de agentes e réplicas atualmente em 'thinking' no card e projeto ativos.
export function activeThinkingMsForItem(input: ActiveThinkingInput): number {
  const { itemId, projectId, states, stateSince, stateItem, lastProject, now = Date.now() } = input
  if (projectId === null || projectId === undefined) return 0
  let total = 0
  for (const [agent, state] of Object.entries(states)) {
    if (state !== 'thinking' && state !== 'sending') continue
    if (!matchesItem(stateItem[agent], itemId)) continue
    if (lastProject[agent] !== projectId) continue
    const since = stateSince[agent]
    if (since === undefined || !Number.isFinite(since)) continue
    total += Math.max(0, now - since)
  }
  return total
}

const USAGE_SEPARATOR = ' · '

// Texto curto para o card ("$0.75 · 1m 5s"); exibe se houver turno medido ou tempo ativo, sem gerar '1s' falso com workMs === 0.
export function formatItemUsage(usage: ItemUsage): string | null {
  if (usage.turns === 0 && usage.workMs <= 0) return null
  const duration = usage.workMs > 0 ? formatThinkingDuration(usage.workMs) : null
  const parts = [formatCostUsd(usage.costUsd), duration].filter((part): part is string => part !== null)
  return parts.length > 0 ? parts.join(USAGE_SEPARATOR) : null
}
