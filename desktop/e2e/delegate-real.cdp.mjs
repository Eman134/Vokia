// Rodada real do delegate e das tools corrigidas (Claude de verdade, pela assinatura). Uso via delegate-real-rodar.sh: node e2e/delegate-real.cdp.mjs <pre|run|post|report|restore> <fase>
// Prova, com a CLI real chamando o MCP do Vokia dev: delegate pelo id interno do agente, `request` do schema antigo,
// erro de argumento com o campo que faltou e public_id em snake_case no save_item_plan.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-delegate-real'
const FAKE_DIR = join(OUT_DIR, 'fake')
const STREAM_PATH = join(FAKE_DIR, 'real-stream.jsonl')
const SETTLE_MS = 400
const POLL_MS = 500
const TURN_TIMEOUT_MS = 600000
const HELPER_NAME = 'Lyra'
const HELPER_MODEL = 'haiku'
const HELPER_AVATAR = 'e2e-lyra'
const CARD_TITLE = 'Teste real delegate'
const PUBLIC_ID = 'DLG01'
const HELPER_TASK = 'Responda apenas OK'
const LEGACY_TASK = 'Pedido no formato antigo'
const DELEGATE_TOOL = 'mcp__vokia__delegate'
const SAVE_PLAN_TOOL = 'mcp__vokia__save_item_plan'
const PROPOSAL = 'Resumo\n#lote 1|Base|Base pronta|Criar tabela'
const MISSING_TASK_ERROR = 'Argumentos inválidos para delegate (missing field `task`)'
const BRIEF_REFUSAL = 'Informe o campo'
const GREETING_REQUEST = 'Peça a todos os agentes para me dar um oi, utilize o delegate'

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2edelegatereal',
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-delegate-real.md',
  title: 'Delegate e tools corrigidas com o Claude real',
  scriptName: 'delegate-real.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/delegate-real-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, waitForAppMount } = cdp
const TEAM = STORE('team')

// O pedido dita as chamadas literalmente: o que se testa é o caminho CLI → MCP → app, não o julgamento do modelo.
const leaderRequest = (helperId) => `Teste de integração das ferramentas do Vokia. Faça exatamente estas chamadas, em ordem, sem pular nenhuma mesmo que alguma dê erro, e no fim responda só "FIM".
1. ${DELEGATE_TOOL} com {"agent": "${helperId}", "what": "Teste de delegação", "why": "Validar o delegate pelo id", "task": "${HELPER_TASK}", "done": "Respondeu OK", "returns": "Responda só OK"}.
2. ${DELEGATE_TOOL} com {"agent": "Vexa", "request": "${LEGACY_TASK}"} (exatamente esses dois campos; é o formato antigo e o erro é esperado).
3. ${DELEGATE_TOOL} com {"agent": "Vexa"} (só esse campo; o erro é esperado).
4. mcp__vokia__create_card com {"title": "${CARD_TITLE}"}.
5. ${SAVE_PLAN_TOOL} com {"item_id": <id do card criado no passo 4>, "state": "proposto", "proposal": ${JSON.stringify(PROPOSAL)}, "public_id": "${PUBLIC_ID}"}.`

function streamEvents() {
  if (!existsSync(STREAM_PATH)) return []
  return readFileSync(STREAM_PATH, 'utf8')
    .split('\n')
    .filter(Boolean)
    .flatMap((line) => {
      try {
        return [JSON.parse(line)]
      } catch {
        return []
      }
    })
}

const contentOf = (event) => (Array.isArray(event.message?.content) ? event.message.content : [])
const resultText = (block) => (Array.isArray(block.content) ? block.content.map((part) => part.text ?? '').join('') : String(block.content ?? ''))

// Cada chamada de ferramenta com o resultado que o app devolveu, na ordem em que a CLI fez.
function toolCalls(events, name) {
  const results = new Map(
    events
      .filter((event) => event.type === 'user')
      .flatMap((event) => contentOf(event))
      .filter((block) => block.type === 'tool_result')
      .map((block) => [block.tool_use_id, { isError: block.is_error === true, text: resultText(block) }]),
  )
  return events
    .filter((event) => event.type === 'assistant')
    .flatMap((event) => contentOf(event))
    .filter((block) => block.type === 'tool_use' && block.name === name)
    .map((block) => ({ input: block.input, result: results.get(block.id) ?? null }))
}

async function createHelper() {
  const listed = await invoke('list_agents')
  const vexa = listed.ok?.agents.find((profile) => profile.id === 'vexa')
  if (vexa === undefined) throw new Error(`list_agents sem Vexa: ${JSON.stringify(listed)}`)
  const created = await invoke('create_agent', {
    draft: { name: HELPER_NAME, role: vexa.role, avatar: HELPER_AVATAR, cli: 'claude', model: HELPER_MODEL, modelTier: 'basic', command: 'claude' },
  })
  if (created.err !== undefined) throw new Error(`create_agent falhou: ${JSON.stringify(created.err)}`)
  await evaluate(`${STORE('roster')}?.load?.()`)
  return created.ok
}

async function waitTeamIdle() {
  const deadline = Date.now() + TURN_TIMEOUT_MS
  let started = false
  for (;;) {
    const busy = await evaluate(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
    started ||= busy
    if (started && !busy) return
    if (Date.now() > deadline) throw new Error(`o time não voltou ao ocioso em ${TURN_TIMEOUT_MS} ms`)
    await sleep(POLL_MS)
  }
}

const messagesFrom = (agentIds, start) =>
  evaluate(`${TEAM}.feed.slice(${start}).filter((entry) => entry.type === 'message' && ${JSON.stringify(agentIds)}.includes(entry.from)).map((entry) => entry.from)`)

// O pedido do usuário ao Ember, tal como foi feito à mão: a cadeia Ember → líder → membros tem que alcançar todo o time.
async function greetingThroughLeader(project) {
  const orchestration = await invoke('get_orchestration')
  const members = [...new Set((orchestration.ok?.placements ?? []).map((placement) => placement.agentId ?? placement.agent_id))].filter((id) => id !== 'ember' && id !== 'advisor')
  const since = await evaluate(`${TEAM}.feed.length`)
  const offset = streamEvents().length
  const args = JSON.stringify({ text: GREETING_REQUEST, to: 'ember', projectId: project.id })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  const answered = await waitUntil(async () => {
    const from = new Set(await messagesFrom(members, since))
    return members.every((id) => from.has(id)) ? from : null
  }, TURN_TIMEOUT_MS)
  await waitTeamIdle().catch(() => {})
  const replied = [...new Set(await messagesFrom(members, since))]
  const delegates = toolCalls(streamEvents().slice(offset), DELEGATE_TOOL).map((call) => ({ agent: call.input?.agent, result: call.result?.text.split('\n')[0] }))
  writeFileSync(join(OUT_DIR, 'saudacao-delegacoes.json'), JSON.stringify({ members, replied, delegates }, null, 2))
  check('7 o mapa tem membros além do líder para o Ember alcançar', members.length > 1, orchestration.ok?.placements ?? orchestration)
  check('8 pedido ao Ember: todos os membros do time responderam, via líder', answered !== null, { members, replied, delegates })
}

async function run() {
  mkdirSync(FAKE_DIR, { recursive: true })
  const project = await selectBaseProject(evaluate)
  const helper = await createHelper()
  check('0 o agente auxiliar tem id interno diferente do nome', helper.id.toLowerCase() !== HELPER_NAME.toLowerCase(), helper.id)

  const args = JSON.stringify({ text: leaderRequest(helper.id), to: 'axiom', projectId: project.id })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  await waitTeamIdle()
  // A delegação só despacha ao fim do turno do líder: espera o auxiliar rodar e o time sossegar de novo.
  await waitUntil(async () => ((await evaluate(`${TEAM}.feed.some((entry) => entry.type === 'message' && entry.from === ${JSON.stringify(helper.id)})`)) ? true : null), TURN_TIMEOUT_MS)
  await waitTeamIdle()
  await sleep(SETTLE_MS * 2)

  const events = streamEvents()
  const delegates = toolCalls(events, DELEGATE_TOOL)
  const byId = delegates.find((call) => call.input?.agent === helper.id)
  const legacy = delegates.find((call) => call.input?.request === LEGACY_TASK)
  const missing = delegates.find((call) => call.input?.agent === 'Vexa' && call.input.task === undefined && call.input.request === undefined)
  check('1 delegate pelo id interno é aceito pelo app', byId?.result?.isError === false && byId.result.text.startsWith('Delegação registrada.'), byId ?? delegates)
  const helperReply = await evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'message' && entry.from === ${JSON.stringify(helper.id)}).map((entry) => entry.text).at(-1) ?? null`)
  check('2 o agente delegado pelo id rodou de verdade e respondeu', typeof helperReply === 'string' && helperReply.length > 0, helperReply)
  check(
    '3 delegate com `request` (schema antigo) chega ao app como task e cai na validação do brief, não em erro de schema',
    legacy?.result?.isError === true && legacy.result.text.includes(BRIEF_REFUSAL) && !legacy.result.text.startsWith('Argumentos inválidos'),
    legacy ?? delegates,
  )
  check('4 delegate sem task devolve o campo que faltou', missing?.result?.isError === true && missing.result.text.startsWith(MISSING_TASK_ERROR), missing ?? delegates)

  const savePlan = toolCalls(events, SAVE_PLAN_TOOL).at(-1)
  const listed = await invoke('list_backlog', { projectId: project.id })
  const card = listed.ok?.items.find((item) => item.title === CARD_TITLE)
  check('5 save_item_plan com public_id em snake_case responde sem erro', savePlan?.result?.isError === false, savePlan)
  check('6 o public_id enviado em snake_case foi gravado no card', card?.publicId === PUBLIC_ID, card ?? listed)

  await greetingThroughLeader(project)

  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, 'delegate-real-final.png'), Buffer.from(data, 'base64'))
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    return
  }
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check('roteiro terminou sem exceção', false, String(error?.stack ?? error))
  process.exitCode = 1
})
