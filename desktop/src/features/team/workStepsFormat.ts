import { t } from '../../i18n'
import type { ToolActivity, ToolStatus, TurnActivity } from './events'
import type { HistoryWorkStepEntry } from './teamApi'
import { parseMcpToolName } from './activitySummary'

const WORK_STEPS_OPEN = '[work steps]'
const WORK_STEPS_CLOSE = '[end work steps]'
const OMITTED_PATTERN = /^\((\d+)\s+passos?\s+anteriores?\s+omitidos?\)$/i
const MAX_LOCAL_OUTPUT_TAIL_CHARS = 240

export interface ParsedWorkSteps {
  steps: string[]
  omittedCount: number
  provider?: string
}

function statusLabel(status: ToolStatus): string {
  switch (status) {
    case 'running':
      return 'running'
    case 'ok':
      return 'ok'
    case 'failed':
      return 'failed'
  }
}

function collapseWhitespace(text: string): string {
  return text.trim().replace(/\s+/g, ' ')
}

function tailText(raw: string, maxChars: number): string {
  const trimmed = raw.trim()
  if (trimmed.length <= maxChars) return trimmed
  return `…${trimmed.slice(trimmed.length - maxChars)}`
}

function toolDetailSummary(tool: ToolActivity): string {
  const d = tool.detail
  if (d) {
    if (d.kind === 'command') return d.subject ?? d.command
    if (d.kind === 'started') return d.cardId
    if (d.kind === 'updated') return `${d.taskId} → ${d.status}`
    if (d.kind === 'created' && d.id) return d.id
  }
  return collapseWhitespace(tool.target)
}

function formatLocalToolStep(
  tool: ToolActivity,
  pendingFiles: { status: string; paths: string[] } | null,
  steps: string[],
): { status: string; paths: string[] } | null {
  const flushFiles = () => {
    if (pendingFiles && pendingFiles.paths.length > 0) {
      steps.push(`files (${pendingFiles.status}): ${pendingFiles.paths.join(', ')}`)
    }
  }

  const status = statusLabel(tool.status)

  if (tool.category === 'edit') {
    const path = collapseWhitespace(tool.target)
    if (!path) return pendingFiles
    const entry = `edit ${path}`
    if (pendingFiles && pendingFiles.status === status) {
      pendingFiles.paths.push(entry)
      return pendingFiles
    }
    flushFiles()
    return { status, paths: [entry] }
  }

  if (tool.category === 'read' || tool.category === 'list' || tool.category === 'search') {
    return pendingFiles
  }

  flushFiles()

  if (tool.category === 'command') {
    const cmd = collapseWhitespace(tool.target)
    if (!cmd) return null
    let line = `$ ${cmd} (${status})`
    if (tool.result) {
      const tail = tailText(tool.result, MAX_LOCAL_OUTPUT_TAIL_CHARS)
      if (tail) {
        const indented = tail
          .split('\n')
          .slice(-3)
          .map((l) => `  ${l}`)
          .join('\n')
        line = `${line}\n${indented}`
      }
    }
    steps.push(line)
    return null
  }

  if (tool.category === 'mcp') {
    const name = collapseWhitespace(tool.name)
    const detail = toolDetailSummary(tool)
    if (name) {
      steps.push(detail ? `tool ${name} :: ${detail} (${status})` : `tool ${name} (${status})`)
    }
    return null
  }

  if (tool.category === 'app') {
    const commandName =
      tool.detail?.kind === 'command' && tool.detail.command.trim() !== ''
        ? tool.detail.command
        : tool.target.trim() || tool.name
    const clean = collapseWhitespace(commandName)
    const detail = toolDetailSummary(tool)
    if (clean) {
      const suffix = detail && detail !== clean ? ` :: ${detail}` : ''
      steps.push(`tool vokia/${clean}${suffix} (${status})`)
    }
    return null
  }

  if (tool.category === 'web') {
    if (tool.name.toLowerCase().includes('search')) {
      const query = collapseWhitespace(tool.target)
      if (query) steps.push(`searched: ${query}`)
    } else {
      const clean = collapseWhitespace(tool.name)
      if (clean) steps.push(`tool web/${clean} (${status})`)
    }
    return null
  }

  const clean = collapseWhitespace(tool.name)
  if (clean) steps.push(`tool ${clean} (${status})`)
  return null
}

export function workStepsFromActivity(activity: TurnActivity | undefined): ParsedWorkSteps {
  if (!activity || activity.tools.length === 0) {
    return { steps: [], omittedCount: 0 }
  }
  const steps: string[] = []
  let pendingFiles: { status: string; paths: string[] } | null = null
  for (const tool of activity.tools) {
    pendingFiles = formatLocalToolStep(tool, pendingFiles, steps)
  }
  if (pendingFiles && pendingFiles.paths.length > 0) {
    steps.push(`files (${pendingFiles.status}): ${pendingFiles.paths.join(', ')}`)
  }
  return { steps, omittedCount: 0 }
}

export function parseWorkStepsBlock(entry: HistoryWorkStepEntry): ParsedWorkSteps {
  const lines = entry.block.split(/\r?\n/)
  const steps: string[] = []
  let omittedCount = entry.omittedCount
  let currentStep: string[] = []

  const flushStep = () => {
    if (currentStep.length > 0) {
      steps.push(currentStep.join('\n'))
      currentStep = []
    }
  }

  for (const rawLine of lines) {
    const trimmed = rawLine.trim()
    if (trimmed === WORK_STEPS_OPEN || trimmed === WORK_STEPS_CLOSE) continue
    if (trimmed === '' && currentStep.length === 0) continue

    const omittedMatch = trimmed.match(OMITTED_PATTERN)
    if (omittedMatch) {
      const parsed = Number.parseInt(omittedMatch[1] ?? '0', 10)
      if (!Number.isNaN(parsed) && parsed > omittedCount) {
        omittedCount = parsed
      }
      continue
    }

    if (rawLine.startsWith('  ') && currentStep.length > 0) {
      currentStep.push(rawLine)
    } else {
      flushStep()
      currentStep.push(rawLine)
    }
  }
  flushStep()

  return {
    steps,
    omittedCount,
    provider: entry.provider,
  }
}

export function pickClosestWorkStepEntry(
  entries: readonly HistoryWorkStepEntry[],
  messageTime?: number,
): HistoryWorkStepEntry | undefined {
  if (entries.length === 0) return undefined
  if (messageTime === undefined) return entries[0]
  let best = entries[0]
  let bestDiff = Math.abs(best.createdAt - messageTime)
  for (let i = 1; i < entries.length; i += 1) {
    const candidate = entries[i]
    const diff = Math.abs(candidate.createdAt - messageTime)
    if (diff < bestDiff) {
      best = candidate
      bestDiff = diff
    }
  }
  return best
}

export interface FormattedWorkStep {
  icon: "command" | "edit" | "search" | "provider" | "app" | "web" | "other"
  summary: string
  detail?: string
  failed: boolean
}

const VOKIA_MCP_ICON_BY_FN: Readonly<Record<string, FormattedWorkStep['icon']>> = {
  list_backlog: 'app',
  read_card: 'app',
  create_card: 'app',
  create_backlog_item: 'app',
  move_card: 'app',
  move_backlog_item: 'app',
  update_card: 'edit',
  update_backlog_item: 'edit',
  delegate: 'app',
  app_command_call: 'command',
  app_commands_list: 'search',
  command_search: 'search',
  get_orchestration: 'app',
  list_agents: 'app',
  save_item_plan: 'edit',
  update_item_plan: 'edit',
  set_criterion: 'edit',
  artifact_set_criterion: 'edit',
  create_artifact: 'edit',
  get_artifact: 'app',
  list_artifacts: 'app',
  request_decision: 'app',
  propose_request: 'app',
  submit_for_review: 'app',
  get_variables: 'app',
  set_variable: 'edit',
  web_search: 'web',
  memory_graph_query: 'search',
  memory_graph_save: 'edit',
}

function formatMcpStep(rawName: string, extraDetail: string | undefined, failed: boolean): FormattedWorkStep {
  const { server, fn } = parseMcpToolName(rawName)
  if (server === 'vokia' || (!server && Object.hasOwn(VOKIA_MCP_ICON_BY_FN, fn))) {
    const icon = VOKIA_MCP_ICON_BY_FN[fn]
    if (icon) {
      return {
        icon,
        summary: t(`activity.workSteps.mcp.${fn}.${failed ? 'failed' : 'ok'}`),
        detail: extraDetail || fn,
        failed,
      }
    }
    return {
      icon: 'app',
      summary: t(failed ? 'activity.workSteps.vokiaToolFailed' : 'activity.workSteps.vokiaToolOk'),
      detail: extraDetail || fn,
      failed,
    }
  }
  if (server) {
    return {
      icon: 'provider',
      summary: t(failed ? 'activity.workSteps.mcpServerFailed' : 'activity.workSteps.mcpServerOk', { server }),
      detail: extraDetail ? `${fn} · ${extraDetail}` : fn,
      failed,
    }
  }
  return {
    icon: 'provider',
    summary: t(failed ? 'activity.workSteps.toolFailed' : 'activity.workSteps.toolOk'),
    detail: extraDetail ? `${fn} · ${extraDetail}` : fn,
    failed,
  }
}

export function formatWorkStepDisplay(raw: string): FormattedWorkStep {
  const firstLine = raw.split("\n")[0]?.trim() ?? raw.trim()
  const failed = /\(failed\)$/i.test(firstLine)
  const clean = firstLine.replace(/\s*\((ok|running|failed)\)$/i, "").trim()

  if (clean.startsWith("$ ")) {
    const cmd = clean.slice(2).trim()
    if (/^mcp(?:__|_)[a-z0-9_-]+/i.test(cmd)) {
      const [toolToken, ...rest] = cmd.split(/\s+/)
      return formatMcpStep(toolToken!, rest.join(' ').trim() || undefined, failed)
    }
    return {
      icon: "command",
      summary: t(failed ? "activity.workSteps.commandFailed" : "activity.workSteps.commandOk"),
      detail: cmd,
      failed,
    }
  }
  if (/^files:/i.test(clean) || /^files\s*\(/i.test(firstLine)) {
    const detail = clean.replace(/^files\s*(?:\([^)]*\))?:\s*/i, "").trim()
    return { icon: "edit", summary: t("activity.workSteps.editedFiles"), detail: detail || undefined, failed }
  }
  if (/^searched:/i.test(clean)) {
    return { icon: "web", summary: t("activity.workSteps.webSearched"), detail: clean.slice("searched:".length).trim(), failed }
  }
  if (/^tool\s+/i.test(clean)) {
    const body = clean.slice(5).trim()
    const sepIdx = body.indexOf(' :: ')
    const name = sepIdx >= 0 ? body.slice(0, sepIdx).trim() : body
    const extraDetail = sepIdx >= 0 ? body.slice(sepIdx + 4).trim() || undefined : undefined
    return formatMcpStep(name, extraDetail, failed)
  }
  return { icon: "other", summary: clean, failed }
}
