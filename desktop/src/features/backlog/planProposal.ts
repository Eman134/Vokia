import type { BacklogItem, ScriptBlock, TaskExecutionStyle } from './backlogTypes'
import type { PlanDepth, PlanDetailLevel } from './useItemPlan'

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

const RESEARCH_INSTRUCTION =
  'Pesquise o código relevante da pasta do projeto com as ferramentas de leitura, entenda o que deve ser feito e decomponha em lotes pequenos e verificáveis.'
// Vem no pedido, não no prompt de sistema: quem tria pode ser um executor, que não carrega as regras de coordenação.
const TRIAGE_TOOLS_INSTRUCTION =
  'Antes de planejar, chame get_orchestration (se a ferramenta não aparecer, app_command_call com name get_orchestration) para ver camadas, arestas e quem faz cada etapa. Classifique o esforço do card na escala Fibonacci (1, 2, 3, 5, 8 ou 13) com update_card e grave o plano com save_item_plan.'
const QUICK_INSTRUCTION = 'Triagem básica: delegue apenas ao agente Líder (sem incluir todo o flow) e mantenha um plano enxuto.'
const FULL_INSTRUCTION = 'Triagem completa: faça uma pesquisa completa e inclua todos os agentes do flow necessários nas etapas.'
const QUESTION_INSTRUCTION =
  'Naturalmente na triagem, sempre que precisar e houver dúvidas ou ambiguidades de acordo com o nível de detalhamento, abra uma decisão para o usuário (terminando a resposta com #decisao pergunta|<título>|<detalhe>|<opção1>;<opção2> ou via request_decision), a menos que seja solicitado explicitamente para não ter perguntas e seguir recomendações. Quando o usuário responder, continue a pesquisa.'
const USER_NOTE_PREFIX = 'Instruções do usuário (têm prioridade sobre o resto):'
const USER_REQUEST_OPEN =
  '<pedido_do_usuario> (texto literal; vale mais que a descrição e o plano. Não renomeie nem substitua nomes, números ou textos dele)'
const USER_REQUEST_CLOSE = '</pedido_do_usuario>'
const PRESERVE_REQUEST_INSTRUCTION =
  'Fidelidade ao pedido: a descrição do card pode ser melhorada, mas nunca remova nem troque fatos do pedido do usuário (nomes, personagens, números, textos, restrições). O artefato do plano carrega o pedido completo, e o ctx do #roteiro de cada etapa que depende dele repete os fatos de que ela precisa. Em conflito com o código ou com outra regra, abra uma decisão em vez de reinterpretar.'
export const PLAN_PROTOCOL_HINT =
  'primeira linha #plano-pronto e depois, um marcador por linha: #estimativa ~<tempo>, uma linha #lote <n>|<título>|<meta>|<tarefa>; <tarefa> por lote (ao menos um), se quiser uma linha #roteiro <n>|quem:<agente>~modelo:<modelo>~ctx:<contexto>~arq:<arquivo>, <arquivo>~passo:<passo>~pronto:<critério>~nao:<limite>~apos:<n>, <n> por lote (passo, pronto e nao podem se repetir; apos: lista os lotes que terminam antes, sem apos: vale o lote anterior, apos:0 começa junto do lote 1 e lotes com o mesmo apos: rodam em paralelo), #risco <frase curta>, #etiquetas <etiqueta>, <etiqueta> (livres, em minúsculas) e, se quiser, um resumo.'
const FINAL_INSTRUCTION =
  `Quando terminar, responda em português com a ${PLAN_PROTOCOL_HINT} Mesmo depois das respostas do usuário, termine sempre com #plano-pronto.`
const IMPORT_INSTRUCTION =
  'Converta o plano abaixo para o formato do Vokia sem pesquisa extensa: mantenha as etapas e os critérios do original, cada etapa vira um #lote e os critérios dela entram como pronto no #roteiro do lote. Escreva um #roteiro para o lote sempre que o original detalhar quem faz, arquivos, passos ou limites da etapa.'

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
  return note ? [`${USER_NOTE_PREFIX}\n${note}`] : []
}

const DETAIL_LEVEL_INSTRUCTIONS: Record<PlanDetailLevel, string> = {
  basico: 'Nível de detalhamento BÁSICO: no artefato do plano descreva objetivamente cada etapa e o que o agente deve fazer.',
  medio: 'Nível de detalhamento MÉDIO: no artefato do plano descreva bem cada etapa, arquivos/contexto principais e o que cada agente deve fazer.',
  detalhado: 'Nível de detalhamento MUITO DETALHADO: no artefato do plano descreva minuciosamente cada etapa, contexto, arquivos, passos exatos, critérios de pronto e limites do que cada agente deve fazer.',
}

export function userRequestParagraphs(item: BacklogItem): string[] {
  const request = item.userRequest?.trim()
  return request ? [[USER_REQUEST_OPEN, request, USER_REQUEST_CLOSE].join(LINE_SEPARATOR)] : []
}

// Quem executa recebe só o protocolo: o resumo livre e as confirmações do app ficam para quem lê o card.
export function planForExecution(planText: string): string {
  const parsed = parseProposal(planText)
  if (parsed.lots.length === 0) return planText
  return serializeProposal({ ...parsed, summary: '' })
}

const EXECUTION_STYLE_INSTRUCTIONS: Record<TaskExecutionStyle, string> = {
  team: 'Modo de execução escolhido: Flow. Distribua as etapas entre os agentes do flow conforme suas especialidades e fluxo de camadas.',
  solo: 'Modo de execução escolhido: Ponta a ponta (agente solo). Estruture o plano para um único agente responsável executar a implementação de ponta a ponta sem delegar etapas de implementação; outros agentes podem participar apenas pontualmente como observadores/revisores (parecer e revisão, sem editar código).',
}
const EXECUTION_STYLE_AUTO_INSTRUCTION =
  'Modo de execução não fixado: se houver dúvida se esta task deve ser executada pelo flow ou de ponta a ponta por um único agente (com os demais apenas como observadores/revisores), abra uma decisão via request_decision (kind: "escolha", options: ["Seguir com o flow", "Executar de ponta a ponta (outros só observam/revisam)"]) e registre a escolha no card via update_card (execution_style: "team" ou "solo").'

export function buildPlanPrompt(
  item: BacklogItem,
  depth: PlanDepth,
  detailLevel: PlanDetailLevel = 'medio',
  executionStyle?: TaskExecutionStyle | null,
): string {
  const effectiveStyle = executionStyle !== undefined ? executionStyle : (item.executionStyle ?? null)
  const parts = [`Triagem do item "${item.title}".`, ...userRequestParagraphs(item)]
  if (item.description) parts.push(`Descrição: ${item.description}`)
  if (item.criteria?.length) parts.push(`Critérios:\n${item.criteria.map((criterion) => `- ${criterion.text}`).join(LINE_SEPARATOR)}`)
  parts.push(
    RESEARCH_INSTRUCTION,
    TRIAGE_TOOLS_INSTRUCTION,
    depth === 'rapido' ? QUICK_INSTRUCTION : FULL_INSTRUCTION,
    effectiveStyle ? EXECUTION_STYLE_INSTRUCTIONS[effectiveStyle] : EXECUTION_STYLE_AUTO_INSTRUCTION,
    DETAIL_LEVEL_INSTRUCTIONS[detailLevel],
    PRESERVE_REQUEST_INSTRUCTION,
    QUESTION_INSTRUCTION,
  )
  parts.push(...userNoteParagraphs(item), FINAL_INSTRUCTION)
  return parts.join(PARAGRAPH_SEPARATOR)
}

export function buildAdjustPrompt(item: BacklogItem, proposal: string, instruction: string): string {
  return [
    `Ajuste o plano do item "${item.title}" conforme o pedido do usuário: ${instruction}`,
    `Plano atual:\n${proposal}`,
    ...userNoteParagraphs(item),
    FINAL_INSTRUCTION,
  ].join(PARAGRAPH_SEPARATOR)
}

export function buildImportPrompt(title: string, text: string): string {
  return [`Plano "${title}".`, IMPORT_INSTRUCTION, `Plano original:\n${text}`, FINAL_INSTRUCTION].join(PARAGRAPH_SEPARATOR)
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
