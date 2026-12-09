import { buildRows, type DiffTone, type NoteTone, type ResultLine, type TerminalPrompt } from '../console/terminalRows'
import type { Agent, ConsoleEntry, VokiaMessage } from '../team/events'

export type CanvasTerminalRow =
  | { type: 'prompt'; key: string; text: string; time?: number }
  | { type: 'delegation'; key: string; fromAgent: Agent; text: string; time?: number }
  | { type: 'agent'; key: string; text: string; time?: number; toAgent?: Agent; isError?: boolean }
  | {
      type: 'tool'
      key: string
      name: string
      argument: string
      status?: 'running' | 'ok' | 'failed'
      time?: number
    }
  | { type: 'result'; key: string; lines: ResultLine[]; failed: boolean; time?: number }
  | { type: 'diff'; key: string; lines: string[]; time?: number }
  | { type: 'note'; key: string; text: string; tone: NoteTone; time?: number }

export type { DiffTone, NoteTone }

export interface BuildCanvasTerminalRowsInput {
  taskId: string
  agent: Agent
  consoleEntries: readonly ConsoleEntry[]
  agentMessages: readonly VokiaMessage[]
  activeItemId?: string
}

interface ConsoleTurn {
  entries: ConsoleEntry[]
  startTime: number
  lastTime: number
  finished: boolean
  hasAgentText: boolean
}

const PRE_TURN_LOOKBACK_MS = 5000
const POST_TURN_GRACE_MS = 1500

function splitConsoleTurns(entries: readonly ConsoleEntry[]): ConsoleTurn[] {
  const turns: ConsoleTurn[] = []
  let current: ConsoleEntry[] = []

  const flush = () => {
    if (current.length === 0) return
    const first = current[0]
    const last = current[current.length - 1]
    turns.push({
      entries: current,
      startTime: first.time,
      lastTime: last.time,
      finished: last.kind === 'done' || last.kind === 'failed',
      hasAgentText: current.some((entry) => entry.kind === 'text' && entry.text.trim() !== ''),
    })
    current = []
  }

  for (const entry of entries) {
    if (entry.kind === 'start' && current.length > 0) {
      flush()
    }
    current.push(entry)
  }
  flush()
  return turns
}

function messageSortOrder(a: VokiaMessage, b: VokiaMessage): number {
  if (a.time !== b.time) return a.time - b.time
  const idA = typeof a.id === 'number' ? a.id : Number.MAX_SAFE_INTEGER
  const idB = typeof b.id === 'number' ? b.id : Number.MAX_SAFE_INTEGER
  return idA - idB
}

function messageWindowForTurn(
  turns: readonly ConsoleTurn[],
  index: number,
): { minTime: number; maxTime: number } {
  const turn = turns[index]
  const prev = index > 0 ? turns[index - 1] : undefined
  const next = index + 1 < turns.length ? turns[index + 1] : undefined

  const minTime = prev
    ? prev.lastTime + 1
    : turn.startTime - PRE_TURN_LOOKBACK_MS
  const maxTime = next
    ? Math.min(turn.finished ? turn.lastTime + POST_TURN_GRACE_MS : next.startTime - 1, next.startTime - 1)
    : turn.finished
      ? turn.lastTime + POST_TURN_GRACE_MS
      : Number.POSITIVE_INFINITY

  return { minTime, maxTime }
}

function turnBelongsToTask(
  isLastTurn: boolean,
  turnMsgs: readonly VokiaMessage[],
  taskId: string,
  activeItemId: string | undefined,
  latestMessageBeforeTurn: VokiaMessage | undefined,
): boolean {
  if (turnMsgs.some((msg) => msg.itemId === taskId)) return true
  if (turnMsgs.some((msg) => msg.itemId != null && msg.itemId !== taskId)) return false
  if (isLastTurn && activeItemId !== undefined) return activeItemId === taskId
  if (isLastTurn) return latestMessageBeforeTurn?.itemId === taskId
  return false
}

function pushPersistedMessageRows(
  rows: CanvasTerminalRow[],
  msg: VokiaMessage,
  agent: Agent,
  keyPrefix: string,
): void {
  if (msg.from === 'user' && msg.to === agent) {
    rows.push({
      type: 'prompt',
      key: `${keyPrefix}-prompt`,
      text: msg.text,
      time: msg.time,
    })
    return
  }

  if (msg.from !== agent && msg.to === agent) {
    rows.push({
      type: 'delegation',
      key: `${keyPrefix}-delegation`,
      fromAgent: msg.from,
      text: msg.text,
      time: msg.time,
    })
    return
  }

  if (msg.from === agent) {
    const tools = msg.activity?.tools ?? []
    tools.forEach((tool, toolIndex) => {
      rows.push({
        type: 'tool',
        key: `${keyPrefix}-tool-${toolIndex}`,
        name: tool.name,
        argument: tool.target,
        status: tool.status,
        time: msg.time,
      })
    })
    if (msg.text.trim() !== '' || tools.length === 0) {
      rows.push({
        type: 'agent',
        key: `${keyPrefix}-agent`,
        text: msg.text,
        time: msg.time,
        toAgent: msg.to !== 'user' ? msg.to : undefined,
        isError: Boolean(msg.isError),
      })
    }
  }
}

export function buildCanvasTerminalRows({
  taskId,
  agent,
  consoleEntries,
  agentMessages,
  activeItemId,
}: BuildCanvasTerminalRowsInput): CanvasTerminalRow[] {
  const sortedMessages = [...agentMessages].sort(messageSortOrder)
  const taskMessages = sortedMessages.filter((msg) => msg.itemId === taskId)
  const turns = splitConsoleTurns(consoleEntries)

  if (turns.length === 0) {
    const rows: CanvasTerminalRow[] = []
    taskMessages.forEach((msg, index) => {
      pushPersistedMessageRows(rows, msg, agent, `hist-${msg.id ?? msg.time}-${index}`)
    })
    return rows
  }

  const rows: CanvasTerminalRow[] = []
  let consumedTaskMsgIndex = 0

  turns.forEach((turn, turnIndex) => {
    const { minTime, maxTime } = messageWindowForTurn(turns, turnIndex)
    const allTurnMsgs = sortedMessages.filter((msg) => msg.time >= minTime && msg.time <= maxTime)
    const latestBeforeTurn = [...sortedMessages].reverse().find((msg) => msg.time < minTime)
    const belongs = turnBelongsToTask(
      turnIndex === turns.length - 1,
      allTurnMsgs,
      taskId,
      activeItemId,
      latestBeforeTurn,
    )

    while (
      consumedTaskMsgIndex < taskMessages.length &&
      taskMessages[consumedTaskMsgIndex].time < minTime
    ) {
      const msg = taskMessages[consumedTaskMsgIndex]
      pushPersistedMessageRows(
        rows,
        msg,
        agent,
        `pre-${msg.id ?? msg.time}-${consumedTaskMsgIndex}`,
      )
      consumedTaskMsgIndex += 1
    }

    if (!belongs) {
      while (
        consumedTaskMsgIndex < taskMessages.length &&
        taskMessages[consumedTaskMsgIndex].time <= maxTime
      ) {
        const msg = taskMessages[consumedTaskMsgIndex]
        pushPersistedMessageRows(
          rows,
          msg,
          agent,
          `skip-${msg.id ?? msg.time}-${consumedTaskMsgIndex}`,
        )
        consumedTaskMsgIndex += 1
      }
      return
    }

    const turnTaskMsgs: VokiaMessage[] = []
    while (
      consumedTaskMsgIndex < taskMessages.length &&
      taskMessages[consumedTaskMsgIndex].time <= maxTime
    ) {
      turnTaskMsgs.push(taskMessages[consumedTaskMsgIndex])
      consumedTaskMsgIndex += 1
    }

    const prompts: TerminalPrompt[] = []
    const trailingReplies: VokiaMessage[] = []
    for (const msg of turnTaskMsgs) {
      if (msg.from === 'user' && msg.to === agent) {
        prompts.push({ time: msg.time, text: msg.text })
      } else if (msg.from !== agent && msg.to === agent) {
        prompts.push({ time: msg.time, text: msg.text, fromAgent: msg.from })
      } else if (msg.from === agent && !turn.hasAgentText) {
        trailingReplies.push(msg)
      }
    }

    const built = buildRows(turn.entries, prompts)
    for (const row of built) {
      if (row.type === 'prompt' && row.fromAgent) {
        rows.push({
          type: 'delegation',
          key: `t${turnIndex}-${row.key}`,
          fromAgent: row.fromAgent,
          text: row.text,
          time: row.time,
        })
      } else if (row.type === 'prompt') {
        rows.push({
          type: 'prompt',
          key: `t${turnIndex}-${row.key}`,
          text: row.text,
          time: row.time,
        })
      } else {
        rows.push({
          ...row,
          key: `t${turnIndex}-${row.key}`,
        })
      }
    }

    trailingReplies.forEach((msg, replyIndex) => {
      rows.push({
        type: 'agent',
        key: `t${turnIndex}-reply-${msg.id ?? msg.time}-${replyIndex}`,
        text: msg.text,
        time: msg.time,
        toAgent: msg.to !== 'user' ? msg.to : undefined,
        isError: Boolean(msg.isError),
      })
    })
  })

  while (consumedTaskMsgIndex < taskMessages.length) {
    const msg = taskMessages[consumedTaskMsgIndex]
    pushPersistedMessageRows(
      rows,
      msg,
      agent,
      `post-${msg.id ?? msg.time}-${consumedTaskMsgIndex}`,
    )
    consumedTaskMsgIndex += 1
  }

  return rows
}
