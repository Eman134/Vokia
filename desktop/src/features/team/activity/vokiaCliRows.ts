import { t } from '../../../i18n'
import { commandPhrase } from '../appCommandLabel'
import type { ToolActivity } from '../events'
import { phaseOf, plainChip, type ActivityRowModel, type AgentNameOf, type CriterionTextOf } from './activityRowModel'
import { CRITERION_COMMANDS, DELEGATE_COMMAND, normalizeCommandName, VOKIA_COMMAND_SPECS, vokiaCommandDefaultChip, vokiaCommandVerb } from './vokiaCommandSpecs'

const VOKIA_CLI_INVOCATION = /(?:^|[\s/\\])vokia-cli(?:\.exe)?\s+(.+)$/i
const GENERIC_SUBCOMMAND = 'cmd'
const CLI_NAME = 'vokia-cli'

interface CliCall {
  tool: ToolActivity
  raw: string
  rest: string
  subcommand: string
  command: string
}

// Aceita --flag valor, --flag=valor (com ou sem aspas) e o mesmo campo dentro de um --json.
function flagValue(cmd: string, flag: string): string | undefined {
  const match = new RegExp(`--${flag}(?:=|\\s+)(?:"([^"]+)"|'([^']+)'|(\\S+))`).exec(cmd)
  if (match) return (match[1] ?? match[2] ?? match[3])?.trim() || undefined
  return new RegExp(`"${flag}"\\s*:\\s*"([^"]+)"`).exec(cmd)?.[1]?.trim() || undefined
}

function firstFlag(rest: string, flags: readonly string[]): string | undefined {
  return flags.map((flag) => flagValue(rest, flag)).find(Boolean)
}

function parseCliCall(tool: ToolActivity): CliCall | null {
  const raw = tool.target.trim()
  const match = VOKIA_CLI_INVOCATION.exec(raw)
  if (!match) return null
  const rest = match[1].trim()
  const tokens = rest.split(/\s+/)
  const first = (tokens[0] ?? '').toLowerCase()
  const subcommand = first === GENERIC_SUBCOMMAND && tokens[1] ? tokens[1].toLowerCase() : first
  return { tool, raw, rest, subcommand, command: normalizeCommandName(subcommand) }
}

function delegateRow({ tool, raw, rest }: CliCall, nameOf: AgentNameOf): ActivityRowModel {
  const agentId = flagValue(rest, 'agent')
  const itemId = firstFlag(rest, ['item-id', 'itemId'])
  const agentLabel = agentId ? (nameOf(agentId) ?? agentId) : undefined
  return {
    id: tool.callId,
    icon: 'agent',
    verb: t(`activity.vokiaCli.delegate.${phaseOf(tool.status)}`),
    chip: agentLabel ? plainChip(agentLabel, raw) : undefined,
    meta: itemId ? `· ${itemId}` : undefined,
    failed: tool.status === 'failed',
  }
}

function criterionRow({ tool, raw, rest }: CliCall, criterionTextOf?: CriterionTextOf): ActivityRowModel {
  const criterionId = firstFlag(rest, ['criterion-id', 'criterionId'])
  const artifactId = firstFlag(rest, ['artifact-id', 'artifactId'])
  return {
    id: tool.callId,
    icon: 'check',
    verb: t(`activity.vokiaCommands.set_criterion.${phaseOf(tool.status)}`),
    text: (criterionId ? criterionTextOf?.(artifactId, criterionId) : undefined) ?? criterionId,
    chip: artifactId ? plainChip(artifactId, raw) : undefined,
    failed: tool.status === 'failed',
  }
}

function knownCommandRow(call: CliCall): ActivityRowModel | null {
  const spec = VOKIA_COMMAND_SPECS[call.command]
  if (!spec) return null
  const chipValue = spec.chipFields?.map((field) => flagValue(call.rest, field)).find(Boolean) ?? vokiaCommandDefaultChip(spec)
  return {
    id: call.tool.callId,
    icon: spec.icon,
    verb: vokiaCommandVerb(call.command, call.tool.status),
    chip: chipValue ? plainChip(chipValue, call.raw) : undefined,
    failed: call.tool.status === 'failed',
  }
}

// Comando do vokia-cli no terminal vira a mesma linha que a ferramenta MCP equivalente.
export function vokiaCliRow(tool: ToolActivity, nameOf: AgentNameOf, criterionTextOf?: CriterionTextOf): ActivityRowModel | null {
  const call = parseCliCall(tool)
  if (!call) return null
  if (call.command === DELEGATE_COMMAND) return delegateRow(call, nameOf)
  if (CRITERION_COMMANDS.has(call.command)) return criterionRow(call, criterionTextOf)
  return (
    knownCommandRow(call) ?? {
      id: tool.callId,
      icon: 'command',
      verb: commandPhrase(call.command, tool.status),
      chip: plainChip(call.subcommand || CLI_NAME, call.raw),
      failed: tool.status === 'failed',
    }
  )
}
