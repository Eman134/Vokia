import { currentTurn } from '../console/consoleTurn'
import type { ConsoleEntry, TurnActivity } from './events'

export const STALLED_COMMAND_THRESHOLD_MS = 120_000

export interface StalledCommandInfo {
  commandLabel: string
  elapsedMs: number
}

export function formatStalledDuration(elapsedMs: number): string {
  const totalSeconds = Math.max(0, Math.floor(elapsedMs / 1000))
  const minutes = Math.floor(totalSeconds / 60)
  const seconds = totalSeconds % 60
  if (minutes === 0) return `${seconds}s`
  return seconds === 0 ? `${minutes}m` : `${minutes}m ${seconds}s`
}

export function detectStalledCommand(params: {
  working: boolean
  entries: readonly ConsoleEntry[]
  activity?: TurnActivity
  now: number
  since?: number
  thresholdMs?: number
}): StalledCommandInfo | null {
  if (!params.working) return null
  const threshold = params.thresholdMs ?? STALLED_COMMAND_THRESHOLD_MS
  const turnEntries = currentTurn(params.entries)
  const lastEntry = turnEntries[turnEntries.length - 1]
  const runningTool = [...(params.activity?.tools ?? [])]
    .reverse()
    .find((tool) => tool.status === 'running')

  if (!runningTool && lastEntry?.kind !== 'tool') {
    return null
  }

  let lastToolEntry: ConsoleEntry | undefined
  for (let i = turnEntries.length - 1; i >= 0; i -= 1) {
    if (turnEntries[i]?.kind === 'tool') {
      lastToolEntry = turnEntries[i]
      break
    }
  }

  const lastActivityAt = runningTool
    ? (lastToolEntry?.time ?? lastEntry?.time ?? params.since)
    : (lastEntry?.time ?? params.since)
  if (lastActivityAt === undefined) return null

  const elapsedMs = params.now - lastActivityAt
  if (elapsedMs < threshold) return null

  const commandLabel =
    runningTool?.description?.trim() ||
    runningTool?.name ||
    lastToolEntry?.text ||
    lastEntry?.text ||
    ''

  return {
    commandLabel,
    elapsedMs,
  }
}
