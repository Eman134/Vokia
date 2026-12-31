import type { StateGlyphId, StateGlyphTone } from '../../ui/stateGlyphs'
import { parseMcpToolName } from './activity/mcpToolRows'
import { friendlyCommand } from './appCommandLabel'
import type { AgentState, ToolActivity, ToolCategory, TurnActivity } from './events'
import { formatStalledDuration } from './stalledTask'
import type { TeamStatus } from './status/types'

export const STILL_THINKING_THRESHOLD_MS = 30_000
export const RESPONDING_STALL_MS = 3_000

const MAX_COMMAND_CHARS = 40
const MAX_QUERY_CHARS = 32
const MAX_ACTION_CHARS = 36
const MAX_NAMED_WAIT_AGENTS = 2

export type AgentVisualStateKind =
  | 'paused'
  | 'error'
  | 'permission'
  | 'decision'
  | 'stalled'
  | 'tool'
  | 'responding'
  | 'thinking'
  | 'sending'
  | 'waiting'
  | 'done'
  | 'idle'

export const VISUAL_STATE_PRECEDENCE: readonly AgentVisualStateKind[] = [
  'paused',
  'error',
  'permission',
  'decision',
  'stalled',
  'tool',
  'responding',
  'thinking',
  'sending',
  'waiting',
  'done',
  'idle',
]

const ACTION_REQUIRED_KINDS: ReadonlySet<AgentVisualStateKind> = new Set([
  'permission',
  'decision',
  'error',
  'stalled',
])

export type VisualTextParams = Record<string, string | number>

export interface AgentVisualStateInput {
  paused?: boolean
  hasError?: boolean
  needsPermission?: boolean
  needsDecision?: boolean
  needsUser?: boolean
  decisionKind?: string
  stalled?: boolean
  stalledElapsedMs?: number
  state: AgentState
  agentName?: string
  activity?: TurnActivity
  activeTool?: ToolActivity | null
  hasPartialText?: boolean
  lastTextAt?: number
  since?: number
  now?: number
  waitDone?: number
  waitTotal?: number
  waitingNames?: readonly string[]
  justFinished?: boolean
}

export interface AgentVisualState {
  kind: AgentVisualStateKind
  glyph: StateGlyphId
  tone: StateGlyphTone
  still: boolean
  labelKey: string
  textKey: string
  textParams?: VisualTextParams
  toolCategory?: ToolCategory
  decisionKind?: string
  waitDone?: number
  waitTotal?: number
}

interface VisualEntry {
  glyph: StateGlyphId
  tone: StateGlyphTone
  still: boolean
  labelKey: string
  textKey: string
}

const TOOL_CATEGORY_GLYPH: Record<ToolCategory, { glyph: StateGlyphId; labelKey: string }> = {
  read: { glyph: 'read', labelKey: 'visualStates.labels.read' },
  edit: { glyph: 'edit', labelKey: 'visualStates.labels.edit' },
  command: { glyph: 'cmd', labelKey: 'visualStates.labels.cmd' },
  search: { glyph: 'search', labelKey: 'visualStates.labels.search' },
  list: { glyph: 'list', labelKey: 'visualStates.labels.list' },
  web: { glyph: 'web', labelKey: 'visualStates.labels.web' },
  mcp: { glyph: 'plug', labelKey: 'visualStates.labels.plug' },
  app: { glyph: 'app', labelKey: 'visualStates.labels.app' },
  agent: { glyph: 'sub', labelKey: 'visualStates.labels.sub' },
  plan: { glyph: 'plan', labelKey: 'visualStates.labels.plan' },
  other: { glyph: 'other', labelKey: 'visualStates.labels.other' },
}

const SIMPLE_VISUAL: Record<
  Exclude<AgentVisualStateKind, 'permission' | 'decision' | 'stalled' | 'tool' | 'responding' | 'thinking' | 'waiting'>,
  VisualEntry
> = {
  paused: { glyph: 'pause', tone: 'muted', still: true, labelKey: 'visualStates.labels.pause', textKey: 'visualStates.texts.paused' },
  error: { glyph: 'err', tone: 'danger', still: false, labelKey: 'visualStates.labels.err', textKey: 'visualStates.texts.failed' },
  sending: { glyph: 'send', tone: 'muted', still: false, labelKey: 'visualStates.labels.send', textKey: 'visualStates.texts.sending' },
  done: { glyph: 'done', tone: 'ok', still: false, labelKey: 'visualStates.labels.done', textKey: 'visualStates.texts.done' },
  idle: { glyph: 'rest', tone: 'muted', still: true, labelKey: 'visualStates.labels.rest', textKey: 'visualStates.texts.rest' },
}

function truncateText(raw: string, maxLength: number): string {
  const compact = raw.replace(/\s+/g, ' ').trim()
  if (compact.length <= maxLength) return compact
  return `${compact.slice(0, Math.max(1, maxLength - 1))}…`
}

function shortTarget(raw: string): string {
  const trimmed = raw.trim().replace(/[\\/]+$/, '')
  if (!trimmed) return ''
  const parts = trimmed.split(/[\\/]/)
  const last = parts[parts.length - 1] ?? trimmed
  return truncateText(last, MAX_COMMAND_CHARS)
}

function permissionVisual(agentName?: string): AgentVisualState {
  const name = agentName?.trim()
  return {
    kind: 'permission',
    glyph: 'key',
    tone: 'accent',
    still: false,
    labelKey: 'visualStates.labels.key',
    textKey: name ? 'visualStates.texts.asksPermission' : 'visualStates.labels.key',
    textParams: name ? { name } : undefined,
  }
}

function stalledVisual(elapsedMs?: number): AgentVisualState {
  return {
    kind: 'stalled',
    glyph: 'stall',
    tone: 'warn',
    still: false,
    labelKey: 'visualStates.labels.stall',
    textKey: elapsedMs !== undefined ? 'visualStates.texts.stalled' : 'visualStates.labels.stall',
    textParams: elapsedMs !== undefined ? { elapsed: formatStalledDuration(elapsedMs) } : undefined,
  }
}

const DECISION_VISUAL: Record<string, { glyph: StateGlyphId; labelKey: string; textKey: string }> = {
  plano: { glyph: 'sheet', labelKey: 'visualStates.labels.sheet', textKey: 'visualStates.texts.planApproval' },
  revisao: { glyph: 'eye', labelKey: 'visualStates.labels.eye', textKey: 'visualStates.texts.finalReview' },
  validacao: { glyph: 'eye', labelKey: 'visualStates.labels.eye', textKey: 'visualStates.texts.finalReview' },
  acao_manual: { glyph: 'hand', labelKey: 'visualStates.labels.hand', textKey: 'visualStates.texts.manualAction' },
  consentimento: { glyph: 'hand', labelKey: 'visualStates.labels.hand', textKey: 'visualStates.texts.manualAction' },
}
const DEFAULT_DECISION_VISUAL = {
  glyph: 'ask' as StateGlyphId,
  labelKey: 'visualStates.labels.ask',
  textKey: 'visualStates.texts.needsYou',
}

function decisionVisual(decisionKind?: string): AgentVisualState {
  const entry = (decisionKind ? DECISION_VISUAL[decisionKind] : undefined) ?? DEFAULT_DECISION_VISUAL
  return { kind: 'decision', tone: 'accent', still: false, decisionKind, ...entry }
}

function toolTextFor(tool: ToolActivity, activity?: TurnActivity): { textKey: string; textParams?: VisualTextParams } {
  switch (tool.category) {
    case 'read': {
      const target = shortTarget(tool.target)
      return target ? { textKey: 'visualStates.texts.reading', textParams: { target } } : { textKey: 'visualStates.labels.read' }
    }
    case 'edit': {
      const target = shortTarget(tool.target)
      return target ? { textKey: 'visualStates.texts.editing', textParams: { target } } : { textKey: 'visualStates.labels.edit' }
    }
    case 'command': {
      const command = truncateText(tool.description?.trim() || tool.target.trim(), MAX_COMMAND_CHARS)
      return command ? { textKey: 'visualStates.texts.command', textParams: { command } } : { textKey: 'visualStates.labels.cmd' }
    }
    case 'search': {
      const query = truncateText(tool.target.trim(), MAX_QUERY_CHARS)
      return query ? { textKey: 'visualStates.texts.searching', textParams: { query } } : { textKey: 'visualStates.labels.search' }
    }
    case 'list': {
      const target = shortTarget(tool.target)
      return target ? { textKey: 'visualStates.texts.listing', textParams: { target } } : { textKey: 'visualStates.labels.list' }
    }
    case 'web':
      return { textKey: 'visualStates.texts.web' }
    case 'mcp': {
      const parsed = parseMcpToolName(tool.name)
      const server = truncateText(parsed.server || tool.target.trim() || parsed.fn.trim(), MAX_ACTION_CHARS)
      return server ? { textKey: 'visualStates.texts.mcp', textParams: { server } } : { textKey: 'visualStates.labels.plug' }
    }
    case 'app': {
      const rawAction =
        tool.detail?.kind === 'command'
          ? friendlyCommand(tool.detail.command)
          : tool.description?.trim() || tool.target.trim()
      const action = truncateText(rawAction, MAX_ACTION_CHARS)
      return action ? { textKey: 'visualStates.texts.appCommand', textParams: { action } } : { textKey: 'visualStates.labels.app' }
    }
    case 'agent':
      return { textKey: 'visualStates.texts.subagent' }
    case 'plan': {
      const steps = activity?.plan?.steps
      if (steps && steps.length > 0) {
        const done = steps.filter((step) => step.status === 'completed').length
        return { textKey: 'visualStates.texts.planning', textParams: { done, total: steps.length } }
      }
      return { textKey: 'visualStates.labels.plan' }
    }
    case 'other':
      return { textKey: 'visualStates.texts.otherTool' }
  }
}

function toolVisual(tool: ToolActivity, activity?: TurnActivity): AgentVisualState {
  const { glyph, labelKey } = TOOL_CATEGORY_GLYPH[tool.category]
  const { textKey, textParams } = toolTextFor(tool, activity)
  return {
    kind: 'tool',
    glyph,
    tone: 'accent',
    still: false,
    labelKey,
    textKey,
    textParams,
    toolCategory: tool.category,
  }
}

function waitingVisual(input: AgentVisualStateInput): AgentVisualState {
  const total = input.waitTotal ?? 0
  const done = input.waitDone ?? 0
  const names = (input.waitingNames ?? []).map((name) => name.trim()).filter(Boolean)

  if (total > 0 && done >= total) {
    return {
      kind: 'waiting',
      glyph: 'back',
      tone: 'ok',
      still: false,
      labelKey: 'visualStates.labels.allReturned',
      textKey: 'visualStates.texts.allReturned',
      waitDone: done,
      waitTotal: total,
    }
  }

  let textKey = 'visualStates.labels.waitTeam'
  let textParams: VisualTextParams | undefined

  if (total > 0) {
    if (names.length > 0 && names.length <= MAX_NAMED_WAIT_AGENTS) {
      textKey = 'visualStates.texts.waitingAgents'
      textParams = { names: names.join(', '), done, total }
    } else {
      textKey = 'visualStates.texts.waitingCount'
      textParams = { count: total, done, total }
    }
  } else if (names.length > 0) {
    textKey = 'visualStates.texts.waitingAgentsNamed'
    textParams = { names: names.join(', ') }
  }

  return {
    kind: 'waiting',
    glyph: 'waitTeam',
    tone: 'muted',
    still: false,
    labelKey: 'visualStates.labels.waitTeam',
    textKey,
    textParams,
    waitDone: input.waitDone,
    waitTotal: input.waitTotal,
  }
}

function runningToolOf(input: AgentVisualStateInput): ToolActivity | undefined {
  if (input.activeTool && input.activeTool.status === 'running') return input.activeTool
  return [...(input.activity?.tools ?? [])].reverse().find((tool) => tool.status === 'running')
}

export function resolveAgentVisualState(input: AgentVisualStateInput): AgentVisualState {
  if (input.paused) return { kind: 'paused', ...SIMPLE_VISUAL.paused }
  if (input.hasError) return { kind: 'error', ...SIMPLE_VISUAL.error }
  if (input.needsPermission) return permissionVisual(input.agentName)
  if (input.needsDecision || input.needsUser) return decisionVisual(input.decisionKind)
  if (input.stalled) return stalledVisual(input.stalledElapsedMs)

  const runningTool = runningToolOf(input)
  if (runningTool) return toolVisual(runningTool, input.activity)

  const hasText = Boolean(input.hasPartialText || input.activity?.partialText?.trim())
  if (input.state === 'thinking' && hasText) {
    const frozen =
      input.lastTextAt !== undefined && input.now !== undefined
        ? input.now - input.lastTextAt >= RESPONDING_STALL_MS
        : false
    return {
      kind: 'responding',
      glyph: 'write',
      tone: 'accent',
      still: frozen,
      labelKey: 'visualStates.labels.write',
      textKey: 'visualStates.texts.responding',
    }
  }

  if (input.state === 'thinking') {
    const stillThinking =
      input.since !== undefined && input.now !== undefined
        ? input.now - input.since >= STILL_THINKING_THRESHOLD_MS
        : false
    return {
      kind: 'thinking',
      glyph: 'think',
      tone: 'accent',
      still: false,
      labelKey: stillThinking ? 'visualStates.labels.stillThinking' : 'visualStates.labels.think',
      textKey: stillThinking ? 'visualStates.texts.stillThinking' : 'visualStates.texts.thinking',
    }
  }

  if (input.state === 'sending') return { kind: 'sending', ...SIMPLE_VISUAL.sending }
  if (input.state === 'waiting') return waitingVisual(input)
  if (input.justFinished) return { kind: 'done', ...SIMPLE_VISUAL.done }
  return { kind: 'idle', ...SIMPLE_VISUAL.idle }
}

const TEAM_STATUS_INPUT: Record<TeamStatus, AgentVisualStateInput> = {
  paused: { paused: true, state: 'idle' },
  error: { hasError: true, state: 'idle' },
  'needs-you': { needsDecision: true, state: 'idle' },
  working: { state: 'thinking' },
  done: { justFinished: true, state: 'idle' },
  rest: { state: 'idle' },
}

export function resolveTeamStatusVisual(status: TeamStatus): AgentVisualState {
  return resolveAgentVisualState(TEAM_STATUS_INPUT[status])
}

export function formatVisualStateText(
  visual: Pick<AgentVisualState, 'textKey' | 'textParams'>,
  translate: (key: string, params?: VisualTextParams) => string,
): string {
  return visual.textParams ? translate(visual.textKey, visual.textParams) : translate(visual.textKey)
}

const CLOCK_ELIGIBLE_KINDS: ReadonlySet<AgentVisualStateKind> = new Set(['thinking', 'responding', 'tool'])

// Fonte única de texto para sidebar, conversa e barra flutuante: o passo explícito só aparece em Pensando (< 30 s).
export function resolveTurnStatusText(
  visual: Pick<AgentVisualState, 'kind' | 'textKey' | 'textParams'>,
  translate: (key: string, params?: VisualTextParams) => string,
  options?: { stepLabel?: string | null },
): string {
  if (visual.kind === 'thinking' && visual.textKey === 'visualStates.texts.thinking') {
    const step = options?.stepLabel?.trim()
    if (step) return step
  }
  return formatVisualStateText(visual, translate)
}

export function formatTurnLabelWithClock(
  baseText: string,
  visual: Pick<AgentVisualState, 'kind'>,
  clock?: string,
): string {
  if (!clock || !CLOCK_ELIGIBLE_KINDS.has(visual.kind)) return baseText
  return baseText.includes('·') ? `${baseText} · ${clock}` : `${baseText} ${clock}`
}

export function isActionRequiredVisualState(visual: Pick<AgentVisualState, 'kind'>): boolean {
  return ACTION_REQUIRED_KINDS.has(visual.kind)
}

export function pickHighestPrecedenceVisualState(states: readonly AgentVisualState[]): AgentVisualState | null {
  let winner: AgentVisualState | null = null
  let winnerRank = VISUAL_STATE_PRECEDENCE.length
  for (const candidate of states) {
    const rank = VISUAL_STATE_PRECEDENCE.indexOf(candidate.kind)
    if (rank >= 0 && rank < winnerRank) {
      winner = candidate
      winnerRank = rank
    }
  }
  return winner
}
