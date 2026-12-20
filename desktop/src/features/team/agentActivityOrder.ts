import type { Agent } from './events'
import type { FeedEntry } from './timeline'

export function latestActivityByAgent(feed: readonly FeedEntry[]): Map<Agent, number> {
  const latest = new Map<Agent, number>()
  const record = (who: string, time: number) => {
    if (who === 'user') return
    if (time > (latest.get(who as Agent) ?? 0)) latest.set(who as Agent, time)
  }
  for (const entry of feed) {
    if (entry.type !== 'message') continue
    record(entry.from, entry.time)
    record(entry.to, entry.time)
  }
  return latest
}

// Sort estável: agentes sem atividade mantêm a ordem do elenco.
export function sortByActivity<T extends { id: Agent }>(agents: readonly T[], feed: readonly FeedEntry[]): T[] {
  const latest = latestActivityByAgent(feed)
  return [...agents].sort((a, b) => (latest.get(b.id) ?? 0) - (latest.get(a.id) ?? 0))
}
