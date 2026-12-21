import { t } from '../../../i18n'
import { commandPhrase, friendlyCommand } from '../appCommandLabel'
import type { ToolActivity, ToolCategory, ToolDetail, ToolStatus, TurnActivity } from '../events'
import {
  domainIcon,
  fileChip,
  patternChip,
  phaseOf,
  plainChip,
  ROW_ICON,
  type ActivityRowModel,
  type AgentNameOf,
  type CardTitleOf,
  type CriterionTextOf,
  type RowIconKind,
} from './activityRowModel'
import { groupRepeatedRows } from './groupRepeatedRows'
import { mcpToolRow } from './mcpToolRows'
import { startedRow, taskCreatedRow, taskUpdatedRow } from './taskRows'
import { vokiaCliRow } from './vokiaCliRows'

type ReadDetail = Extract<ToolDetail, { kind: 'read' }>
type FoundDetail = Extract<ToolDetail, { kind: 'found' }>
type CommandDetail = Extract<ToolDetail, { kind: 'command' }>

const MINUS = '−'
const LINE_BREAK = '\n'
const VOKIA_TOOL_PREFIX = 'mcp__vokia__'
const DELEGATION_COMMAND = /^maestri\s+ask\s+(?:"([^"]+)"|'([^']+)'|(\S+))\s*([\s\S]*)$/
const WRAPPING_QUOTES = /^(["'])([\s\S]*)\1$/
const FILE_CATEGORIES: readonly ToolCategory[] = ['read', 'edit']
// Padrão de busca, caminho de listagem ou comando: o alvo inteiro vira o chip, sem cortar pelo separador.
const WHOLE_TARGET_CATEGORIES: readonly ToolCategory[] = ['search', 'list', 'command']
// Sem alvo, só o nome diz qual ferramenta rodou; as demais categorias já têm um verbo próprio.
const NAMED_CATEGORIES: readonly ToolCategory[] = ['mcp', 'other']

export interface RowLookups {
  titleOf: CardTitleOf
  nameOf: AgentNameOf
  criterionTextOf?: CriterionTextOf
}

interface Delegation {
  agent: string
  prompt: string
}

function verbFor(category: ToolCategory, status: ToolStatus): string {
  return t(`activity.rowVerbs.${category}.${phaseOf(status)}`)
}

function readRow(tool: ToolActivity, detail: ReadDetail): ActivityRowModel {
  const meta = detail.from === detail.to ? `(L${detail.from})` : `(L${detail.from}-${detail.to})`
  return { id: tool.callId, icon: ROW_ICON[tool.category], verb: verbFor(tool.category, tool.status), chip: fileChip(tool.target), meta, failed: tool.status === 'failed' }
}

function foundRow(tool: ToolActivity, detail: FoundDetail): ActivityRowModel {
  return {
    id: tool.callId,
    icon: ROW_ICON[tool.category],
    verb: tool.status === 'ok' ? t('activity.verbs.found') : verbFor(tool.category, tool.status),
    chip: patternChip(tool.target),
    meta: `· ${t('activity.fileCount', { count: detail.count })}`,
    items: detail.names.length > 0 ? detail.names : undefined,
    failed: tool.status === 'failed',
  }
}

function delegationOf(tool: ToolActivity): Delegation | undefined {
  if (tool.category !== 'command') return undefined
  const match = DELEGATION_COMMAND.exec(tool.target)
  if (!match) return undefined
  return { agent: match[1] ?? match[2] ?? match[3], prompt: match[4].trim().replace(WRAPPING_QUOTES, '$2') }
}

// O estado do destino não chega à atividade: sem resposta a linha diz só "aguardando", com ela "respondeu".
function delegationRow(tool: ToolActivity, delegation: Delegation): ActivityRowModel {
  const failed = tool.status === 'failed'
  const lines = tool.result?.split(LINE_BREAK).filter((line) => line.trim() !== '')
  const answered = tool.status === 'ok' && lines !== undefined && lines.length > 0
  const state = answered ? `${t('activity.delegation.answered')} · ${lines[0]}` : tool.status === 'ok' ? t('activity.delegation.done') : t('activity.delegation.waiting')
  return {
    id: tool.callId,
    icon: 'delegate',
    verb: failed ? t('activity.verbs.delegatedFailed') : t('activity.verbs.delegatedTo'),
    chip: plainChip(delegation.agent, delegation.prompt),
    meta: failed ? undefined : state,
    items: answered ? lines : undefined,
    failed,
  }
}

// O subject é o id do agente quando o comando é do domínio agents ou tem agent no nome; id fora do elenco fica como veio.
function subjectLabel(detail: CommandDetail, nameOf: AgentNameOf): string | undefined {
  if (detail.subject === undefined) return undefined
  const aboutAgent = detail.domain === 'agents' || detail.command.split('_').includes('agent')
  return aboutAgent ? (nameOf(detail.subject) ?? detail.subject) : detail.subject
}

function commandRow(tool: ToolActivity, detail: CommandDetail, nameOf: AgentNameOf): ActivityRowModel {
  return {
    id: tool.callId,
    icon: domainIcon(detail.domain),
    verb: commandPhrase(detail.command, tool.status),
    chip: plainChip(subjectLabel(detail, nameOf) ?? detail.command, friendlyCommand(detail.command)),
    failed: tool.status === 'failed',
  }
}

function genericRow(tool: ToolActivity, icon: RowIconKind, failed: boolean): ActivityRowModel {
  const shownName = tool.name.startsWith(VOKIA_TOOL_PREFIX) ? tool.name.slice(VOKIA_TOOL_PREFIX.length) : tool.name
  const target = tool.target === '' && NAMED_CATEGORIES.includes(tool.category) ? shownName : tool.target
  const showChanges = tool.status === 'ok' && tool.added !== undefined && tool.removed !== undefined
  const base = { id: tool.callId, icon, verb: verbFor(tool.category, tool.status), meta: showChanges ? `+${tool.added} ${MINUS}${tool.removed}` : undefined, groupKey: `${tool.category}:${tool.name}`, failed }
  if (target !== '' && FILE_CATEGORIES.includes(tool.category)) return { ...base, chip: fileChip(target), preview: tool.change }
  if (target !== '' && WHOLE_TARGET_CATEGORIES.includes(tool.category)) return { ...base, chip: patternChip(target) }
  return { ...base, text: target === '' ? undefined : target }
}

function otherToolRow(tool: ToolActivity, lookups: RowLookups): ActivityRowModel {
  const failed = tool.status === 'failed'
  const mcp = mcpToolRow(tool, failed)
  if (mcp) return mcp
  if (tool.category === 'command') {
    const cliRow = vokiaCliRow(tool, lookups.nameOf, lookups.criterionTextOf)
    if (cliRow) return cliRow
    if (tool.description !== undefined) {
      return { id: tool.callId, icon: ROW_ICON.command, verb: tool.description, command: tool.target, groupKey: `command-desc:${tool.description}`, failed }
    }
  }
  return genericRow(tool, ROW_ICON[tool.category], failed)
}

// Classifica a ferramenta pelo detalhe que o backend extraiu; sem detalhe, decide pelo nome e pelo comando.
function rowsForTool(tool: ToolActivity, created: readonly ToolActivity[], lookups: RowLookups): ActivityRowModel[] {
  const detail = tool.detail
  switch (detail?.kind) {
    case 'created':
      return tool === created[0] ? [taskCreatedRow(created)] : []
    case 'started':
      return startedRow(tool, detail, lookups.titleOf)
    case 'updated':
      return [taskUpdatedRow(tool, detail, created)]
    case 'read':
      return [readRow(tool, detail)]
    case 'found':
      return [foundRow(tool, detail)]
    case 'command':
      return [commandRow(tool, detail, lookups.nameOf)]
  }
  const delegation = delegationOf(tool)
  return [delegation ? delegationRow(tool, delegation) : otherToolRow(tool, lookups)]
}

export function activityRows(tools: readonly ToolActivity[], titleOf: CardTitleOf, nameOf: AgentNameOf, criterionTextOf?: CriterionTextOf): ActivityRowModel[] {
  // Criação conta desde a entrada da ferramenta: a linha nasce uma vez e só cresce com o contador.
  const created = tools.filter((tool) => tool.detail?.kind === 'created')
  const lookups: RowLookups = { titleOf, nameOf, criterionTextOf }
  return groupRepeatedRows(tools.flatMap((tool) => rowsForTool(tool, created, lookups)))
}

export interface ActiveToolBadge {
  icon: RowIconKind
  label: string
}

export function activeToolSummary(activity: TurnActivity | undefined, titleOf: CardTitleOf, nameOf: AgentNameOf): ActiveToolBadge | null {
  if (!activity) return null
  const activeTool = [...activity.tools].reverse().find((tool) => tool.status === 'running') ?? activity.tools.at(-1)
  const row = activeTool ? activityRows([activeTool], titleOf, nameOf)[0] : undefined
  if (row) {
    const detail = row.chip?.label ?? row.text ?? row.command
    return { icon: row.icon, label: detail ? `${row.verb} ${detail}` : row.verb }
  }
  const fallback = activity.currentStepLabel?.trim()
  return fallback ? { icon: 'thinking', label: fallback } : null
}
