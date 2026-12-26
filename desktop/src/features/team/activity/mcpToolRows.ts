import { t } from '../../../i18n'
import type { ToolActivity } from '../events'
import { plainChip, ROW_ICON, type ActivityRowModel, type ToolPhase } from './activityRowModel'
import { CRITERION_COMMANDS, DELEGATE_COMMAND, normalizeCommandName, VOKIA_COMMAND_SPECS, vokiaCommandDefaultChip, vokiaCommandVerb } from './vokiaCommandSpecs'

const DOUBLE_PREFIX = 'mcp__'
const SINGLE_PREFIX = 'mcp_'
const FALLBACK_SERVER = 'mcp'
const VOKIA_SERVER = 'vokia'
// O grafo de memória tem verbo próprio venha de qual servidor vier; sem estado de falha separado.
const MEMORY_GRAPH_ROWS: Record<string, { icon: 'search' | 'artifact'; key: string }> = {
  memory_graph_query: { icon: 'search', key: 'memoryGraphQuery' },
  memory_graph_save: { icon: 'artifact', key: 'memoryGraphSave' },
}

export interface McpToolName {
  server?: string
  fn: string
}

// Com "mcp_" o nome da função também pode ter "_": exige algo depois do separador para não cortar no fim.
function splitAfter(rest: string, separator: string, requireFn: boolean): McpToolName {
  const index = rest.indexOf(separator)
  const hasFn = !requireFn || index < rest.length - separator.length
  if (index > 0 && hasFn) return { server: rest.slice(0, index), fn: rest.slice(index + separator.length) }
  return { server: FALLBACK_SERVER, fn: rest }
}

// Clientes nomeiam ferramentas MCP de jeitos diferentes: mcp__servidor__fn, mcp_servidor_fn ou servidor/fn.
export function parseMcpToolName(rawName: string): McpToolName {
  if (rawName.startsWith(DOUBLE_PREFIX)) return splitAfter(rawName.slice(DOUBLE_PREFIX.length), '__', false)
  if (rawName.startsWith(SINGLE_PREFIX)) return splitAfter(rawName.slice(SINGLE_PREFIX.length), '_', true)
  const slash = rawName.indexOf('/')
  if (slash > 0 && slash < rawName.length - 1) return { server: rawName.slice(0, slash), fn: rawName.slice(slash + 1) }
  return { fn: rawName }
}

function targetText(tool: ToolActivity): string | undefined {
  return tool.target || undefined
}

const VOKIA_SHELL_COMMAND = 'shell'
const SHELL_COMMANDS_ARRAY_RE = /commands=\[([\s\S]*?)\]/
const SHELL_COMMAND_ITEM_RE = /"((?:\\.|[^"\\])*)"/g
const SHELL_SINGLE_COMMAND_RE = /\bcommand=([^\n]+)/

function unescapeJsonString(value: string): string {
  return value.replace(/\\"/g, '"').replace(/\\\\/g, '\\')
}

// Recupera o comando executado pela tool `shell` do Vokia a partir de `target` ou do resumo `args` já salvo.
function shellCommandOf(tool: ToolActivity): string | undefined {
  const target = tool.target.trim()
  if (target) return target
  const args = tool.args?.trim()
  if (!args) return undefined
  const batch = SHELL_COMMANDS_ARRAY_RE.exec(args)
  if (batch) {
    const items = Array.from(batch[1].matchAll(SHELL_COMMAND_ITEM_RE), (match) => unescapeJsonString(match[1]).trim()).filter(Boolean)
    if (items.length > 0) {
      return items.length > 1 ? `${items[0]} (+${items.length - 1})` : items[0]
    }
  }
  const single = SHELL_SINGLE_COMMAND_RE.exec(args)?.[1]?.trim()
  return single || undefined
}

function vokiaShellRow(tool: ToolActivity, fn: string, phase: ToolPhase, failed: boolean): ActivityRowModel {
  const command = shellCommandOf(tool)
  return {
    id: tool.callId,
    icon: 'command',
    verb: t(`activity.mcp.vokiaShell.${phase}`),
    chip: command ? undefined : plainChip(fn, tool.name),
    command,
    groupKey: command ? `vokia-shell:${command}` : undefined,
    failed,
  }
}

function vokiaToolRow(tool: ToolActivity, fn: string, command: string, phase: ToolPhase, failed: boolean): ActivityRowModel {
  const base = { id: tool.callId, failed }
  if (command === DELEGATE_COMMAND) {
    return { ...base, icon: 'agent', verb: t(`activity.mcp.vokiaDelegate.${phase}`), chip: tool.target ? plainChip(tool.target) : undefined }
  }
  if (command === VOKIA_SHELL_COMMAND) {
    return vokiaShellRow(tool, fn, phase, failed)
  }
  if (CRITERION_COMMANDS.has(command)) {
    return { ...base, icon: 'check', verb: t(`activity.vokiaCommands.set_criterion.${phase}`), text: targetText(tool) }
  }
  const spec = VOKIA_COMMAND_SPECS[command]
  if (spec) {
    const defaultChip = vokiaCommandDefaultChip(spec)
    const chip = tool.target ? plainChip(tool.target) : defaultChip ? plainChip(defaultChip, tool.name) : undefined
    return { ...base, icon: spec.icon, verb: vokiaCommandVerb(command, tool.status), chip }
  }
  const detail = tool.target || tool.args || undefined
  const title = detail ? `${tool.name} · ${detail}` : tool.name
  return { ...base, icon: ROW_ICON.app, verb: t(`activity.mcp.vokiaTool.${phase}`), chip: plainChip(fn, title), meta: tool.args ? undefined : targetText(tool) }
}

// Devolve null quando a ferramenta não é MCP: a linha então segue o caminho comum.
export function mcpToolRow(tool: ToolActivity, failed: boolean): ActivityRowModel | null {
  const name = parseMcpToolName(tool.name)
  const command = normalizeCommandName(name.fn)
  const memoryGraph = MEMORY_GRAPH_ROWS[command]
  if (memoryGraph) {
    const phase = tool.status === 'running' ? 'running' : 'done'
    return { id: tool.callId, icon: memoryGraph.icon, verb: t(`activity.mcp.${memoryGraph.key}.${phase}`), text: targetText(tool), failed }
  }
  if (tool.category !== 'mcp' && name.server === undefined) return null
  const server = name.server ?? FALLBACK_SERVER
  const phase: ToolPhase = tool.status === 'running' ? 'running' : failed ? 'failed' : 'done'
  if (server === VOKIA_SERVER) return vokiaToolRow(tool, name.fn, command, phase, failed)
  return { id: tool.callId, icon: 'provider', verb: t(`activity.mcp.serverTool.${phase}`, { server }), chip: plainChip(name.fn, tool.target || tool.name), text: targetText(tool), failed }
}
