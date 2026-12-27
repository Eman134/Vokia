import { t } from '../../../i18n'
import type { ToolActivity, ToolCategory } from '../events'
import type { ActivityRowModel } from './activityRowModel'

const MS_PER_SECOND = 1000
const SECONDS_PER_MINUTE = 60
const MINUTES_PER_HOUR = 60
const MIN_THINKING_MS = MS_PER_SECOND
const THINKING_ROW_ID = 'thinking'
const DEFAULT_THINKING_CHARS = 160
// Corta na última palavra só se ela estiver na segunda metade; antes disso o corte seco perde menos texto.
const WORD_CUT_MIN_RATIO = 0.5
const ELLIPSIS = '…'

type ClauseGroup = 'read' | 'search' | 'list' | 'command' | 'edit' | 'web' | 'mcp' | 'app' | 'agent' | 'tool'

const GROUP_OF: Record<ToolCategory, ClauseGroup> = {
  read: 'read',
  search: 'search',
  list: 'list',
  command: 'command',
  edit: 'edit',
  web: 'web',
  mcp: 'mcp',
  app: 'app',
  agent: 'agent',
  plan: 'tool',
  other: 'tool',
}

export function truncateAtWord(text: string, maxChars: number): string {
  if (text.length <= maxChars) return text
  const sliced = text.slice(0, maxChars - 1)
  const lastSpace = sliced.lastIndexOf(' ')
  const cut = lastSpace > maxChars * WORD_CUT_MIN_RATIO ? sliced.slice(0, lastSpace) : sliced
  return `${cut.trimEnd()}${ELLIPSIS}`
}

function plainMarkdown(raw: string): string {
  return raw
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/^\s{0,3}(?:#{1,6}|>|[-*+]|\d+\.)\s+/gm, '')
    .replace(/\*\*([^*]+)\*\*/g, '$1')
    .replace(/__([^_]+)__/g, '$1')
    .replace(/\*([^*]+)\*/g, '$1')
    .replace(/\s+/g, ' ')
    .trim()
}

// O fim do raciocínio diz o que o agente vai fazer: fica com as duas últimas frases que couberem.
export function summarizeThinking(raw: string, maxChars = DEFAULT_THINKING_CHARS): string {
  const plain = plainMarkdown(raw)
  if (!plain || plain.length <= maxChars) return plain
  const sentences = plain
    .split(/(?<=[.!?])\s+/)
    .map((sentence) => sentence.trim())
    .filter((sentence) => sentence.length > 0)
  let candidate = plain
  if (sentences.length > 1) {
    const last = sentences[sentences.length - 1]!
    const combined = `${sentences[sentences.length - 2]!} ${last}`
    candidate = combined.length <= maxChars ? combined : last
  }
  return truncateAtWord(candidate, maxChars)
}

// Contagem por grupo na ordem do primeiro uso, não por ranking.
export function activityClauses(tools: readonly ToolActivity[]): string[] {
  const counted = new Map<ClauseGroup, Set<ToolActivity | string>>()
  for (const tool of tools) {
    const group = GROUP_OF[tool.category]
    // "editou N arquivos" conta arquivos: várias edições no mesmo valem uma.
    const entry = group === 'edit' && tool.target !== '' ? tool.target : tool
    counted.set(group, (counted.get(group) ?? new Set()).add(entry))
  }
  return [...counted].map(([group, entries]) => t(`activity.clauses.${group}`, { count: entries.size }))
}

function joinClauses(clauses: readonly string[]): string {
  if (clauses.length <= 1) return clauses.join('')
  return t('activity.clauses.andJoin', { init: clauses.slice(0, -1).join(', '), last: clauses[clauses.length - 1] })
}

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function activitySentence(tools: readonly ToolActivity[]): string {
  const [only] = tools
  if (tools.length === 1 && only.category === 'command' && only.status !== 'running' && only.target !== '') {
    return only.description ?? only.target
  }
  return capitalize(joinClauses(activityClauses(tools)))
}

export function formatClock(ms: number): string {
  const totalSeconds = Math.floor(ms / MS_PER_SECOND)
  const seconds = String(totalSeconds % SECONDS_PER_MINUTE).padStart(2, '0')
  const totalMinutes = Math.floor(totalSeconds / SECONDS_PER_MINUTE)
  const minutes = totalMinutes % MINUTES_PER_HOUR
  const hours = Math.floor(totalMinutes / MINUTES_PER_HOUR)
  if (hours === 0) return `${minutes}:${seconds}`
  return `${hours}:${String(minutes).padStart(2, '0')}:${seconds}`
}

export function thinkingRow(thinkingMs: number): ActivityRowModel {
  const seconds = Math.floor(Math.max(thinkingMs, MIN_THINKING_MS) / MS_PER_SECOND)
  return { id: THINKING_ROW_ID, icon: 'thinking', verb: t('activity.verbs.thought'), text: `${seconds}s`, failed: false }
}
