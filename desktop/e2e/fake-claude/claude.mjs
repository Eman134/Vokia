import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createInterface } from 'node:readline'
import { spawn, spawnSync } from 'node:child_process'
import { join } from 'node:path'

// CLI falso para os roteiros da Etapa 6R-3. Lê configuração e log a cada chamada, então o E2E troca o
// roteiro entre cenários sem reiniciar o app. Com FAKE_CLAUDE_REAL, repassa ao claude real e só registra.
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const REAL_CLI = process.env.FAKE_CLAUDE_REAL
const LOG_PATH = join(FAKE_DIR, 'fake-log.jsonl')
const CONFIG_PATH = join(FAKE_DIR, 'fake-config.json')
const INTERPRETER_PREFIX = 'You extract a task definition'
const VERIFIER_PREFIX = 'You check whether a goal was met'
const DEFAULT_VERDICT = 'ATINGIDO\nMotivo: critério cumprido'
const AGENT_ROLE_RE = /^(?:<role>)?You are ([\p{L}\d]+),/u
const DESTINATARIO_RE = /Recipient: ([^\s.]+)\./u
const PEDIDO_MARK = 'Request: '
const COUNT_REQUEST_RE = /\bcont\w*\b.*\baté (\d+)/i
const ANIMAL_REQUEST_RE = /animal/i
const SUM_REQUEST_RE = /\d\s*\+\s*\d/
const COUNT_VAR_RE = /^- contagem \(número, [^)]*\): (-?\d+)$/m
const COUNT_OBJECTIVE_RE = /^goal: contar/
const ANIMALS_OBJECTIVE_RE = /^goal: alternar animais/
const ANIMALS_VAR_RE = /^- animais \(lista, /m
const CONVERSATION_SECTION_RE = /^conversation:\n((?:- .*(?:\n|$))+)/m
const CONVERSATION_ENTRY_PREFIX = '- '
const CONVERSATION_SEPARATOR = ', '
const REQUEST_RE = /^(?:instruction|request): Pedido do usuário: (.*)$/m
const OTHER = { Ember: 'Vexa', Vexa: 'Ember' }
const DEFAULT_ANIMALS = { Vexa: ['gato', 'cão', 'leão', 'urso', 'lobo'], Ember: ['pato', 'vaca', 'cobra', 'tigre', 'rato'] }

// Variáveis de credencial que o app deixou (ou não) chegar à CLI: o E2E de ambiente confere o log.
const ENV_SEEN = {
  apiKey: Boolean(process.env.ANTHROPIC_API_KEY),
  authToken: Boolean(process.env.ANTHROPIC_AUTH_TOKEN),
  oauthToken: process.env.CLAUDE_CODE_OAUTH_TOKEN ?? null,
  baseUrl: process.env.ANTHROPIC_BASE_URL ?? null,
}

const SESSIONS_DIR = join(FAKE_DIR ?? '', 'sessoes')
const SESSIONS_LOG_PATH = join(FAKE_DIR ?? '', 'fake-sessions.jsonl')
const RESUME_FAILURES_PATH = join(FAKE_DIR ?? '', 'resume-failures.count')
// Delegação com brief: o pedido do ajudante vai na primeira linha do bloco <tarefa>.
const TASK_BLOCK_RE = /<tarefa[^>]*>\n(.*)\n/
const INSTRUCTION_RE = /^(?:instruction|request): (.*)$/m
const USER_REQUEST_PREFIX = 'Pedido do usuário: '
const REQUEST_LINE_RE = /^(?:goal|instruction|request): (.*)$/gm
const REMEMBER_RE = /^lembre: (.+)$/
const RECALL_RE = /^o que eu disse\?/
const RUN_RE = /^rode (.+)$/
const CREATE_RE = /^crie (\S+) com (.+)$/
const DELAY_RE = /^demore (\d+)s ?(.*)$/
const WORK_RE = /^trabalhe (\d+)s$/
const RESPOND_RE = /^responda (.+)$/s
const LITERAL_NEWLINE = '\\n'
const REJECTION_MARK = 'Your previous reply was rejected: '
const LAST_RESPONSE_PATH = join(FAKE_DIR ?? '', 'ultima-resposta.txt')
// "ferramenta <nome> <json>" chama o servidor MCP real do app com o token do --mcp-config (M13); "ferramenta@tokenerrado" manda um token inválido.
const TOOL_RE = /^ferramenta(@tokenerrado)? (\w+) (.+)$/s
// "ferramentas [[nome, args], ...]": várias chamadas MCP na mesma resposta (delegação paralela).
const TOOLS_RE = /^ferramentas (.+)$/s
const TOOLS_LIST_RE = /^ferramentas$/
const WRONG_TOKEN = 'token-errado-do-teste'
const REAL_STREAM_PATH = join(FAKE_DIR ?? '', 'real-stream.jsonl')
const TOKENS_PATH = join(FAKE_DIR ?? '', 'tokens.txt')
const TOOLS_LIST_PATH = join(FAKE_DIR ?? '', 'tools-list.json')
const MCP_TOOL_PREFIX = 'mcp__vokia__'
const BEARER = 'Bearer '
const SAMPLE_RE = /^repita a amostra( com segredos)?$/
const SAMPLE_PATH = new URL('../fixtures/claude-stream-real.jsonl', import.meta.url)
const SAMPLE_SKIPPED_TYPES = ['system', 'result']
const SAMPLE_GAP_MS = 20
// Replay da captura real do CLI (Read com offset/limit, Glob, Grep, TaskCreate, TaskUpdate). O intervalo maior deixa o E2E ler as linhas ao vivo.
const CAPTURE_RE = /^repita a captura$/
const CAPTURE_PATH = new URL('../fake/atividade-aat0.jsonl', import.meta.url)
const CAPTURE_GAP_MS = 600
const LINE_BREAK = String.fromCharCode(10)
const assistantLine = (...content) => ({ type: 'assistant', message: { content } })
const toolUse = (id, name, input) => ({ type: 'tool_use', id, name, input })
const userLine = (content) => ({ type: 'user', message: { content: [content] } })
const WORK_LINES = [
  assistantLine({ type: 'text', text: 'Vou olhar o projeto.' }),
  assistantLine(toolUse('t1', 'Bash', { command: 'git status' })),
  userLine({ type: 'tool_result', tool_use_id: 't1', content: 'On branch main\nnothing to commit' }),
  assistantLine(toolUse('t2', 'Bash', { command: 'export GITHUB_TOKEN=ghp_e2eFakeToken1234567890abcdefABCDEF' })),
  userLine({ type: 'tool_result', tool_use_id: 't2', is_error: true, content: [{ type: 'text', text: 'Authorization: Bearer e2e-fake-bearer-123456' }] }),
  assistantLine({ type: 'thinking', thinking: 'PENSAMENTO_E2E' }, toolUse('t3', 'Write', { file_path: 'notas.txt', content: 'CONTEUDO_SECRETO_E2E' })),
  userLine({ type: 'tool_result', tool_use_id: 't3', content: 'ok' }),
  assistantLine(toolUse('t4', 'Write', { file_path: 'config.txt', content: 'API_KEY=ghp_e2eWriteToken9876543210ABCD\nCONTEUDO_VISIVEL_E2E' })),
  userLine({ type: 'tool_result', tool_use_id: 't4', content: 'gravado' }),
  assistantLine(toolUse('t5', 'Edit', { file_path: 'notas.txt', old_string: 'ANTIGO_E2E', new_string: 'NOVO_E2E' })),
  userLine({ type: 'tool_result', tool_use_id: 't5', content: 'editado' }),
  assistantLine({ type: 'text', text: 'Pronto.' }),
]
const SECRET_LINES = [
  assistantLine(toolUse('s1', 'Bash', { command: 'curl -H "Authorization: Bearer e2e-fake-bearer-123456" https://api.example.test && export GITHUB_TOKEN=ghp_e2eFakeToken1234567890abcdefABCDEF' })),
  userLine({ type: 'tool_result', tool_use_id: 's1', content: 'SAIDA_COMANDO_E2E' }),
  assistantLine(toolUse('s2', 'Write', { file_path: 'segredo.txt', content: 'CONTEUDO_SECRETO_E2E' })),
  userLine({ type: 'tool_result', tool_use_id: 's2', content: 'ok' }),
  assistantLine(toolUse('s3', 'Read', { file_path: 'ausente.txt' })),
  userLine({ type: 'tool_result', tool_use_id: 's3', is_error: true, content: 'File does not exist.' }),
]
const DELEGATE_RE = /^peça ao ([\p{L}\d]+): (.+)$/u
const ANSWERED_RE = /^([\p{L}\d]+) respondeu: (.+)$/su
const MS_PER_SECOND = 1000
// Mesmo formato da CLI real: "default" traz o modelo resolvido e os demais, o alias.
const DISCOVERY_MODELS = [
  { value: 'default', resolvedModel: 'claude-opus-fake' },
  { value: 'opus', resolvedModel: 'claude-opus-fake' },
  { value: 'sonnet', resolvedModel: 'claude-sonnet-fake' },
  { value: 'haiku', resolvedModel: 'claude-haiku-fake' },
]
const RESUME_NOT_FOUND = 'No conversation found with session ID:'

const args = process.argv.slice(2)

// Aberta num terminal, a CLI real espera o usuário até ser encerrada; sem isto o painel fecharia na hora.
if (process.stdin.isTTY) {
  process.stdout.write(`claude falso ${args.join(' ')}\r\n> `)
  await new Promise((resolve) => process.stdin.resume().once('end', resolve))
  process.exit(0)
}

function option(name) {
  const index = args.indexOf(name)
  return index === -1 ? null : args[index + 1]
}

function readConfig() {
  return existsSync(CONFIG_PATH) ? JSON.parse(readFileSync(CONFIG_PATH, 'utf8')) : {}
}

function readLog() {
  if (!existsSync(LOG_PATH)) {
    return []
  }
  return readFileSync(LOG_PATH, 'utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line))
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

// Servidores que a CLI recebeu no --mcp-config desta sessão (o app apaga o arquivo ao fim), para o E2E conferir as conexões MCP.
function mcpServerNames() {
  const path = option('--mcp-config')
  if (path === null || !existsSync(path)) return []
  return Object.keys(JSON.parse(readFileSync(path, 'utf8')).mcpServers ?? {})
}

function interpret(message, config, first) {
  const pedido = message.slice(message.indexOf(PEDIDO_MARK) + PEDIDO_MARK.length)
  const override = (config.interpreter ?? []).find((item) => pedido.includes(item.match))
  if (override) {
    return typeof override.reply === 'string' ? override.reply : JSON.stringify(override.reply)
  }
  const destinatario = DESTINATARIO_RE.exec(message)[1]
  const both = [destinatario, OTHER[destinatario] ?? 'Ember']
  const count = COUNT_REQUEST_RE.exec(pedido)
  if (count !== null) {
    const limit = Number(count[1])
    return JSON.stringify({
      nova_tarefa: true,
      objetivo: `contar até ${limit} alternadamente`,
      participantes: both,
      alternar: true,
      variaveis: [
        { nome: 'contagem', tipo: 'numero', valor: 0, regra: 'mais_um' },
        { nome: 'limite', tipo: 'numero', valor: limit, regra: 'so_leitura' },
      ],
      parada: { variavel: 'contagem', alcanca: 'limite' },
    })
  }
  if (ANIMAL_REQUEST_RE.test(pedido)) {
    return JSON.stringify({
      nova_tarefa: true,
      objetivo: 'alternar animais',
      participantes: both,
      alternar: true,
      variaveis: [{ nome: 'animais', tipo: 'lista', valor: [], regra: 'livre' }],
      parada: null,
    })
  }
  const isSum = SUM_REQUEST_RE.test(pedido)
  return JSON.stringify({
    nova_tarefa: isSum || first,
    objetivo: isSum ? 'responder 1+1' : 'conversar',
    participantes: [destinatario],
    alternar: false,
    variaveis: [],
    parada: null,
  })
}

function countReply(name, message, role, config, log) {
  const current = Number(COUNT_VAR_RE.exec(message)[1])
  const next = current + 1
  const attempt = log.filter((entry) => entry.role === role && COUNT_VAR_RE.exec(entry.message)?.[1] === String(current)).length + 1
  const fault = config.faults?.[name]?.[next]
  if (fault !== undefined && attempt <= fault.wrong) {
    return fault.text ?? `$contagem = ${next + 1}`
  }
  return `$contagem = ${next}`
}

function animalReply(name, config, log) {
  const sequence = (config.animals ?? DEFAULT_ANIMALS)[name]
  const turn = log.filter((entry) => entry.role.startsWith(`You are ${name},`) && ANIMALS_VAR_RE.test(entry.message)).length
  return `$animais += ${sequence[Math.min(turn, sequence.length - 1)]}`
}

function freeReply(message) {
  // Turno delegado traz só "instruction: <texto>", sem o "Pedido do usuário".
  const request = REQUEST_RE.exec(message)?.[1] ?? INSTRUCTION_RE.exec(message)?.[1] ?? ''
  const conversation = (CONVERSATION_SECTION_RE.exec(message)?.[1] ?? '')
    .split('\n')
    .filter(Boolean)
    .map((entry) => entry.slice(CONVERSATION_ENTRY_PREFIX.length))
    .join(CONVERSATION_SEPARATOR)
  if (request.includes('1+1')) {
    return '1 + 1 = 2.'
  }
  if (request.includes('asad')) {
    return 'Não entendi "asad". Pode me dizer o que você precisa?'
  }
  if (request.includes('e agora?')) {
    return `Seguindo a conversa: ${conversation}`
  }
  if (/\boi\b/i.test(request)) {
    return 'Oi! Em que posso ajudar?'
  }
  return `Entendi: ${request}`
}

// Veredito do verificador de objetivo (config.verifier, na ordem das consultas; a última se repete).
function verifierReply(config, log) {
  const verdicts = config.verifier ?? [DEFAULT_VERDICT]
  const asked = log.filter((entry) => entry.role.startsWith(VERIFIER_PREFIX)).length
  return verdicts[Math.min(asked, verdicts.length - 1)]
}

// Entrada do roteiro de agentes (config.script, na ordem das chamadas): texto com {n} = nº da chamada; null = resposta embutida.
function agentReply(name, message, role, config, log) {
  const calls = log.filter((entry) => !entry.role.startsWith(INTERPRETER_PREFIX) && !entry.role.startsWith(VERIFIER_PREFIX)).length
  const scripted = config.script?.[calls]
  if (typeof scripted === 'string') {
    return scripted.replaceAll('{n}', String(calls + 1))
  }
  if (COUNT_OBJECTIVE_RE.test(message) && COUNT_VAR_RE.test(message)) {
    return countReply(name, message, role, config, log)
  }
  if (ANIMALS_OBJECTIVE_RE.test(message) && ANIMALS_VAR_RE.test(message)) {
    return animalReply(name, config, log)
  }
  return freeReply(message)
}

function emitFake(text, message, role, extra = {}) {
  appendFileSync(LOG_PATH, `${JSON.stringify({ env: ENV_SEEN, role, message, resume: option('--resume'), cwd: process.cwd(), argv: args.filter((item) => item !== message && item !== role), reply: text, ...extra })}
`)
  process.stdout.write(
    `${JSON.stringify({ type: 'system', subtype: 'init', session_id: 'fake' })}
` +
      `${JSON.stringify({ type: 'result', subtype: 'success', is_error: false, result: text, session_id: 'fake' })}
`,
  )
  process.exit(0)
}

// Modo de passagem: `maxAgentCalls` é o teto de segurança do teste (a chamada seguinte sai com erro) e
// `script[i]` (string) substitui a resposta do modelo na i-ésima chamada de agente, para injetar uma resposta mista.
function passThrough(message, role) {
  const config = readConfig()
  if (!role.startsWith(INTERPRETER_PREFIX)) {
    const calls = readLog().filter((entry) => !entry.role.startsWith(INTERPRETER_PREFIX)).length
    if (config.maxAgentCalls !== undefined && calls >= config.maxAgentCalls) {
      process.stderr.write(`teto de segurança do teste: ${config.maxAgentCalls} turnos
`)
      process.exit(1)
    }
    if (typeof config.script?.[calls] === 'string') {
      emitFake(config.script[calls], message, role, { injected: true })
    }
  }
  const result = spawnSync(REAL_CLI, args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'] })
  const resultLine = result.stdout
    .split('\n')
    .filter(Boolean)
    .map((line) => {
      try {
        return JSON.parse(line)
      } catch {
        return null
      }
    })
    .find((item) => item?.type === 'result')
  appendFileSync(
    LOG_PATH,
    `${JSON.stringify({ env: ENV_SEEN, role, message, resume: option('--resume'), cwd: process.cwd(), argv: args.filter((item) => item !== message && item !== role), reply: resultLine?.result ?? null, exit: result.status })}\n`,
  )
  process.stdout.write(result.stdout)
  process.stderr.write(result.stderr)
  process.exit(result.status ?? 1)
}

// Sondagem de versão não é turno de agente: registrada, ela gastaria uma entrada de `script`.
if (args[0] === '--version') {
  process.stdout.write('2.1.0 (Claude Code)\n')
  process.exit(0)
}

if (args[0] === 'auth') {
  if (REAL_CLI) {
    const result = spawnSync(REAL_CLI, args, { stdio: 'inherit' })
    process.exit(result.status ?? 1)
  }
  process.stdout.write('{"loggedIn":true}\n')
  process.exit(0)
}

const LIVE_MODE = option('--input-format') === 'stream-json'
const role = option('--append-system-prompt') ?? ''

// Linhas do prompt que carregam o pedido: o objetivo também vale, porque a continuação automática depois de uma queda troca a linha do pedido mas mantém o objetivo.
function requestLines(message) {
  return [...message.matchAll(REQUEST_LINE_RE)].map((found) => found[1]).join(' ')
}

function replyFor(message) {
  const config = readConfig()
  const log = readLog()
  // Falha injetada num pedido de agente (não no interpretador): a CLI sai com erro, como uma falha real.
  // A mensagem do 1º turno da sessão traz "request: <texto>" numa linha só; os passos seguintes, "instruction: <texto>" (step_prompt, prompts.rs).
  if (config.fail && !role.startsWith(INTERPRETER_PREFIX) && requestLines(message).includes(config.fail.match)) {
    process.stderr.write(`${config.fail.text}
`)
    process.exit(1)
  }
  if (role.startsWith(VERIFIER_PREFIX)) {
    return verifierReply(config, log)
  }
  return role.startsWith(INTERPRETER_PREFIX)
    ? interpret(message, config, !log.some((entry) => entry.role.startsWith(INTERPRETER_PREFIX)))
    : agentReply(AGENT_ROLE_RE.exec(role)?.[1] ?? "advisor", message, role, config, log)
}

async function answer(message, withInit) {
  const text = replyFor(message)
  const config = readConfig()
  if (config.delayMs) {
    await sleep(config.delayMs)
  }
  appendFileSync(LOG_PATH, `${JSON.stringify({ env: ENV_SEEN, role, message, resume: option('--resume'), live: LIVE_MODE, cwd: process.cwd(), argv: args.filter((item) => item !== message && item !== role), reply: text, mcpServers: mcpServerNames() })}
`)
  const init = withInit ? `${JSON.stringify({ type: 'system', subtype: 'init', session_id: 'fake' })}
` : ''
  process.stdout.write(`${init}${JSON.stringify({ type: 'result', subtype: 'success', is_error: false, result: text, session_id: 'fake' })}
`)
}

// Contrato do modo vivo: uma linha JSON `{type:'user', message:{role, content}}` por mensagem no stdin; cada uma
// recebe a sua linha `result`; o processo termina quando o stdin fecha.
function userText(line) {
  const content = JSON.parse(line).message.content
  return typeof content === 'string' ? content : content.map((block) => block.text ?? '').join('')
}

const sessionFile = (id) => join(SESSIONS_DIR, `${id}.json`)
const stamp = () => Date.now()
const logSession = (entry) => appendFileSync(SESSIONS_LOG_PATH, `${JSON.stringify({ pid: process.pid, t: stamp(), ...entry })}\n`)

// Id único por sessão nova, reservado de forma atômica (flag wx) entre processos concorrentes.
function createSession() {
  mkdirSync(SESSIONS_DIR, { recursive: true })
  for (let number = 1; ; number += 1) {
    const id = `fake-${number}`
    try {
      writeFileSync(sessionFile(id), JSON.stringify({ memory: [] }), { flag: 'wx' })
      return id
    } catch (error) {
      if (error.code !== 'EEXIST') {
        throw error
      }
    }
  }
}

// Como o claude real: --resume com id desconhecido sai com código 1 e mensagem no stderr, sem abrir sessão nova.
// config.resumeFail: 'always' rejeita todo --resume; 'once' só o primeiro.
function openSession() {
  const resume = option('--resume')
  if (resume === null) {
    return createSession()
  }
  const mode = readConfig().resumeFail
  const failures = existsSync(RESUME_FAILURES_PATH) ? Number(readFileSync(RESUME_FAILURES_PATH, 'utf8')) : 0
  const injected = mode === 'always' || (mode === 'once' && failures === 0)
  if (injected || !existsSync(sessionFile(resume))) {
    writeFileSync(RESUME_FAILURES_PATH, String(failures + 1))
    logSession({ ev: 'resume-rejected', resume, injected })
    process.stderr.write(`${RESUME_NOT_FOUND} ${resume}\n`)
    process.exit(1)
  }
  return resume
}

function createLines() {
  const iterator = createInterface({ input: process.stdin })[Symbol.asyncIterator]()
  return async () => {
    for (;;) {
      const { value, done } = await iterator.next()
      if (done) {
        return null
      }
      if (value.trim() !== '') {
        return value
      }
    }
  }
}

const slug = (command) => command.toLowerCase().replace(/[^a-z0-9]+/g, '_')

// Pede permissão pelo protocolo do claude (control_request) e só executa se o app responder `allow`.
async function askPermission(nextLine, command, counter) {
  const requestId = `req-${process.pid}-${counter}`
  process.stdout.write(`${JSON.stringify({ type: 'control_request', request_id: requestId, request: { subtype: 'can_use_tool', tool_name: 'Bash', input: { command } } })}\n`)
  const answerLine = await nextLine()
  const response = answerLine === null ? null : JSON.parse(answerLine).response?.response
  const behavior = response?.behavior ?? 'deny'
  // A message do deny é o que o agente lê: fica registrada para o E2E conferir o motivo que chegou.
  logSession({ ev: 'permission', command, behavior, message: response?.message ?? null })
  return behavior === 'allow'
}

// Comportamentos de sessão: memória própria por session_id (sobrevive a --resume), permissão, arquivo no cwd, atraso e delegação.
// Devolve null quando a mensagem não é um comando de sessão: aí vale o roteiro antigo do fake.
function mcpEndpoint() {
  const path = option('--mcp-config')
  if (path === null) throw new Error('o fake foi aberto sem --mcp-config')
  const server = JSON.parse(readFileSync(path, 'utf8')).mcpServers.vokia
  const token = server.headers.Authorization.slice(BEARER.length)
  appendFileSync(TOKENS_PATH, `${token}\n`)
  return { url: server.url, token }
}

async function rpc(endpoint, token, id, method, params) {
  const response = await fetch(endpoint.url, {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json', authorization: BEARER + token },
    body: JSON.stringify({ jsonrpc: '2.0', id, method, params }),
  })
  const text = await response.text()
  return { status: response.status, body: text === '' ? null : JSON.parse(text) }
}

async function callMcpTool(name, args, wrongToken) {
  const endpoint = mcpEndpoint()
  const token = wrongToken ? WRONG_TOKEN : endpoint.token
  process.stdout.write(`${JSON.stringify(assistantLine(toolUse(`mcp-${name}`, MCP_TOOL_PREFIX + name, args)))}\n`)
  await rpc(endpoint, token, 1, 'initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'fake-claude', version: '0' } })
  const reply = await rpc(endpoint, token, 2, 'tools/call', { name, arguments: args })
  if (reply.status !== 200) {
    process.stdout.write(`${JSON.stringify(userLine({ type: 'tool_result', tool_use_id: `mcp-${name}`, is_error: true, content: `HTTP ${reply.status}` }))}\n`)
    return `Falha de ${name}: HTTP ${reply.status}`
  }
  const result = reply.body.result
  const text = result?.content?.[0]?.text ?? reply.body.error?.message ?? ''
  process.stdout.write(`${JSON.stringify(userLine({ type: 'tool_result', tool_use_id: `mcp-${name}`, is_error: result?.isError === true, content: text }))}\n`)
  return `${result?.isError === true || result === undefined ? 'Erro' : 'Resultado'} de ${name}: ${text}`
}

async function saveToolsList() {
  const endpoint = mcpEndpoint()
  const reply = await rpc(endpoint, endpoint.token, 1, 'tools/list', {})
  writeFileSync(TOOLS_LIST_PATH, JSON.stringify(reply.body.result.tools))
  return `Ferramentas: ${reply.body.result.tools.length}`
}

async function sessionReply(session, message, nextLine, state) {
  const request = (TASK_BLOCK_RE.exec(message)?.[1] ?? INSTRUCTION_RE.exec(message)?.[1] ?? message).replace(USER_REQUEST_PREFIX, '')
  const data = JSON.parse(readFileSync(sessionFile(session), 'utf8'))
  const remember = REMEMBER_RE.exec(request)
  if (remember !== null) {
    data.memory.push(remember[1])
    writeFileSync(sessionFile(session), JSON.stringify(data))
    return `Anotado: ${remember[1]}`
  }
  if (RECALL_RE.test(request)) {
    return `Você disse: ${data.memory.length === 0 ? 'nada' : data.memory.join(', ')}`
  }
  const run = RUN_RE.exec(request)
  if (run !== null) {
    state.permissions += 1
    if (!(await askPermission(nextLine, run[1], state.permissions))) {
      return `Negado: ${run[1]}`
    }
    appendFileSync(join(process.cwd(), `ran-${slug(run[1])}.txt`), 'ran\n')
    return `Executei: ${run[1]}`
  }
  const create = CREATE_RE.exec(request)
  if (create !== null) {
    writeFileSync(join(process.cwd(), create[1]), create[2])
    return `Criei ${create[1]}`
  }
  const work = WORK_RE.exec(request)
  if (work !== null) {
    const seconds = Number(work[1])
    for (const workLine of WORK_LINES) {
      await sleep((seconds * MS_PER_SECOND) / WORK_LINES.length)
      process.stdout.write(`${JSON.stringify(workLine)}\n`)
    }
    return `Trabalhei ${seconds}s`
  }
  // Agente teimoso: depois de uma recusa do app, repete a última resposta de `responda`, até o limite de recusas.
  if (message.includes(REJECTION_MARK) && existsSync(LAST_RESPONSE_PATH)) {
    return readFileSync(LAST_RESPONSE_PATH, 'utf8')
  }
  const tools = TOOLS_RE.exec(request)
  if (tools !== null) {
    const results = []
    for (const [name, args] of JSON.parse(tools[1])) results.push(await callMcpTool(name, args, false))
    return results.join(' | ')
  }
  const tool = TOOL_RE.exec(request)
  if (tool !== null) {
    return callMcpTool(tool[2], JSON.parse(tool[3]), tool[1] !== undefined)
  }
  if (TOOLS_LIST_RE.test(request)) {
    return saveToolsList()
  }
  const respond = RESPOND_RE.exec(request)
  if (respond !== null) {
    const text = respond[1].replaceAll(LITERAL_NEWLINE, '\n')
    writeFileSync(LAST_RESPONSE_PATH, text)
    return text
  }
  const sample = SAMPLE_RE.exec(request)
  if (sample !== null) {
    const sampleLines =
      sample[1] === undefined
        ? readFileSync(SAMPLE_PATH, 'utf8')
            .split('\n')
            .filter(Boolean)
            .map((line) => JSON.parse(line))
            .filter((item) => !SAMPLE_SKIPPED_TYPES.includes(item.type))
        : SECRET_LINES
    for (const sampleLine of sampleLines) {
      await sleep(SAMPLE_GAP_MS)
      process.stdout.write(`${JSON.stringify(sampleLine)}\n`)
    }
    return 'Amostra repetida'
  }
  if (CAPTURE_RE.test(request)) {
    const captured = readFileSync(CAPTURE_PATH, 'utf8')
      .split(LINE_BREAK)
      .filter(Boolean)
      .map((line) => JSON.parse(line))
      .filter((item) => !SAMPLE_SKIPPED_TYPES.includes(item.type))
    for (const capturedLine of captured) {
      await sleep(CAPTURE_GAP_MS)
      process.stdout.write(`${JSON.stringify(capturedLine)}${LINE_BREAK}`)
    }
    return 'Captura repetida'
  }
  const delay = DELAY_RE.exec(request)
  if (delay !== null) {
    await sleep(Number(delay[1]) * MS_PER_SECOND)
    return `Demorei ${delay[1]}s ${delay[2]}`.trim()
  }
  const delegate = DELEGATE_RE.exec(request)
  if (delegate !== null) {
    return `@${delegate[1]}: ${delegate[2]}`
  }
  const answered = ANSWERED_RE.exec(request)
  if (answered !== null) {
    return `${answered[1]} informou: ${answered[2]}`
  }
  return null
}

// A descoberta de modelos não passa papel nem modelo; responder antes de abrir a sessão mantém limpo o registro de sessões.
async function answerDiscovery() {
  const line = await createLines()()
  const request = line === null ? null : JSON.parse(line)
  if (request?.type !== 'control_request' || request.request?.subtype !== 'initialize') return
  const response = { subtype: 'success', request_id: request.request_id, response: { models: DISCOVERY_MODELS } }
  process.stdout.write(`${JSON.stringify({ type: 'control_response', response })}\n`)
}

async function runLive() {
  const session = openSession()
  logSession({ ev: 'spawn', session_id: session, resume: option('--resume'), cwd: process.cwd(), role })
  const nextLine = createLines()
  const state = { permissions: 0 }
  let first = true
  for (let line = await nextLine(); line !== null; line = await nextLine()) {
    const message = userText(line)
    const start = stamp()
    const config = readConfig()
    const special = config.script || config.fail || role.startsWith(INTERPRETER_PREFIX) ? null : await sessionReply(session, message, nextLine, state)
    let text = special ?? replyFor(message)
    // Entrada do roteiro "ferramentas [[nome, args], ...]": a resposta chama o MCP real, como um agente com ferramentas.
    const scriptedTools = special === null && config.script ? TOOLS_RE.exec(text) : null
    if (scriptedTools !== null) {
      const results = []
      for (const [name, toolArgs] of JSON.parse(scriptedTools[1])) results.push(await callMcpTool(name, toolArgs, false))
      text = results.join(' | ')
    }
    if (special === null && config.delayMs) {
      await sleep(config.delayMs)
    }
    appendFileSync(LOG_PATH, `${JSON.stringify({ env: ENV_SEEN, role, message, resume: option('--resume'), live: true, session_id: session, cwd: process.cwd(), argv: args.filter((item) => item !== message && item !== role), reply: text, pid: process.pid, session_id: session, start, end: stamp(), mcpServers: mcpServerNames() })}\n`)
    const init = first ? `${JSON.stringify({ type: 'system', subtype: 'init', session_id: session })}\n` : ''
    const context = config.context
    const usageLine = context ? `${JSON.stringify({ type: 'assistant', message: { model: 'fake-model', content: [{ type: 'text', text }], usage: { input_tokens: context.tokens, cache_read_input_tokens: 0, cache_creation_input_tokens: 0, output_tokens: 10 } }, session_id: session })}\n` : ''
    const modelUsage = context ? { modelUsage: { 'fake-model': { contextWindow: context.window } } } : {}
    process.stdout.write(`${init}${usageLine}${JSON.stringify({ type: 'result', subtype: 'success', is_error: false, result: text, session_id: session, ...modelUsage })}\n`)
    first = false
  }
  logSession({ ev: 'exit', code: 0 })
  process.exit(0)
}

if (LIVE_MODE && !REAL_CLI && option('--append-system-prompt') === null && option('--model') === null && option('--resume') === null) {
  await answerDiscovery()
  process.exit(0)
}

if (LIVE_MODE) {
  if (REAL_CLI) {
    appendFileSync(LOG_PATH, `${JSON.stringify({ env: ENV_SEEN, role, message: '', live: true, cwd: process.cwd(), argv: args.filter((item) => item !== role), reply: null })}\n`)
    // Sessão real: o stdout vai ao app e uma cópia fica em real-stream.jsonl, de onde o E2E lê o usage.
    const child = spawn(REAL_CLI, args, { stdio: ['inherit', 'pipe', 'inherit'] })
    child.stdout.on('data', (chunk) => {
      process.stdout.write(chunk)
      appendFileSync(REAL_STREAM_PATH, chunk)
    })
    process.exit(await new Promise((resolve) => child.on('close', (code) => resolve(code ?? 1))))
  }
  await runLive()
}

const message = option('-p')
if (REAL_CLI) {
  passThrough(message, role)
}
await answer(message, true)
