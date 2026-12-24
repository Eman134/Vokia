import type { BacklogItem, ScriptBlock, TaskExecutionStyle } from './backlogTypes'
import type { PlanDepth, PlanDetailLevel } from './useItemPlan'
import { t } from '../../i18n'

export const PLAN_READY_MARKER = '#plano-pronto'
const ESTIMATE_MARKER = '#estimativa'
const LOT_MARKER = '#lote'
const SCRIPT_MARKER = '#roteiro'
const RISK_MARKER = '#risco'
const TAGS_MARKER = '#etiquetas'
const LOT_FIELD_SEPARATOR = '|'
const SCRIPT_ENTRY_SEPARATOR = '~'
const SCRIPT_KEY_SEPARATOR = ':'
const FILE_SEPARATOR = ','
const TAG_SEPARATOR = ','
const TASK_SEPARATOR = ';'
const TASKS_JOINER = `${TASK_SEPARATOR} `
const DEPENDENCY_SEPARATOR = ','
const LIST_JOINER = ', '
const LINE_SEPARATOR = '\n'
const PARAGRAPH_SEPARATOR = '\n\n'
const LOT_NUMBER_PATTERN = /^\d+$/
const LINE_BREAKS = /\s*\n\s*/g
const SCRIPT_KEY = {
  who: 'quem',
  model: 'modelo',
  context: 'ctx',
  files: 'arq',
  step: 'passo',
  done: 'pronto',
  limit: 'nao',
  after: 'apos',
} as const

const USER_REQUEST_OPEN = '<pedido_do_usuario>'
const USER_REQUEST_CLOSE = '</pedido_do_usuario>'

// Os prompts vão no pedido, não no prompt de sistema: quem tria pode ser um executor, que não carrega as regras de coordenação.
function prompt(key: string, values: Record<string, string> = {}): string {
  return t(`backlog.prompts.${key}`, values)
}

export function planProtocolHint(): string {
  return prompt('protocol')
}

function finalInstruction(): string {
  return prompt('final', { protocol: planProtocolHint() })
}

export interface LotScript {
  who?: string
  model?: string
  // Lotes que terminam antes deste; ausente = lote anterior, vazio = começa junto do primeiro.
  after?: number[]
  block: ScriptBlock
}

export interface ProposalLot {
  n: number
  title: string
  meta: string
  tasks: string
  script?: LotScript
}

export interface ParsedProposal {
  estimate: string
  lots: ProposalLot[]
  risk: string
  tags: string[]
  summary: string
}

export function isFinalReply(text: string): boolean {
  return text.split(LINE_SEPARATOR).some((line) => line.trim() === PLAN_READY_MARKER)
}

function parseLot(rest: string, n: number): ProposalLot | undefined {
  const fields = rest.split(LOT_FIELD_SEPARATOR).map((field) => field.trim())
  if (fields[0] !== undefined && LOT_NUMBER_PATTERN.test(fields[0])) fields.shift()
  const [title = '', meta = '', tasks = ''] = fields
  return title === '' ? undefined : { n, title, meta, tasks }
}

function parseDependencies(value: string): number[] {
  return value
    .split(DEPENDENCY_SEPARATOR)
    .map((part) => Number(part.trim()))
    .filter((dependency) => Number.isInteger(dependency) && dependency > 0)
}

function parseLotScript(rest: string): { n: number; script: LotScript } | undefined {
  const pipeIndex = rest.indexOf(LOT_FIELD_SEPARATOR)
  if (pipeIndex === -1) return undefined
  const lotField = rest.slice(0, pipeIndex).trim()
  if (!LOT_NUMBER_PATTERN.test(lotField)) return undefined
  const n = Number(lotField)
  const body = rest.slice(pipeIndex + 1).trim()
  if (n < 1 || body === '') return undefined

  let who: string | undefined
  let model: string | undefined
  let after: number[] | undefined
  const block: ScriptBlock = { context: '', files: [], steps: [], done: [], limits: [] }

  for (const rawEntry of body.split(SCRIPT_ENTRY_SEPARATOR)) {
    const entry = rawEntry.trim()
    if (entry === '') continue
    const colonIndex = entry.indexOf(SCRIPT_KEY_SEPARATOR)
    if (colonIndex === -1) return undefined
    const key = entry.slice(0, colonIndex).trim().toLowerCase()
    const value = entry.slice(colonIndex + 1).trim()
    switch (key) {
      case SCRIPT_KEY.who:
        if (value !== '') who = value
        break
      case SCRIPT_KEY.model:
        if (value !== '') model = value
        break
      case SCRIPT_KEY.context:
        block.context = value
        break
      case SCRIPT_KEY.files:
        block.files = value
          .split(FILE_SEPARATOR)
          .map((file) => file.trim())
          .filter((file) => file !== '')
        break
      case SCRIPT_KEY.step:
        if (value !== '') block.steps.push(value)
        break
      case SCRIPT_KEY.done:
        if (value !== '') block.done.push(value)
        break
      case SCRIPT_KEY.limit:
        if (value !== '') block.limits.push(value)
        break
      case SCRIPT_KEY.after:
        if (value !== '') after = parseDependencies(value)
        break
      default:
        return undefined
    }
  }

  return { n, script: { ...(who ? { who } : {}), ...(model ? { model } : {}), ...(after ? { after } : {}), block } }
}

export function parseProposal(text: string): ParsedProposal {
  const parsed: ParsedProposal = { estimate: '', lots: [], risk: '', tags: [], summary: '' }
  const summary: string[] = []
  const scriptsByLot = new Map<number, LotScript>()
  for (const raw of text.split(LINE_SEPARATOR)) {
    const line = raw.trim()
    if (line === PLAN_READY_MARKER) continue
    if (line.startsWith(ESTIMATE_MARKER)) {
      parsed.estimate = line.slice(ESTIMATE_MARKER.length).trim()
    } else if (line.startsWith(LOT_MARKER)) {
      const lot = parseLot(line.slice(LOT_MARKER.length), parsed.lots.length + 1)
      if (lot) parsed.lots.push(lot)
    } else if (line.startsWith(SCRIPT_MARKER)) {
      const parsedScript = parseLotScript(line.slice(SCRIPT_MARKER.length))
      if (parsedScript) scriptsByLot.set(parsedScript.n, parsedScript.script)
    } else if (line.startsWith(RISK_MARKER)) {
      parsed.risk = line.slice(RISK_MARKER.length).trim()
    } else if (line.startsWith(TAGS_MARKER)) {
      parsed.tags = line
        .slice(TAGS_MARKER.length)
        .split(TAG_SEPARATOR)
        .map((tag) => tag.trim())
        .filter((tag) => tag !== '')
    } else {
      summary.push(raw)
    }
  }
  for (const lot of parsed.lots) {
    const script = scriptsByLot.get(lot.n)
    if (script) lot.script = script
  }
  parsed.summary = summary.join(LINE_SEPARATOR).trim()
  return parsed
}

function userNoteParagraphs(item: BacklogItem): string[] {
  const note = item.planNote?.trim()
  return note ? [`${prompt('userNote')}\n${note}`] : []
}

const DETAIL_LEVEL_KEYS: Record<PlanDetailLevel, string> = {
  basico: 'detailBasico',
  medio: 'detailMedio',
  detalhado: 'detailDetalhado',
}

export function userRequestParagraphs(item: BacklogItem): string[] {
  const request = item.userRequest?.trim()
  return request ? [[`${USER_REQUEST_OPEN} ${prompt('userRequestNote')}`, request, USER_REQUEST_CLOSE].join(LINE_SEPARATOR)] : []
}

// Quem executa recebe só o protocolo: o resumo livre e as confirmações do app ficam para quem lê o card.
export function planForExecution(planText: string): string {
  const parsed = parseProposal(planText)
  if (parsed.lots.length === 0) return planText
  return serializeProposal({ ...parsed, summary: '' })
}

const EXECUTION_STYLE_KEYS: Record<TaskExecutionStyle, string> = { team: 'styleTeam', solo: 'styleSolo' }

export function buildPlanPrompt(
  item: BacklogItem,
  depth: PlanDepth,
  detailLevel: PlanDetailLevel = 'medio',
  executionStyle?: TaskExecutionStyle | null,
): string {
  const effectiveStyle = executionStyle !== undefined ? executionStyle : (item.executionStyle ?? null)
  const parts = [prompt('planTitle', { title: item.title }), ...userRequestParagraphs(item)]
  if (item.description) parts.push(prompt('description', { text: item.description }))
  if (item.criteria?.length) parts.push(`${prompt('criteria')}\n${item.criteria.map((criterion) => `- ${criterion.text}`).join(LINE_SEPARATOR)}`)
  parts.push(
    prompt('research'),
    prompt('triageTools'),
    prompt(depth === 'rapido' ? 'quick' : 'full'),
    prompt(effectiveStyle ? EXECUTION_STYLE_KEYS[effectiveStyle] : 'styleAuto'),
    prompt(DETAIL_LEVEL_KEYS[detailLevel]),
    prompt('preserveRequest'),
    prompt('question'),
  )
  parts.push(...userNoteParagraphs(item), finalInstruction())
  return parts.join(PARAGRAPH_SEPARATOR)
}

export function buildAdjustPrompt(item: BacklogItem, proposal: string, instruction: string): string {
  return [
    prompt('adjust', { title: item.title, instruction }),
    `${prompt('currentPlan')}\n${proposal}`,
    ...userNoteParagraphs(item),
    finalInstruction(),
  ].join(PARAGRAPH_SEPARATOR)
}

export function buildImportPrompt(title: string, text: string): string {
  return [prompt('importTitle', { title }), prompt('import'), `${prompt('originalPlan')}\n${text}`, finalInstruction()].join(PARAGRAPH_SEPARATOR)
}

// Os separadores do protocolo dentro de um campo quebrariam a linha ao ser lida de volta por parseProposal.
function protocolField(value: string, separators: readonly string[]): string {
  return separators.reduce((text, separator) => text.split(separator).join(' '), value.replace(LINE_BREAKS, ' ')).trim()
}

function lotLine(lot: ProposalLot, n: number): string {
  const fields = [lot.title, lot.meta, lot.tasks].map((field) => protocolField(field, [LOT_FIELD_SEPARATOR]))
  return `${LOT_MARKER} ${[String(n), ...fields].join(LOT_FIELD_SEPARATOR)}`
}

function scriptLine(script: LotScript, n: number): string | undefined {
  const entry = (key: string, value: string): string[] => {
    const clean = protocolField(value, [SCRIPT_ENTRY_SEPARATOR])
    return clean === '' ? [] : [`${key}${SCRIPT_KEY_SEPARATOR}${clean}`]
  }
  const files = script.block.files.map((file) => protocolField(file, [SCRIPT_ENTRY_SEPARATOR, FILE_SEPARATOR]))
  const entries = [
    ...entry(SCRIPT_KEY.who, script.who ?? ''),
    ...entry(SCRIPT_KEY.model, script.model ?? ''),
    ...(script.after ? [`${SCRIPT_KEY.after}${SCRIPT_KEY_SEPARATOR}${script.after.length === 0 ? 0 : script.after.join(LIST_JOINER)}`] : []),
    ...entry(SCRIPT_KEY.context, script.block.context),
    ...entry(SCRIPT_KEY.files, files.filter((file) => file !== '').join(LIST_JOINER)),
    ...script.block.steps.flatMap((step) => entry(SCRIPT_KEY.step, step)),
    ...script.block.done.flatMap((done) => entry(SCRIPT_KEY.done, done)),
    ...script.block.limits.flatMap((limit) => entry(SCRIPT_KEY.limit, limit)),
  ]
  return entries.length === 0 ? undefined : `${SCRIPT_MARKER} ${n}${LOT_FIELD_SEPARATOR}${entries.join(SCRIPT_ENTRY_SEPARATOR)}`
}

// Inverso de parseProposal: os lotes são renumerados pela ordem, como o parser já faz ao ler.
export function serializeProposal(parsed: ParsedProposal): string {
  const lines = [PLAN_READY_MARKER]
  const estimate = protocolField(parsed.estimate, [])
  if (estimate !== '') lines.push(`${ESTIMATE_MARKER} ${estimate}`)
  parsed.lots.forEach((lot, index) => {
    const n = index + 1
    lines.push(lotLine(lot, n))
    const script = lot.script ? scriptLine(lot.script, n) : undefined
    if (script) lines.push(script)
  })
  const risk = protocolField(parsed.risk, [])
  if (risk !== '') lines.push(`${RISK_MARKER} ${risk}`)
  const tags = parsed.tags.map((tag) => protocolField(tag, [TAG_SEPARATOR])).filter((tag) => tag !== '')
  if (tags.length > 0) lines.push(`${TAGS_MARKER} ${tags.join(LIST_JOINER)}`)
  const summary = parsed.summary.trim()
  if (summary !== '') lines.push('', summary)
  return lines.join(LINE_SEPARATOR)
}

export function splitTasks(tasks: string): string[] {
  return tasks
    .split(TASK_SEPARATOR)
    .map((task) => task.trim())
    .filter((task) => task !== '')
}

export function joinTasks(tasks: readonly string[]): string {
  return tasks
    .map((task) => task.trim())
    .filter((task) => task !== '')
    .join(TASKS_JOINER)
}
