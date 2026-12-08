import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { selectBaseProject } from './cdp-comum.mjs'
import { STORE, APP_MOUNTED_JS } from './store-acessor.mjs'

const CDP_PORT = process.env.DELEGACAO_CDP_PORT ?? '9223'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const APP_URL_PREFIX = process.env.DELEGACAO_APP_URL ?? 'http://localhost:1421'
const OUT_DIR = 'e2e/evidencias-cache-6r3'
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAKE_LOG = join(FAKE_DIR, 'fake-log.jsonl')
const FAKE_CONFIG = join(FAKE_DIR, 'fake-config.json')
const NOTES_PATH = join(OUT_DIR, 'notas.md')
const ROUND_ONE_REPORT = join(OUT_DIR, 'rodada-1', 'RESULTADO-rodada-1.md')
const ROUND_TWO_REPORT = join(OUT_DIR, 'rodada-2', 'RESULTADO-rodada-2.md')
const ROUND_THREE_REPORT = join(OUT_DIR, 'rodada-3', 'RESULTADO-rodada-3.md')
const ROUND_FOUR_REPORT = join(OUT_DIR, 'rodada-4', 'RESULTADO-rodada-4.md')
const ROUND_FIVE_REPORT = join(OUT_DIR, 'rodada-5', 'RESULTADO-rodada-5.md')
const RESULT_PATH = 'e2e/RESULTADO-cache-6r3.md'
const SCENARIO = process.argv[2]
const SCENARIOS = [
  'dev',
  'contagem',
  'rejeicao',
  'tres-rejeicoes',
  'animais',
  'livre',
  'continuidade',
  'privada',
  'misto',
  'estagnacao',
  'objetivo',
  'delegacao',
  'delegacao-loop',
  'meio',
  'falha-cli',
  'interpretacao',
  'longo',
  'degrada-fresh',
  'real',
  'real-misto',
  'real-animais',
  'real-bhaskara',
  'real-conte-vexa',
  'real-livre',
]
const POLL_MS = 250
const SETTLE_MS = 300
const APP_MOUNT_TIMEOUT_MS = 60000
const FEED_TIMEOUT_MS = 30000
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 900000
const QUIET_MS = SCENARIO?.startsWith('real') ? 4000 : 1500
const FAKE_DELAY_MS = 700
// A contagem sem variável nova para no 5º repasse (regra "variável criada"): a injeção precisa cair antes disso.
const INJECT_AFTER_STEPS = 3
const INPUT_SELECTOR = 'form input[role="combobox"]'
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const STORE_JS = STORE('team')
const KEY_MAP = {
  Enter: { code: 'Enter', vk: 13, text: '\r' },
}

// Oráculo tirado da nota da Etapa 6R-3 (itens 3, 4 e 5): textos literais, sem importar nada do app.
const INTERPRETER_PREFIX = 'Você extrai a definição de uma tarefa'
// Etapa 50A: o elenco vem do registro (2 embutidos + 3 sementes); papéis com a capitalização do registro.
const ROSTER = 'Time desta sessão: Ember (Tech lead), Vexa (Frontend Developer), Kairo (Backend Developer), Sentry (QA Engineer) e Oracle (Researcher).'
const DELEGATION_RULE =
  'Delegue só quando o pedido exigir algo que você não sabe fazer ou quando o usuário pediu outro agente pelo nome; nesse caso termine a resposta com uma linha exatamente assim: @<Nome>: <pedido>. Nunca delegue para confirmar o que você já respondeu, nem uma resposta que você já deu, e nunca escreva uma delegação vazia como "@<Nome>: nenhum pedido adicional". Quando a tarefa estiver concluída, responda sem essa linha.'
const PROMPT_RULES =
  'Para registrar progresso, escreva uma linha `$nome = valor` por variável alterada. Use `@time` ao criar uma variável que o outro agente deve ler e `$nome += item` para listas. Execute a instrução agora: não se apresente nem comente o processo.'
const ALTERNATE_INSTRUCTION = 'É a sua vez. Atualize as variáveis conforme o objetivo.'
const REJECTION_PREFIX = 'Sua resposta anterior foi rejeitada: '
const STALL_MESSAGE = 'A tarefa parou: o estado não avançou em 3 turnos seguidos.'
const PASS_STALL_PREFIX = 'A tarefa parou: '
const PASS_STALL_VEXA_EMBER = 'A tarefa parou: Vexa repassou para Ember 3 vezes sem o estado avançar. Repasses desde o último avanço: Vexa → Ember 3, Ember → Vexa 2.'
const PASS_STALL_EMBER_VEXA = 'A tarefa parou: Ember repassou para Vexa 3 vezes sem o estado avançar. Repasses desde o último avanço: Ember → Vexa 3, Vexa → Ember 2.'
const LOOP_MESSAGE = 'A conversa entre os agentes parou: a mesma mensagem se repetiu em turnos seguidos sem avançar a tarefa.'
const FINISHED_PREFIX = 'Tarefa concluída: '
const CONVERSATION_ITEMS = 6
const NAME = { vexa: 'Vexa', ember: 'Ember', kairo: 'Kairo', sentry: 'Sentry', oracle: 'Oracle' }
const TITLE = { Vexa: 'Frontend Developer', Ember: 'Tech lead', Kairo: 'Backend Developer', Sentry: 'QA Engineer', Oracle: 'Researcher' }
const other = (agent) => (agent === 'vexa' ? 'ember' : 'vexa')
const otherName = (name) => (name === 'Vexa' ? 'Ember' : 'Vexa')
const roleOf = (name) => `Você é ${name}, ${TITLE[name]}. ${ROSTER} Responda o pedido diretamente, em português, em no máximo 3 frases, salvo quando a instrução pedir só um valor. ${DELEGATION_RULE} ${DECISION_RULE} ${PROJECT_RULE}${PROJECT_CONTEXT}`
const DECISION_RULE =
  'Quando precisar de uma decisão do usuário que não seja executar um comando (aprovar algo, escolher entre opções, responder uma pergunta ou revisar um lote), termine a resposta com uma linha exatamente assim: #decisao <tipo>|<título>|<detalhe>|<opção1>;<opção2>. O tipo é aprovacao, escolha, pergunta ou revisao; detalhe e opções podem ficar vazios. Não escreva nada depois dessa linha. Comandos o app já pergunta sozinho.'
const PROJECT_RULE = 'Você trabalha na pasta do projeto: use as ferramentas só dentro dela e nunca fora.'
// Contexto do projeto que o app acrescenta ao papel (projeto base do roteiro, pasta vazia).
const BASE_PROJECT_NAME = 'Projeto de base E2E'
const BASE_PROJECT_FOLDER = join(tmpdir(), 'vokia-e2e-projeto-base')
const PROJECT_CONTEXT = ` Projeto em contexto: "${BASE_PROJECT_NAME}", na pasta ${BASE_PROJECT_FOLDER}. O nome do projeto é só "${BASE_PROJECT_NAME}": mesmo que a pasta, o repositório ou o programa que você roda tenham outro nome, não o use e não proponha renomear nada por causa disso. Quando o usuário falar do projeto, é esse.
A pasta do projeto está vazia.`
const SELF_INTRO_RE = /\b(sou (a|o) (ember|vexa)|aqui é (a|o) (ember|vexa)|tech lead|dev frontend)\b/i

const ANIMALS = {
  Vexa: ['gato', 'cão', 'leão', 'urso', 'lobo', 'raposa', 'zebra', 'girafa', 'macaco', 'elefante', 'tubarão', 'golfinho'],
  Ember: ['pato', 'vaca', 'cobra', 'tigre', 'rato', 'coruja', 'cavalo', 'ovelha', 'porco', 'galinha', 'sapo', 'tartaruga'],
}
const ANIMAL_TURNS = 27
const ANIMAL_REQUEST = 'Para Vexa: fale um animal alternadamente, você e o vexa'
const FAKE_PLAIN_REPLY = 'Oi! Em que posso ajudar?'

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const invokes = []
const checks = []
const timeline = []
let send
let lastFeed = []

// kind 'modelo': comportamento do modelo real; fica registrado e não reprova a execução sozinho.
function check(name, passed, detail = '', kind = 'regra') {
  checks.push({ name, passed: Boolean(passed), detail, kind })
}

const sameJson = (left, right) => JSON.stringify(left) === JSON.stringify(right)

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page' && item.url.startsWith(APP_URL_PREFIX))
  if (!target) {
    throw new Error(`página da Vokia não encontrada no CDP ${CDP_PORT} (${APP_URL_PREFIX})`)
  }
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  return socket
}

function observeIpc(socket) {
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    if (message.method !== 'Fetch.requestPaused') {
      return
    }
    const { requestId, request } = message.params
    if (request.postData) {
      invokes.push({ cmd: new URL(request.url).pathname.slice(1), args: JSON.parse(request.postData) })
    }
    void send('Fetch.continueRequest', { requestId })
  })
}

function createClient(socket) {
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (waiter === undefined) {
      return
    }
    pending.delete(message.id)
    if (message.error) {
      waiter.reject(new Error(message.error.message))
    } else {
      waiter.resolve(message.result)
    }
  })
  return (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  }
  return result.value
}

async function waitForAppMount() {
  const deadline = Date.now() + APP_MOUNT_TIMEOUT_MS
  while (!(await evaluate(APP_MOUNTED_JS))) {
    if (Date.now() > deadline) {
      throw new Error(`app Vue não montou o store team em ${APP_MOUNT_TIMEOUT_MS} ms`)
    }
    await sleep(POLL_MS)
  }
}

async function clickElement(elementJs) {
  const point = await evaluate(`(() => {
    const element = ${elementJs}
    if (element === undefined || element === null) return null
    element.scrollIntoView({ block: 'center' })
    const box = element.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)
  if (point === null) {
    throw new Error(`elemento não encontrado: ${elementJs}`)
  }
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
}

async function press(key) {
  const { code, vk, text, commands } = KEY_MAP[key]
  const common = { key, code, windowsVirtualKeyCode: vk, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text, commands })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

const SNAPSHOT_JS = `(() => {
  const team = ${STORE_JS}
  const input = document.querySelector('${INPUT_SELECTOR}')
  const listButtons = [...document.querySelectorAll('aside button')]
  return {
    feed: team.feed.map((entry) =>
      entry.type === 'message'
        ? { type: 'message', from: entry.from, to: entry.to, text: entry.text }
        : { type: entry.type, text: entry.message ?? entry.text },
    ),
    states: { ...team.states },
    checking: team.checking,
    inputDisabled: input ? input.disabled : null,
    listDisabled: listButtons.some((button) => button.disabled),
  }
})()`

async function snapshot() {
  const snap = await evaluate(SNAPSHOT_JS)
  lastFeed = snap.feed
  return snap
}

function recordTimeline(snap) {
  const last = timeline.at(-1)
  const key = JSON.stringify({ states: snap.states, inputDisabled: snap.inputDisabled, listDisabled: snap.listDisabled, feed: snap.feed.length })
  if (last?.key !== key) {
    timeline.push({ t: Date.now(), key, states: snap.states, inputDisabled: snap.inputDisabled, listDisabled: snap.listDisabled, feedLength: snap.feed.length })
  }
}

async function sendText(text) {
  await clickElement(INPUT_EL)
  await evaluate(`${INPUT_EL}.focus(); ${INPUT_EL}.select()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
  await press('Enter')
}

async function waitFor(predicate, description, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    const snap = await snapshot()
    recordTimeline(snap)
    if (predicate(snap)) {
      return snap
    }
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')

async function waitForEnd(startLength, description) {
  let lastLength = -1
  let quietSince = Date.now()
  return waitFor(
    (snap) => {
      if (snap.feed.length !== lastLength) {
        lastLength = snap.feed.length
        quietSince = Date.now()
      }
      return allIdle(snap) && snap.feed.length > startLength && Date.now() - quietSince >= QUIET_MS
    },
    description,
    REQUEST_TIMEOUT_MS,
  )
}

// Sem o estado da tela, um envio que não chega ao feed é indistinguível de um campo desabilitado, barra offline ou fila presa.
async function withUiState(error) {
  const ui = await evaluate(`(() => { const t = ${STORE_JS}; const i = ${INPUT_EL}; return { value: i?.value, disabled: i?.disabled, active: document.activeElement?.tagName, bar: Boolean(document.querySelector('form')), queue: t.queue.map((q) => q.text), states: { ...t.states }, online: t.online, checking: t.checking, permissions: t.permissions.length } })()`)
  throw new Error(`${error.message} | ui=${JSON.stringify(ui)} | sends=${sendRequests()}`)
}

async function submit(text) {
  const before = (await snapshot()).feed.length
  const sendsBefore = sendRequests()
  await sendText(text)
  try {
    await waitFor((snap) => snap.feed.length > before, 'mensagem do usuário no feed', RESEND_AFTER_MS)
  } catch {
    await press('Enter')
    await waitFor((snap) => snap.feed.length > before, 'mensagem do usuário no feed (após reenviar Enter)', FEED_TIMEOUT_MS).catch(withUiState)
  }
  const end = await waitForEnd(before + 1, `"${text}" até o fim`)
  return { end, feed: end.feed.slice(before), sends: sendRequests() - sendsBefore }
}

const sendRequests = () => invokes.filter((call) => call.cmd === 'send_request').length

const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message')
const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error')
const fromAgents = (feed) => messagesOf(feed).filter((entry) => entry.from !== 'user')
const turnsOf = (feed) => fromAgents(feed).filter((entry) => !entry.text.startsWith(FINISHED_PREFIX))
const finalOf = (feed) => fromAgents(feed).find((entry) => entry.text.startsWith(FINISHED_PREFIX)) ?? null
const toUser = (feed) => messagesOf(feed).filter((entry) => entry.to === 'user' && entry.from !== 'user')

function readFakeLog() {
  if (!existsSync(FAKE_LOG)) {
    return []
  }
  return readFileSync(FAKE_LOG, 'utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line))
}

function resetFake(config = {}) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(FAKE_LOG, '')
  writeFileSync(FAKE_CONFIG, JSON.stringify(config))
}

const isInterpreter = (entry) => entry.role.startsWith(INTERPRETER_PREFIX)
const agentCalls = (log) => log.filter((entry) => !isInterpreter(entry) && !entry.role.startsWith(VERIFIER_PREFIX))
const interpreterCalls = (log) => log.filter(isInterpreter)
const speakerOf = (entry) => /^Você é (Ember|Vexa),/.exec(entry.role)[1]

function variableLine({ name, type, scope = 'compartilhada', readOnly = false, value }) {
  return `- ${name} (${type}, ${scope}${readOnly ? ', somente leitura' : ''}) = ${value}`
}

// variables === null: pedido sem revezamento (só Objetivo, conversa recente e Instrução); lista: tarefa com estado compartilhado.
function promptOf({ objective, variables, instruction, conversation = [], originalRequest = null }) {
  const sections = [`Objetivo: ${objective}`]
  if (originalRequest !== null) {
    sections.push(`Pedido original:
${originalRequest}`)
  }
  if (variables !== null) {
    sections.push(`Variáveis visíveis:\n${variables.length === 0 ? '- nenhuma' : variables.map(variableLine).join('\n')}`)
  }
  if (conversation.length > 0) {
    sections.push(`Conversa recente:\n${conversation.map((item) => `- ${item}`).join('\n')}`)
  }
  sections.push(`Instrução: ${instruction}`)
  if (variables !== null) {
    sections.push(PROMPT_RULES)
  }
  return sections.join('\n')
}

// Modelo da conversa recente (item 2 da nota): últimas 6 linhas dos fluxos, esvaziada por nova_tarefa.
function createConversation() {
  let items = []
  return {
    get items() {
      return [...items]
    },
    start(nova) {
      if (nova) {
        items = []
      }
    },
    finish(lines) {
      items = [...items, ...lines].slice(-CONVERSATION_ITEMS)
    },
  }
}

function expectedCountCalls({ origin, to, objective, request, attempts = {}, conversation = [], steps = to }) {
  const calls = []
  const opened = new Set()
  for (let value = 1; value <= steps; value += 1) {
    const speaker = value % 2 === 1 ? origin : other(origin)
    const base = value === 1 ? `Pedido do usuário: ${request}` : ALTERNATE_INSTRUCTION
    const motive = `a variável contagem vale ${value - 1}; o próximo valor é ${value}`
    for (let attempt = 1; attempt <= (attempts[value] ?? 1); attempt += 1) {
      const instruction = attempt === 1 ? base : `${REJECTION_PREFIX}${motive}. ${base}`
      calls.push({
        speaker: NAME[speaker],
        message: promptOf({
          objective,
          variables: [
            { name: 'contagem', type: 'número', value: value - 1 },
            { name: 'limite', type: 'número', readOnly: true, value: to },
          ],
          instruction,
          conversation: opened.has(speaker) ? [] : conversation,
        }),
      })
      opened.add(speaker)
    }
  }
  return calls
}

function firstMismatch(actual, expected) {
  const index = expected.findIndex((item, position) => !sameJson(item, actual[position]))
  if (index === -1 && actual.length === expected.length) {
    return null
  }
  const at = index === -1 ? expected.length : index
  return { at, actual: actual[at] ?? null, expected: expected[at] ?? null, actualCalls: actual.length, expectedCalls: expected.length }
}

function checkCalls(tag, calls, expected) {
  const actual = calls.map((entry) => ({ speaker: speakerOf(entry), message: entry.message }))
  const mismatch = firstMismatch(actual, expected)
  check(`${tag} chamadas ao CLI exatamente como a nota (agente e prompt do item 3)`, mismatch === null, mismatch ?? { calls: actual.length })
}

function checkCliContract(tag, log) {
  check(`${tag} toda chamada com --resume retoma a sessão do próprio agente (resume = session_id; sessões persistem entre mensagens, 8c)`, log.every((entry) => (entry.resume === null ? !entry.argv.includes('--resume') : entry.resume === entry.session_id && entry.argv.includes('--resume'))), log.filter((entry) => entry.resume !== null).map((entry) => [entry.resume, entry.session_id]))
  check(
    `${tag} papel do agente literal da nota, sem frase de apresentação`,
    agentCalls(log).every((entry) => entry.role === roleOf(speakerOf(entry)) && !/apresente-se/i.test(entry.role)),
  )
}

function checkCount(tag, { feed, end, log, origin, to, request, attempts, conversation }) {
  const turns = turnsOf(feed)
  const final = finalOf(feed)
  check(`${tag} sequência 1 a ${to} em ordem no feed (${turns.length} mensagens de agentes)`, sameJson(turns.map((entry) => entry.text), Array.from({ length: to }, (_, index) => String(index + 1))), turns.map((entry) => entry.text).join(','))
  check(`${tag} falantes alternam a partir de ${NAME[origin]}`, turns.every((entry, index) => entry.from === (index % 2 === 0 ? origin : other(origin))), turns.map((entry) => entry.from).join(','))
  check(
    `${tag} cada número vai ao próximo falante e o último vai ao usuário`,
    turns.every((entry, index) => entry.to === (index === turns.length - 1 ? 'user' : index % 2 === 0 ? other(origin) : origin)),
  )
  check(
    `${tag} mensagem final ao usuário vinda de ${NAME[origin]}`,
    final?.from === origin && final.to === 'user' && final.text === `${FINISHED_PREFIX}contar até ${to} alternadamente.`,
    final?.text ?? null,
  )
  check(`${tag} sem erro no feed e os dois agentes idle`, errorsOf(feed).length === 0 && allIdle(end), { errors: errorsOf(feed).map((entry) => entry.text), states: end.states })
  if (log === null) {
    return
  }
  checkCliContract(tag, log)
  checkCalls(tag, agentCalls(log), expectedCountCalls({ origin, to, objective: `contar até ${to} alternadamente`, request, attempts, conversation }))
}

function checkInterpreterMessage(tag, log, destinatario, request) {
  const first = interpreterCalls(log)[0]
  check(
    `${tag} interpretador recebe o time (uma vez, sem prefixo "Time:"), Destinatário, Variáveis existentes e Pedido`,
    first !== undefined && first.message.startsWith(`${ROSTER} Destinatário: ${destinatario}. Variáveis existentes: `) &&
      first.message.endsWith(`. Pedido: ${request}`) &&
      !first.message.includes('Time: ') &&
      first.message.split(ROSTER).length === 2,
    first?.message ?? null,
  )
}

// Parada pelo par: falantes na ordem das chamadas, textos emitidos (a chamada que para a tarefa não é emitida) e o aviso exato.
function checkPassStop(tag, { feed, end, log }, speakers, texts, error) {
  const calls = agentCalls(log)
  check(`${tag}: ${speakers.length} chamadas com os falantes ${speakers.join(' → ')}`, calls.length === speakers.length && sameJson(calls.map(speakerOf), speakers), calls.map(speakerOf))
  check(`${tag}: feed com ${texts.join(', ')} e o aviso exato do par`, sameJson(turnsOf(feed).map((entry) => entry.text), texts) && sameJson(errorsOf(feed).map((entry) => entry.text), [error]), { texts: turnsOf(feed).map((entry) => entry.text), errors: errorsOf(feed).map((entry) => entry.text) })
  check(`${tag}: os dois agentes ficam idle`, allIdle(end), end.states)
}

async function contagem() {
  const feeds = []
  resetFake()
  const first = await submit('@vexa Quero que você e o vexa contem até 10 alternadamente.')
  const log = readFakeLog()
  checkInterpreterMessage('[1] 1 a 10', log, 'Vexa', '@vexa Quero que você e o vexa contem até 10 alternadamente.')
  check('[1] pedido enviado ao IPC uma vez', first.sends === 1, first.sends)
  checkCount('[1] 1 a 10 (cada número atualiza a variável existente e conta como avanço)', { ...first, log: readFakeLog(), origin: 'vexa', to: 10, request: '@vexa Quero que você e o vexa contem até 10 alternadamente.' })
  feeds.push(...first.feed)
  resetFake()
  // O feed guarda no máximo 500 mensagens: sem limpar, a contagem até 20 desloca o índice de `before` e o fim nunca é detectado.
  await evaluate(`${STORE('feed')}.clearFeed()`)
  const second = await submit('@ember Quero que você e o vexa contem até 20 alternadamente.')
  checkCount('[1] 1 a 20 (tarefa nova começa de cache vazio, par Ember → Vexa)', { ...second, log: readFakeLog(), origin: 'ember', to: 20, request: '@ember Quero que você e o vexa contem até 20 alternadamente.' })
  feeds.push(...second.feed)
  return { feed: feeds }
}

async function rejeicao() {
  resetFake({ faults: { Vexa: { 5: { wrong: 2 }, 9: { wrong: 2 } }, Ember: { 6: { wrong: 1, text: '$contagem = 99' } } } })
  const request = '@vexa Quero que você e o vexa contem até 12 alternadamente.'
  const run = await submit(request)
  checkCount('[6] rejeições no passo 5 (2x), no 6 (1x) e no 9 (2x) não travam a contagem até 12', { ...run, log: readFakeLog(), origin: 'vexa', to: 12, request, attempts: { 5: 3, 6: 2, 9: 3 } })
  return { feed: run.feed }
}

async function tresRejeicoes() {
  resetFake({ faults: { Vexa: { 5: { wrong: 99 } } } })
  const request = '@vexa Quero que você e o vexa contem até 12 alternadamente.'
  const { feed, end } = await submit(request)
  const log = readFakeLog()
  const errors = errorsOf(feed)
  check('[7] três rejeições seguidas encerram com o aviso exato', errors.length === 1 && errors[0].text === STALL_MESSAGE, errors.map((entry) => entry.text))
  check('[7] o feed para no 4; o valor rejeitado e o resto nunca aparecem', sameJson(turnsOf(feed).map((entry) => entry.text), ['1', '2', '3', '4']) && finalOf(feed) === null)
  check('[7] os dois agentes ficam idle', allIdle(end), end.states)
  checkCalls('[7] 4 passos, 3 tentativas no passo 5, nenhum passo 6', agentCalls(log), expectedCountCalls({ origin: 'vexa', to: 12, steps: 5, objective: 'contar até 12 alternadamente', request: '@vexa Quero que você e o vexa contem até 12 alternadamente.', attempts: { 5: 3 } }))
  const next = await submit('@ember oi')
  check('[7] pedido novo depois da parada é atendido', toUser(next.feed).some((entry) => entry.from === 'ember' && entry.text === FAKE_PLAIN_REPLY), toUser(next.feed).map((entry) => entry.text))
  return { feed: [...feed, ...next.feed] }
}

function expectedAnimalCalls(request, turns) {
  const calls = []
  const listed = []
  const used = { Vexa: 0, Ember: 0 }
  for (let turn = 0; turn < turns; turn += 1) {
    const speaker = turn % 2 === 0 ? 'Vexa' : 'Ember'
    calls.push({
      speaker,
      message: promptOf({
        objective: 'alternar animais',
        variables: [{ name: 'animais', type: 'lista', value: listed.join(', ') }],
        instruction: turn === 0 ? `Pedido do usuário: ${request}` : ALTERNATE_INSTRUCTION,
      }),
    })
    listed.push(ANIMALS[speaker][Math.min(used[speaker], ANIMALS[speaker].length - 1)])
    used[speaker] += 1
  }
  return { calls, listed }
}

async function animais() {
  resetFake({ animals: ANIMALS })
  const run = await submit(ANIMAL_REQUEST)
  const log = readFakeLog()
  const { calls, listed } = expectedAnimalCalls(ANIMAL_REQUEST, ANIMAL_TURNS)
  const turns = turnsOf(run.feed)
  const speakers = Array.from({ length: ANIMAL_TURNS }, (_, index) => (index % 2 === 0 ? 'Vexa' : 'Ember'))
  // A lista cresce a cada turno (o par nunca estagna); a tarefa só para quando o CLI falso esgota os animais e Vexa repete a mesma mensagem 3 vezes.
  checkPassStop('[3] "animais" já existe: cada animal atualiza a lista e conta como avanço até o guarda de repetição', { ...run, log }, speakers, listed, LOOP_MESSAGE)
  check('[3] os turnos saem de Vexa e Ember na ordem certa', sameJson(turns.map((entry) => `${entry.from}:${entry.text}`), listed.map((animal, index) => `${speakers[index].toLowerCase()}:${animal}`)), turns.map((entry) => `${entry.from}:${entry.text}`))
  checkCliContract('[3]', log)
  checkCalls('[3] a lista animais cresce a cada turno aceito', agentCalls(log), calls)
  checkInterpreterMessage('[3]', log, 'Vexa', ANIMAL_REQUEST)
  check('[3] linhas $ não vazam para o feed', run.feed.every((entry) => entry.type !== 'message' || !entry.text.includes('$')))
  return { feed: run.feed }
}

async function livre() {
  resetFake()
  const conversation = createConversation()
  const feed = []
  const log = () => readFakeLog()
  const flows = [
    { request: 'oi vexa', agent: 'Vexa', nova: true, reply: FAKE_PLAIN_REPLY },
    { request: 'asad', agent: 'Ember', nova: false, reply: 'Não entendi "asad". Pode me dizer o que você precisa?' },
    { request: 'quanto é 1+1?', agent: 'Ember', nova: true, reply: '1 + 1 = 2.' },
  ]
  for (const flow of flows) {
    const before = agentCalls(log()).length
    conversation.start(flow.nova)
    const expectedConversation = conversation.items
    const run = await submit(flow.request)
    feed.push(...run.feed)
    const calls = agentCalls(log()).slice(before)
    const tag = `[2] "${flow.request}"`
    check(`${tag} uma resposta de ${flow.agent} ao usuário, com o texto do agente`, sameJson(toUser(run.feed).map((entry) => `${entry.from}:${entry.text}`), [`${flow.agent.toLowerCase()}:${flow.reply}`]), toUser(run.feed).map((entry) => entry.text))
    check(`${tag} a resposta não é só apresentação`, !SELF_INTRO_RE.test(flow.reply) && toUser(run.feed)[0].text === flow.reply)
    checkCalls(tag, calls, [
      {
        speaker: flow.agent,
        message: promptOf({ objective: flow.nova && flow.request.includes('1+1') ? 'responder 1+1' : 'conversar', variables: null, conversation: expectedConversation, instruction: `Pedido do usuário: ${flow.request}` }),
      },
    ])
    conversation.finish([`Usuário: ${flow.request}`, `${flow.agent}: ${flow.reply}`])
    check(`${tag} sem erro e os dois idle`, errorsOf(run.feed).length === 0 && allIdle(run.end), run.end.states)
  }
  checkCliContract('[2][4]', log())
  check('[2] "1+1" contém 2 na resposta', toUser(feed).at(-1).text.includes('2'))
  return { feed }
}

// Fluxo de desenvolvimento: cada passo cria uma chave que a tarefa não tinha, então o contador zera e a tarefa não para por falta de avanço.
const DEV_STEPS = ['$plano = escopo definido', '$revisao = aprovada', '$arquivo = app.ts', '$teste = passou', '$entrega = 1']
async function dev() {
  resetFake({
    interpreter: [{ match: 'caso fluxo-dev:', reply: { nova_tarefa: true, objetivo: 'entregar feature', participantes: ['Vexa', 'Ember'], alternar: true, variaveis: [{ nome: 'entrega', tipo: 'numero', valor: 0, regra: 'livre' }], parada: { variavel: 'entrega', alcanca: 1 } } }],
    script: DEV_STEPS.map((step) => `Passo {n}.\n${step}`),
  })
  const { feed, end } = await submit('@vexa caso fluxo-dev: entregar a feature')
  const calls = agentCalls(readFakeLog())
  check(`[dev] ${DEV_STEPS.length} passos de desenvolvimento com variável nova em cada um, sem parada por falta de avanço`, calls.length === DEV_STEPS.length, calls.length)
  check('[dev] nenhum aviso de parada no feed', errorsOf(feed).length === 0, errorsOf(feed).map((entry) => entry.text))
  check('[dev] os passos alternam Vexa e Ember a partir de Vexa', sameJson(calls.map(speakerOf), ['Vexa', 'Ember', 'Vexa', 'Ember', 'Vexa']), calls.map(speakerOf))
  check('[dev] os dois agentes ficam idle', allIdle(end), end.states)
  return { feed }
}

async function continuidade() {
  resetFake()
  const feed = []
  const first = await submit('quanto é 1+1?')
  feed.push(...first.feed)
  const second = await submit('e agora?')
  feed.push(...second.feed)
  const log = readFakeLog()
  const call = agentCalls(log)[1]
  const expectedConversation = ['Usuário: quanto é 1+1?', 'Ember: 1 + 1 = 2.']
  check('[10] "e agora?" enxerga conversa com a troca anterior (com ou sem sessão retomada)', call !== undefined && call.message.includes(`Conversa recente:\n${expectedConversation.map((item) => `- ${item}`).join('\n')}\nInstrução:`) && (call.resume === null || call.resume === call.session_id), call?.message ?? null)
  check('[10] a resposta ao usuário usa a conversa', toUser(second.feed)[0]?.text === `Seguindo a conversa: ${expectedConversation.join(', ')}`, toUser(second.feed).map((entry) => entry.text))
  const third = await submit('quanto é 3+4?')
  feed.push(...third.feed)
  const fresh = agentCalls(readFakeLog())[2]
  check('[10] pedido nova_tarefa começa com cache vazio (conversa anterior descartada)', fresh !== undefined && !fresh.message.includes('Conversa recente:') && !fresh.message.includes('1 + 1'), fresh?.message ?? null)
  const fourth = await submit('e agora?')
  feed.push(...fourth.feed)
  const last = agentCalls(readFakeLog())[3]
  check('[10] depois da tarefa nova, "e agora?" vê só a troca nova', last !== undefined && last.message.includes('Usuário: quanto é 3+4?') && !last.message.includes('quanto é 1+1?'), last?.message ?? null)
  return { feed }
}

const PRIVATE_DEFINITION = {
  nova_tarefa: true,
  objetivo: 'contar até 6 com variável privada',
  participantes: ['Vexa', 'Ember'],
  alternar: true,
  variaveis: [
    { nome: 'contagem', tipo: 'numero', valor: 0, regra: 'mais_um' },
    { nome: 'limite', tipo: 'numero', valor: 6, regra: 'so_leitura' },
  ],
  parada: { variavel: 'contagem', alcanca: 'limite' },
}

async function privada() {
  resetFake({
    interpreter: [{ match: 'segredo', reply: PRIVATE_DEFINITION }],
    script: ['1\n$contagem = 1\n$segredo = 42', '$segredo = 7', null, '3\n$contagem = 3\n$segredo @time'],
  })
  const { feed, end } = await submit('@vexa teste de segredo entre agentes')
  const calls = agentCalls(readFakeLog())
  const speakers = calls.map(speakerOf)
  check('[5] ordem das chamadas: Vexa, Ember (rejeitada), Ember (reenvio), Vexa, Ember, Vexa, Ember', sameJson(speakers, ['Vexa', 'Ember', 'Ember', 'Vexa', 'Ember', 'Vexa', 'Ember']), speakers)
  const [vexa1, ember1, ember2, vexa2, ember3] = calls
  check('[5] Vexa vê a própria privada no passo seguinte', vexa2?.message.includes('- segredo (número, privada) = 42'), vexa2?.message ?? null)
  check('[5] a privada do Vexa não aparece no prompt da Ember (nem o valor 42)', [ember1, ember2].every((call) => call && !call.message.includes('- segredo') && !call.message.includes('42')), ember1?.message ?? null)
  check(
    '[5] Ember tentou alterar a privada: rejeitada com o motivo e o estado correto devolvido a ela',
    ember2?.message.includes(`Instrução: ${REJECTION_PREFIX}a variável segredo é privada de Vexa. ${ALTERNATE_INSTRUCTION}\n`) && ember2.message.includes('- contagem (número, compartilhada) = 1'),
    ember2?.message ?? null,
  )
  check('[5] depois de $segredo @time a Ember passa a ver a variável', ember3?.message.includes('- segredo (número, compartilhada) = 42'), ember3?.message ?? null)
  check('[5] o primeiro prompt de Vexa traz o pedido e não traz a privada ainda', vexa1?.message.includes('Instrução: Pedido do usuário: @vexa teste de segredo entre agentes') && !vexa1.message.includes('segredo ('))
  const turns = turnsOf(feed)
  check('[6] feed: 1 a 6 em ordem, sem o valor rejeitado e sem linhas $', sameJson(turns.map((entry) => entry.text), ['1', '2', '3', '4', '5', '6']) && feed.every((entry) => entry.type !== 'message' || !entry.text.includes('$')), turns.map((entry) => entry.text))
  check('[5] termina pelo objetivo e os dois ficam idle', finalOf(feed)?.text === `${FINISHED_PREFIX}contar até 6 com variável privada.` && allIdle(end), finalOf(feed)?.text ?? null)
  return { feed }
}

const MIXED_REPLY = '1\n$contagem = 1\n$quebrada ='

// Tudo ou nada: a atualização válida da resposta mista não entra no cache, e o texto visível vai ao feed.
function checkMixed(tag, { feed, end, calls }) {
  const resend = calls[1]
  check(`${tag} resposta mista é rejeitada por inteiro e reenviada a quem errou, com o motivo`, speakerOf(calls[0]) === 'Vexa' && speakerOf(resend) === 'Vexa' && resend.message.includes(`${REJECTION_PREFIX}valor vazio.`), resend?.message ?? null)
  check(`${tag} o reenvio mostra contagem = 0 (a parte válida não foi aplicada)`, resend !== undefined && resend.message.includes('- contagem (número, compartilhada) = 0\n'), /- contagem \(número, compartilhada\) = (\d+)/.exec(resend?.message ?? '')?.[1] ?? null)
  const turns = turnsOf(feed)
  check(
    `${tag} feed: o texto visível rejeitado ("1") aparece uma vez, depois a contagem segue sem deslocar a alternância`,
    sameJson(turns.map((entry) => `${entry.from}:${entry.text}`), ['vexa:1', 'vexa:1', 'ember:2', 'vexa:3', 'ember:4', 'vexa:5']),
    turns.map((entry) => `${entry.from}:${entry.text}`),
  )
  check(`${tag} o texto rejeitado vai ao próximo falante e o último número vai ao usuário`, sameJson(turns.map((entry) => entry.to), ['ember', 'ember', 'vexa', 'ember', 'vexa', 'user']), turns.map((entry) => entry.to))
  check(`${tag} linhas $ nunca vazam para o feed`, feed.every((entry) => entry.type !== 'message' || !entry.text.includes('$')))
  check(`${tag} a tarefa termina pelo objetivo com os dois idle`, finalOf(feed) !== null && errorsOf(feed).length === 0 && allIdle(end), end.states)
}

async function misto() {
  resetFake({ script: [MIXED_REPLY] })
  const { feed, end } = await submit('@vexa Quero que você e o vexa contem até 5 alternadamente.')
  const calls = agentCalls(readFakeLog())
  checkMixed('[6]', { feed, end, calls })
  return { feed, observations: [`Resposta mista com o CLI falso: feed ${turnsOf(feed).map((entry) => `${entry.from}:${entry.text}`).join(', ')}; reenvio com contagem = ${/- contagem \(número, compartilhada\) = (\d+)/.exec(calls[1]?.message ?? '')?.[1] ?? '?'}.`] }
}

// Prova de utilidade sem tocar a produção: as mesmas asserções contra a execução da rodada 1 (comportamento antigo) precisam falhar.
function provaMisto() {
  const old = JSON.parse(readFileSync(join(OUT_DIR, 'rodada-1', 'misto-run1.json'), 'utf8'))
  const calls = old.log.filter((entry) => !isInterpreter(entry))
  const end = { states: { ember: 'idle', vexa: 'idle' } }
  checkMixed('[prova]', { feed: old.feed, end, calls })
  for (const item of checks) {
    console.log(`${item.passed ? 'PASSOU' : 'FALHOU'} | prova-misto (rodada 1) | ${item.name} | ${JSON.stringify(item.detail)}`)
  }
  console.log(`PROVA | ${checks.filter((item) => !item.passed).length} de ${checks.length} asserções falham contra o comportamento antigo`)
}

async function estagnacao() {
  resetFake({
    script: ['Hmm {n}', 'Hmm {n}', 'Hmm {n}', 'Hmm {n}', 'Hmm {n}'],
  })
  const { feed, end } = await submit(ANIMAL_REQUEST)
  const calls = agentCalls(readFakeLog())
  check('[7][8] turnos sem criar nem alterar variável: o par Vexa → Ember chega a 3 na 5ª chamada', calls.length === 5, calls.length)
  check(
    '[7][8] feed: 4 mensagens (a 5ª, que dispara a parada, não é emitida) e o aviso do par Vexa → Ember',
    sameJson(turnsOf(feed).map((entry) => entry.text), ['Hmm 1', 'Hmm 2', 'Hmm 3', 'Hmm 4']) && sameJson(errorsOf(feed).map((entry) => entry.text), [PASS_STALL_VEXA_EMBER]),
    { turns: turnsOf(feed).map((entry) => entry.text), errors: errorsOf(feed).map((entry) => entry.text) },
  )
  check('[7] os dois agentes ficam idle', allIdle(end), end.states)
  const next = await submit('@ember oi')
  check('[7] pedido novo depois da estagnação é atendido', toUser(next.feed).some((entry) => entry.text === FAKE_PLAIN_REPLY), toUser(next.feed).map((entry) => entry.text))
  return { feed: [...feed, ...next.feed] }
}

const VERIFIER_PREFIX = 'Você verifica se um objetivo foi atingido'
const GOAL_CHECK_LIMIT = 4
const CHECK_LIMIT_REASON = 'limite de verificações atingido'
const isVerifier = (entry) => entry.role.startsWith(VERIFIER_PREFIX)
const verifierCalls = (log) => log.filter(isVerifier)
const noticesOf = (feed) => feed.filter((entry) => entry.type === 'notice').map((entry) => entry.text)
const goalDefinition = (match, definition) => ({ interpreter: [{ match, reply: { nova_tarefa: true, parada: null, ...definition } }] })

function checkEnd(tag, { feed, end }, { agentCount, verifierCount }, log) {
  check(`${tag} ${agentCount} chamadas de agente e ${verifierCount} do verificador`, agentCalls(log).length === agentCount && verifierCalls(log).length === verifierCount, { agents: agentCalls(log).length, verifiers: verifierCalls(log).length })
  check(`${tag} os agentes ficam idle`, allIdle(end), end.states)
  return { errors: errorsOf(feed).map((entry) => entry.text), notices: noticesOf(feed) }
}

async function objetivo() {
  const feeds = []

  // ATINGIDO: o verificador confirma e o fluxo para
  resetFake({
    ...goalDefinition('relatório', { objetivo: 'montar o relatório', participantes: ['Vexa'], alternar: false, variaveis: [], criterio: 'o relatório aparece na conversa', verificar: true }),
    script: ['Relatório montado.'],
    verifier: ['ATINGIDO\nMotivo: o relatório apareceu'],
  })
  const achieved = await submit('@vexa monte o relatório e me avise')
  let log = readFakeLog()
  let seen = checkEnd('[10] ATINGIDO', achieved, { agentCount: 1, verifierCount: 1 }, log)
  check('[10] ATINGIDO: sem erro, aviso do verificador e mensagem final de objetivo atingido ao usuário', seen.errors.length === 0 && seen.notices.includes('Verificador: ATINGIDO. o relatório apareceu') && toUser(achieved.feed).some((entry) => entry.from === 'vexa' && entry.text === 'Objetivo atingido: montar o relatório. o relatório apareceu'), { notices: seen.notices, toUser: toUser(achieved.feed).map((entry) => entry.text) })
  const verifierMessage = verifierCalls(log)[0]?.message ?? ''
  check('[10] ATINGIDO: o verificador recebe objetivo, critério e a conversa', verifierMessage.includes('Objetivo: montar o relatório') && verifierMessage.includes('Critério: o relatório aparece na conversa') && verifierMessage.includes('Relatório montado.'), verifierMessage)
  feeds.push(...achieved.feed)

  // INCOMPLETO: o verificador diz que falta e o fluxo continua com a instrução dele
  resetFake({
    ...goalDefinition('relatório', { objetivo: 'montar o relatório', participantes: ['Vexa'], alternar: false, variaveis: [], criterio: 'o relatório tem título', verificar: true }),
    script: ['Rascunho feito.', 'Título adicionado.'],
    verifier: ['INCOMPLETO\nMotivo: falta o título\nProximo: adicione o título', 'ATINGIDO\nMotivo: título presente'],
  })
  const incomplete = await submit('@vexa monte o relatório e me avise')
  log = readFakeLog()
  seen = checkEnd('[10] INCOMPLETO', incomplete, { agentCount: 2, verifierCount: 2 }, log)
  const continuation = 'O verificador disse que o objetivo ainda não foi atingido: falta o título. Próximo passo: adicione o título. Continue o pedido original.'
  check('[10] INCOMPLETO: a 2ª chamada de agente recebe a instrução de continuação do verificador', agentCalls(log)[1]?.message.includes(`Instrução: ${continuation}`), agentCalls(log)[1]?.message)
  check('[10] INCOMPLETO: avisos INCOMPLETO e depois ATINGIDO, sem erro, e a tarefa termina atingida', seen.errors.length === 0 && sameJson(seen.notices.filter((text) => text.startsWith('Verificador:')), ['Verificador: INCOMPLETO. falta o título', 'Verificador: ATINGIDO. título presente']) && toUser(incomplete.feed).some((entry) => entry.text === 'Objetivo atingido: montar o relatório. título presente'), { notices: seen.notices, errors: seen.errors })
  feeds.push(...incomplete.feed)

  // SEM AVANÇO: 3 turnos sem criar nem alterar variável, só com variáveis declaradas
  resetFake({
    ...goalDefinition('sem mexer', { objetivo: 'mexer no estado', participantes: ['Vexa', 'Ember'], alternar: true, variaveis: [{ nome: 'estado', tipo: 'texto', valor: 'x', regra: 'livre' }], criterio: 'o estado muda' }),
    script: ['Hmm {n}', 'Hmm {n}', 'Hmm {n}', 'Hmm {n}'],
    verifier: ['SEM_AVANCO\nMotivo: nada mudou'],
  })
  const idle = await submit('@vexa sem mexer no estado, alternem')
  log = readFakeLog()
  seen = checkEnd('[10] SEM AVANÇO', idle, { agentCount: 3, verifierCount: 1 }, log)
  check('[10] SEM AVANÇO: para no 3º turno sem avanço com o aviso exato e o motivo do verificador', sameJson(seen.errors, ['A tarefa parou: sem avanço desde o passo 0, par Vexa → Ember. Verificador: nada mudou.']) && seen.notices.includes('Verificador: SEM AVANÇO. nada mudou'), seen)
  feeds.push(...idle.feed)

  // REPETIÇÃO (contador por par) e fluxo sem variável não para por contagem de turnos parados
  resetFake({
    ...goalDefinition('sem variavel', { objetivo: 'conversar entre si', participantes: ['Vexa', 'Ember'], alternar: true, variaveis: [] }),
    script: ['Hmm {n}', 'Hmm {n}', 'Hmm {n}', 'Hmm {n}', 'Hmm {n}'],
    verifier: ['SEM_AVANCO\nMotivo: só repassam'],
  })
  const repeating = await submit('@vexa sem variavel, alternem')
  log = readFakeLog()
  seen = checkEnd('[10] REPETIÇÃO', repeating, { agentCount: 5, verifierCount: 1 }, log)
  check('[10] REPETIÇÃO: sem variáveis o 3º turno parado não para; o par Vexa → Ember chega a 3 só na 5ª chamada, com o motivo do verificador', sameJson(seen.errors, [`${PASS_STALL_VEXA_EMBER} Verificador: só repassam.`]) && seen.notices.includes('Verificador: REPETIÇÃO. só repassam'), seen)
  feeds.push(...repeating.feed)

  // limite de 4 checagens, com verificar=false (o limite mecânico vale mesmo sem verificar)
  resetFake({
    ...goalDefinition('travado', { objetivo: 'mexer no estado', participantes: ['Vexa', 'Ember'], alternar: true, variaveis: [{ nome: 'estado', tipo: 'texto', valor: 'x', regra: 'livre' }], criterio: 'o estado muda', verificar: false }),
    script: Array.from({ length: 5 * 3 }, () => 'Hmm {n}'),
    verifier: ['INCOMPLETO\nMotivo: ainda parado\nProximo: mexa no estado'],
  })
  const limited = await submit('@vexa travado, alternem')
  log = readFakeLog()
  seen = checkEnd('[10] limite de 4 checagens (verificar=false)', limited, { agentCount: 5 * 3, verifierCount: GOAL_CHECK_LIMIT }, log)
  check('[10] limite de 4 checagens: na 5ª paralisação não consulta o verificador e para com o motivo do limite', sameJson(seen.errors, [`A tarefa parou: sem avanço desde o passo 0, par Vexa → Ember. Verificador: ${CHECK_LIMIT_REASON}.`]) && seen.notices.filter((text) => text === 'Verificador: INCOMPLETO. ainda parado').length === GOAL_CHECK_LIMIT, seen)
  feeds.push(...limited.feed)

  // limite de 4 checagens também com verificar=true no fim da cadeia
  resetFake({
    ...goalDefinition('nunca acaba', { objetivo: 'terminar o relatório', participantes: ['Vexa'], alternar: false, variaveis: [], criterio: 'o relatório está pronto', verificar: true }),
    script: Array.from({ length: GOAL_CHECK_LIMIT + 1 }, () => 'Ainda trabalhando {n}'),
    verifier: ['INCOMPLETO\nMotivo: não está pronto\nProximo: continue'],
  })
  const never = await submit('@vexa nunca acaba')
  log = readFakeLog()
  seen = checkEnd('[10] limite de 4 checagens (verificar=true)', never, { agentCount: GOAL_CHECK_LIMIT + 1, verifierCount: GOAL_CHECK_LIMIT }, log)
  check('[10] limite de 4 checagens (verificar=true): a 5ª volta ao fim da cadeia para sem o verificador, com o motivo do limite', seen.errors.length === 1 && seen.errors[0].startsWith('A tarefa parou: o verificador não viu avanço rumo a "terminar o relatório". Motivo: limite de verificações atingido. Verificações: 4.'), seen)
  feeds.push(...never.feed)

  // fluxo sem variável e sem verificar: nenhuma consulta ao verificador
  resetFake()
  const plain = await submit('@ember oi')
  log = readFakeLog()
  check('[10] fluxo sem variável e sem verificar: responde e nunca consulta o verificador', verifierCalls(log).length === 0 && errorsOf(plain.feed).length === 0 && toUser(plain.feed).some((entry) => entry.text === FAKE_PLAIN_REPLY), { verifiers: verifierCalls(log).length, toUser: toUser(plain.feed).map((entry) => entry.text) })
  feeds.push(...plain.feed)
  return { feed: feeds }
}

async function delegacao() {
  resetFake({ delayMs: FAKE_DELAY_MS, script: ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.'] })
  const { feed, end } = await submit('@ember peça ao vexa um resumo')
  const calls = agentCalls(readFakeLog())
  check(
    'delegação: feed Ember→Vexa (texto e pedido), Vexa→Ember (resposta), Ember→usuário',
    sameJson(messagesOf(feed).slice(1).map((entry) => `${entry.from}>${entry.to}:${entry.text}`), ['ember>vexa:Vou pedir ao Vexa.', 'ember>vexa:Resuma o trabalho em uma frase.', 'vexa>ember:Feito: tudo pronto.', 'ember>user:Vexa terminou: tudo pronto.']),
    messagesOf(feed).map((entry) => entry.text),
  )
  const request = '@ember peça ao vexa um resumo'
  checkCalls('delegação', calls, [
    { speaker: 'Ember', message: promptOf({ objective: 'conversar', variables: null, instruction: `Pedido do usuário: ${request}` }) },
    { speaker: 'Vexa', message: promptOf({ objective: 'conversar', variables: null, instruction: 'Resuma o trabalho em uma frase.' }) },
    { speaker: 'Ember', message: promptOf({ objective: 'conversar', variables: null, instruction: 'Vexa respondeu: Feito: tudo pronto.' }) },
  ])
  check('delegação: linha "@Vexa:" não vaza para o feed e a Ember aparece em "waiting"', feed.every((entry) => entry.type !== 'message' || !entry.text.includes('@Vexa:')) && timeline.some((point) => point.states.ember === 'waiting'))
  check('delegação: os dois agentes ficam idle', allIdle(end), end.states)
  return { feed }
}

async function delegacaoLoop() {
  resetFake({ script: ['Passo {n}.\n@Vexa: pedido {n}', 'Passo {n}.\n@Ember: pedido {n}', 'Passo {n}.\n@Vexa: pedido {n}', 'Passo {n}.\n@Ember: pedido {n}', 'Passo {n}.\n@Vexa: pedido {n}'] })
  const { feed, end } = await submit('@ember peça ao vexa algo sem fim')
  const calls = agentCalls(readFakeLog())
  check('[7] delegação A→B→A sem atualização para na 5ª chamada (o par Ember → Vexa chega a 3) com o aviso do par', calls.length === 5 && sameJson(errorsOf(feed).map((entry) => entry.text), [PASS_STALL_EMBER_VEXA]), { calls: calls.length, errors: errorsOf(feed).map((entry) => entry.text) })
  check('[7] os dois agentes ficam idle', allIdle(end), end.states)
  return { feed }
}

async function meio() {
  resetFake({ delayMs: FAKE_DELAY_MS })
  const request = 'Quero que você e o vexa contem até 12 alternadamente.'
  const before = (await snapshot()).feed.length
  await sendText(`@vexa ${request}`)
  await waitFor((snap) => snap.feed.length > before, 'mensagem do usuário no feed', FEED_TIMEOUT_MS).catch(withUiState)
  await waitFor((snap) => turnsOf(snap.feed.slice(before)).length >= INJECT_AFTER_STEPS, 'contagem chega ao passo de injeção', REQUEST_TIMEOUT_MS)
  const isMiddle = (entry) => entry.type === 'message' && entry.from === 'user' && entry.text === 'oi'
  const middleBefore = (await snapshot()).feed.filter(isMiddle).length
  await sendText('oi')
  const queuedTexts = () => evaluate(`${STORE_JS}.queue.map((item) => item.text)`)
  const queueDeadline = Date.now() + FEED_TIMEOUT_MS
  while (!(await queuedTexts()).includes('oi') && Date.now() < queueDeadline) {
    await sleep(POLL_MS)
  }
  const inQueue = (await queuedTexts()).includes('oi')
  const queued = await snapshot()
  check('[9] mensagem do meio fica na fila enquanto a contagem está ativa (campo de pedido da Etapa 13): ainda não está no feed e a contagem não terminou', inQueue && queued.feed.filter(isMiddle).length === middleBefore && finalOf(queued.feed.slice(before)) === null, queued.feed.slice(before).length)
  const end = await waitForEnd(before + 1, 'contagem e resposta enfileirada até o fim')
  const feed = end.feed.slice(before)
  const log = readFakeLog()
  const countCalls = agentCalls(log).slice(0, 12)
  checkCount('[9]', { feed: feed.filter((entry) => !(entry.from === 'ember' && entry.text === FAKE_PLAIN_REPLY)), end, log: null, origin: 'vexa', to: 12 })
  checkCalls('[9] o cache da contagem não é alterado pela mensagem do meio', countCalls, expectedCountCalls({ origin: 'vexa', to: 12, objective: 'contar até 12 alternadamente', request: `@vexa ${request}`, conversation: [] }))
  const finalIndex = feed.findIndex((entry) => entry.text.startsWith(FINISHED_PREFIX))
  const replyIndex = feed.findIndex((entry) => entry.from === 'ember' && entry.to === 'user' && entry.text === FAKE_PLAIN_REPLY)
  check('[9] resposta a "oi" só vem depois do fim da contagem', finalIndex !== -1 && replyIndex > finalIndex, { finalIndex, replyIndex })
  check('[9] mensagem do meio aparece uma vez no feed', messagesOf(feed).filter((entry) => entry.from === 'user' && entry.text === 'oi').length === 1)
  const lastCount = log.findLastIndex((entry) => !isInterpreter(entry) && entry.message.startsWith('Objetivo: contar até 12'))
  const ohInterpreter = log.findIndex((entry) => isInterpreter(entry) && entry.message.endsWith('Pedido: oi'))
  check('[9] "oi" só é interpretado depois do último passo da contagem', ohInterpreter > lastCount, { lastCount, ohInterpreter })
  const ohCall = agentCalls(log).at(-1)
  check('[9] "oi" enxerga a conversa da contagem (nova_tarefa=false) e nenhuma chamada da contagem enxerga "oi"', ohCall.message.includes(FINISHED_PREFIX) && countCalls.every((entry) => !entry.message.includes('Usuário: oi')))
  return { feed }
}

async function falhaCli() {
  resetFake({ fail: { match: 'falhar', text: 'erro simulado do CLI' }, delayMs: 1500 })
  const before = (await snapshot()).feed.length
  await sendText('@ember falhar agora')
  await waitFor((snap) => snap.feed.length > before, 'primeira mensagem no feed', FEED_TIMEOUT_MS)
  await sendText('@vexa oi')
  const end = await waitFor((snap) => allIdle(snap) && toUser(snap.feed.slice(before)).some((entry) => entry.text === FAKE_PLAIN_REPLY) && errorsOf(snap.feed.slice(before)).length > 0, 'erro e resposta seguinte', REQUEST_TIMEOUT_MS)
  await sleep(QUIET_MS)
  const feed = (await snapshot()).feed.slice(before)
  const errors = errorsOf(feed)
  check('erro do agente: um erro no feed com o código e a mensagem do CLI', errors.length === 1 && errors[0].text.includes('A sessão da CLI claude foi encerrada: erro simulado do CLI') && errors[0].text.includes('código 1'), errors.map((entry) => entry.text))
  const errorIndex = feed.findIndex((entry) => entry.type === 'error')
  const replyIndex = feed.findIndex((entry) => entry.from === 'vexa' && entry.text === FAKE_PLAIN_REPLY)
  check('erro do agente: o pedido na fila é atendido depois do erro (FIFO, fila não fica active)', errorIndex !== -1 && replyIndex > errorIndex, { errorIndex, replyIndex })
  check('erro do agente: os dois agentes ficam idle', allIdle(end), end.states)
  const again = await submit('@ember oi')
  check('erro do agente: pedido novo depois do erro funciona', toUser(again.feed).some((entry) => entry.from === 'ember' && entry.text === FAKE_PLAIN_REPLY), toUser(again.feed).map((entry) => entry.text))
  return { feed: [...feed, ...again.feed] }
}

const countDefinition = (participantes, extra = {}) => ({
  nova_tarefa: true,
  objetivo: 'contar até 3 alternadamente',
  participantes,
  alternar: true,
  variaveis: [
    { nome: 'contagem', tipo: 'numero', valor: 0, regra: 'mais_um' },
    { nome: 'limite', tipo: 'numero', valor: 3, regra: 'so_leitura' },
  ],
  parada: { variavel: 'contagem', alcanca: 'limite' },
  ...extra,
})

const INTERPRETATION_CASES = [
  { key: 'cercas', reply: `\`\`\`json\n${JSON.stringify(countDefinition(['Vexa', 'Ember']))}\n\`\`\``, speakers: ['Vexa', 'Ember', 'Vexa'] },
  { key: 'texto-em-volta', reply: `Claro! ${JSON.stringify(countDefinition(['Vexa', 'Ember']))} Pronto.`, speakers: ['Vexa', 'Ember', 'Vexa'] },
  { key: 'caixa', reply: JSON.stringify(countDefinition(['vexa', 'EMBER'])), speakers: ['Vexa', 'Ember', 'Vexa'] },
  { key: 'destinatario-vai-primeiro', reply: JSON.stringify(countDefinition(['Ember', 'Vexa'])), speakers: ['Vexa', 'Ember', 'Vexa'] },
  { key: 'nome-desconhecido', reply: JSON.stringify(countDefinition(['Vexa', 'Atena'])), single: true },
  { key: 'repetido', reply: JSON.stringify(countDefinition(['Vexa', 'Vexa'])), single: true },
  { key: 'resposta-vazia', reply: '', safe: true },
  { key: 'json-invalido', reply: '{objetivo: contar', safe: true },
  { key: 'campo-faltando', reply: JSON.stringify({ nova_tarefa: true, objetivo: 'contar', participantes: ['Vexa', 'Ember'], variaveis: [], parada: null }), safe: true },
  { key: 'nova-tarefa-texto', reply: JSON.stringify(countDefinition(['Vexa', 'Ember'], { nova_tarefa: 'sim' })), safe: true },
]

async function interpretacao() {
  const feed = []
  for (const item of INTERPRETATION_CASES) {
    resetFake({ interpreter: [{ match: `caso ${item.key}:`, reply: item.reply }] })
    const request = `@vexa caso ${item.key}: conte até 3`
    const run = await submit(request)
    feed.push(...run.feed)
    const calls = agentCalls(readFakeLog())
    if (item.safe || item.single) {
      const objective = item.safe ? request : 'contar até 3 alternadamente'
      check(
        item.safe
          ? `[${item.key}] definição inválida cai na definição segura: uma resposta de Vexa, objetivo = o pedido, sem variáveis`
          : `[${item.key}] menos de dois participantes distintos: sem revezamento, uma resposta de Vexa, sem variáveis`,
        calls.length === 1 &&
          calls[0].message.startsWith(`Objetivo: ${objective}\n`) &&
          !calls[0].message.includes('Variáveis visíveis:') &&
          calls[0].message.includes(`\nInstrução: Pedido do usuário: ${request}`) &&
          sameJson(toUser(run.feed).map((entry) => `${entry.from}:${entry.text}`), [`vexa:Entendi: ${request}`]),
        { calls: calls.length, first: calls[0]?.message ?? null },
      )
    } else {
      check(`[${item.key}] JSON aceito: sequência 1 a 3 e falantes ${item.speakers.join(', ')}`, sameJson(turnsOf(run.feed).map((entry) => entry.text), ['1', '2', '3']) && sameJson(calls.map(speakerOf), item.speakers) && finalOf(run.feed) !== null, { texts: turnsOf(run.feed).map((entry) => entry.text), speakers: calls.map(speakerOf) })
    }
    check(`[${item.key}] os dois agentes ficam idle e nenhum erro`, allIdle(run.end) && errorsOf(run.feed).length === 0, run.end.states)
  }
  resetFake({
    interpreter: [{ match: 'caso parada-inexistente:', reply: countDefinition(['Vexa', 'Ember'], { parada: { variavel: 'naoexiste', alcanca: 3 } }) }],
    script: [null, null, 'sem progresso {n}', 'sem progresso {n}', 'sem progresso {n}'],
  })
  const run = await submit('@vexa caso parada-inexistente: conte até 3')
  feed.push(...run.feed)
  check('[parada-inexistente] parada com variável inexistente é ignorada: sem "Tarefa concluída"; só a estagnação encerra (5 chamadas, par Vexa → Ember chega a 3)', finalOf(run.feed) === null && agentCalls(readFakeLog()).length === 5 && sameJson(errorsOf(run.feed).map((entry) => entry.text), [PASS_STALL_VEXA_EMBER]), { calls: agentCalls(readFakeLog()).length, errors: errorsOf(run.feed).map((entry) => entry.text) })
  return { feed }
}

const LONG_REQUEST_FILLER = ' contexto adicional do pedido sem quebra de linha'
const LONG_REQUEST_MIN_CHARS = 1201
const HUGE_REQUEST_CHARS = 8500
const REQUEST_PROMPT_MAX = 8000
const REQUEST_TRUNCATED = ' (pedido truncado)'

async function longo() {
  const request = `peça ao vexa um resumo.${LONG_REQUEST_FILLER.repeat(Math.ceil(LONG_REQUEST_MIN_CHARS / LONG_REQUEST_FILLER.length))}`
  resetFake({ script: ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.'] })
  const long = await submit(`@ember ${request}`)
  const calls = agentCalls(readFakeLog())
  check('[longo] pedido com mais de 1200 caracteres', request.length > 1200, request.length)
  check('[longo] pedido longo com um só participante usa a sessão viva (--input-format stream-json) nas 3 chamadas', calls.length === 3 && calls.every((entry) => entry.live === true), calls.map((entry) => entry.live))
  checkCalls('[longo]', calls, [
    { speaker: 'Ember', message: promptOf({ objective: 'conversar', variables: null, originalRequest: request, instruction: `Pedido do usuário: ${request}` }) },
    { speaker: 'Vexa', message: promptOf({ objective: 'conversar', variables: null, originalRequest: request, instruction: 'Resuma o trabalho em uma frase.' }) },
    { speaker: 'Ember', message: promptOf({ objective: 'conversar', variables: null, instruction: 'Vexa respondeu: Feito: tudo pronto.' }) },
  ])
  check('[longo] resposta final ao usuário, os dois agentes idle e sem erro', sameJson(toUser(long.feed).map((entry) => entry.text), ['Vexa terminou: tudo pronto.']) && allIdle(long.end) && errorsOf(long.feed).length === 0, toUser(long.feed).map((entry) => entry.text))
  checkCliContract('[longo]', readFakeLog())
  resetFake()
  const huge = `resuma.${LONG_REQUEST_FILLER.repeat(Math.ceil(HUGE_REQUEST_CHARS / LONG_REQUEST_FILLER.length))}`
  const hugeRun = await submit(`@ember ${huge}`)
  const hugeCalls = agentCalls(readFakeLog())
  check('[longo] pedido acima de 8000 caracteres: "Pedido original" cortado em 8000 + " (pedido truncado)", instrução com o pedido inteiro, sessão viva', huge.length > REQUEST_PROMPT_MAX && hugeCalls.length === 1 && hugeCalls[0].live === true && hugeCalls[0].message === promptOf({ objective: 'conversar', variables: null, originalRequest: `${huge.slice(0, REQUEST_PROMPT_MAX)}${REQUEST_TRUNCATED}`, instruction: `Pedido do usuário: ${huge}` }), { calls: hugeCalls.length, live: hugeCalls.map((entry) => entry.live), erros: errorsOf(hugeRun.feed).map((entry) => entry.text) })
  resetFake()
  const short = await submit('@ember oi')
  const shortCalls = agentCalls(readFakeLog())
  check('[longo] controle: pedido curto com um participante usa chamada avulsa (-p com a mensagem), não sessão viva', shortCalls.length === 1 && shortCalls[0].live === false && !shortCalls[0].argv.includes('--input-format'), shortCalls.map((entry) => entry.live))
  check('[longo] controle: o pedido curto é respondido', sameJson(toUser(short.feed).map((entry) => entry.text), [FAKE_PLAIN_REPLY]), toUser(short.feed).map((entry) => entry.text))
  return { feed: [...long.feed, ...hugeRun.feed, ...short.feed] }
}

// Vexa chega a 2 repasses seus na 3ª chamada e a 5ª é avulsa; o 3º repasse Vexa → Ember para a tarefa na 5ª.
async function degradaFresh() {
  resetFake({
    script: ['Hmm {n}', 'Hmm {n}', '$animais += gato', '$animais += cão', 'Hmm {n}'],
  })
  const { feed, end } = await submit(ANIMAL_REQUEST)
  const calls = agentCalls(readFakeLog())
  const speakers = calls.map(speakerOf)
  check('[degrada] 5 chamadas alternando Vexa e Ember e parada pelo aviso do par Vexa → Ember (animais existe: atualizar não zera)', calls.length === 5 && sameJson(speakers, ['Vexa', 'Ember', 'Vexa', 'Ember', 'Vexa']) && sameJson(errorsOf(feed).map((entry) => entry.text), [PASS_STALL_VEXA_EMBER]), { speakers, errors: errorsOf(feed).map((entry) => entry.text) })
  check('[degrada] Vexa fica viva até a 3ª chamada e a 5ª é avulsa (2 repasses seus); Ember fica viva até o fim', sameJson(calls.map((entry) => entry.live), [true, true, true, true, false]), calls.map((entry) => entry.live))
  const fresh = calls[4]
  check('[degrada] a chamada avulsa leva o prompt completo (lista até ali) e o papel literal, sem --resume', fresh !== undefined && fresh.message === promptOf({ objective: 'alternar animais', variables: [{ name: 'animais', type: 'lista', value: 'gato, cão' }], instruction: ALTERNATE_INSTRUCTION }) && fresh.role === roleOf('Vexa') && fresh.resume === null && !fresh.argv.includes('--resume') && fresh.argv.includes('-p'), fresh?.message ?? null)
  check('[degrada] os dois agentes ficam idle', allIdle(end), end.states)
  return { feed }
}

const ALTERNATE_PROMPT_RE = /^Objetivo: .+\nVariáveis visíveis:\n(- [a-z0-9_]+ \((número|texto|lista), (compartilhada|privada)(, somente leitura)?\) = .*\n|- nenhuma\n)(Conversa recente:\n(- .*\n)+)?Instrução: [\s\S]+\nPara registrar progresso/
const PLAIN_PROMPT_RE = /^Objetivo: .+\n(Conversa recente:\n(- .*\n)+)?Instrução: (?![\s\S]*\nPara registrar progresso)/
const stepPromptMatches = (message) => ALTERNATE_PROMPT_RE.test(message) || PLAIN_PROMPT_RE.test(message)

function checkRealCliContract(log) {
  const calls = agentCalls(log)
  check('[4] toda chamada com --resume retoma a sessão do próprio agente (8c)', log.every((entry) => (entry.resume === null ? !entry.argv.includes('--resume') : entry.resume === entry.session_id && entry.argv.includes('--resume'))))
  check('[4] todo prompt de passo segue o formato do item 3', calls.every((entry) => stepPromptMatches(entry.message)), calls.find((entry) => !stepPromptMatches(entry.message))?.message ?? null)
  check('[4] o prompt não carrega histórico (nenhuma linha "Usuário:" fora da seção Conversa recente)', calls.every((entry) => entry.message.split('\n').every((line) => !line.startsWith('Usuário:'))))
  check('papel do agente literal da nota, sem frase de apresentação', calls.every((entry) => entry.role === roleOf(speakerOf(entry))))
  const cwds = [...new Set(log.map((entry) => entry.cwd))]
  check('diretório de trabalho da CLI registrado', cwds.length === 1 && Boolean(cwds[0]), cwds, 'modelo')
}

const REAL_AGENT_CALL_CAP = 30
const REAL_LIMIT_MARK = 'teto de segurança do teste'
const NUMBER_ONLY_RE = /^\d+$/

async function realCount(limit, request) {
  resetFake()
  const run = await submit(request)
  const log = readFakeLog()
  const turns = turnsOf(run.feed)
  const texts = turns.map((entry) => entry.text)
  const tag = `[1] contagem 1 a ${limit} com o modelo real`
  const rejections = agentCalls(log).filter((entry) => entry.message.includes(REJECTION_PREFIX)).length
  const extras = texts.filter((text) => !NUMBER_ONLY_RE.test(text))
  const interpretation = interpreterCalls(log)
  check(`${tag}: feed é exatamente 1 a ${limit}, sem texto extra do modelo`, sameJson(texts, Array.from({ length: limit }, (_, index) => String(index + 1))), texts.join(' | '))
  check(`${tag}: os dois agentes alternam`, turns.length > 1 && turns.every((entry, index) => index === 0 || entry.from !== turns[index - 1].from), turns.map((entry) => entry.from).join(','))
  check(`${tag}: mensagem final ao usuário, sem erro, os dois idle`, finalOf(run.feed)?.to === 'user' && allIdle(run.end) && errorsOf(run.feed).length === 0, { final: finalOf(run.feed)?.text ?? null, errors: errorsOf(run.feed).map((entry) => entry.text) })
  check(`${tag}: pedido enviado ao IPC uma vez e interpretador chamado uma vez`, run.sends === 1 && interpretation.length === 1, { sends: run.sends, interpreter: interpretation.length })
  checkRealCliContract(log)
  return {
    feed: run.feed,
    observations: [
      `Contagem 1 a ${limit} (modelo real): feed = ${texts.join(' | ')}; ${agentCalls(log).length} chamadas de agente, ${rejections} reenvios por rejeição; mensagens com texto extra do modelo: ${extras.length === 0 ? 'nenhuma' : extras.map((text) => JSON.stringify(text)).join(', ')}.`,
      `Interpretador (modelo real) para 1 a ${limit}: ${interpretation[0]?.reply ?? 'sem resposta'}`,
    ],
  }
}

async function realFree(feed) {
  const observations = []
  for (const request of ['oi vexa', 'asad', 'quanto é 1+1?']) {
    resetFake()
    const run = await submit(request)
    feed.push(...run.feed)
    const replies = toUser(run.feed)
    const reply = replies[0]?.text ?? ''
    const tag = `[2] "${request}"`
    check(`${tag} o agente responde ao usuário uma vez, sem erro`, replies.length === 1 && errorsOf(run.feed).length === 0 && run.sends === 1, { replies: replies.map((entry) => entry.text), errors: errorsOf(run.feed).map((entry) => entry.text) })
    const expectation = {
      'oi vexa': ['Vexa responde ao cumprimento sem se apresentar', replies[0]?.from === 'vexa' && /\b(oi|olá|ola)\b/i.test(reply) && !SELF_INTRO_RE.test(reply)],
      asad: ['pede esclarecimento', /\?|não entendi|não consegui|esclarec|reformul|descrev/i.test(reply)],
      'quanto é 1+1?': ['responde com o 2', /\b2\b|dois/i.test(reply)],
    }[request]
    check(`${tag} ${expectation[0]}`, expectation[1], reply, 'modelo')
    check(`${tag} a resposta não é só apresentação`, reply !== '' && !(SELF_INTRO_RE.test(reply) && reply.length < 120 && !expectation[1]), reply, 'modelo')
    check(`${tag} nenhuma linha $ nem @Nome: no feed`, replies.every((entry) => !/^\s*(\$|@\w+:)/m.test(entry.text)), reply)
    observations.push(`"${request}" → ${replies[0]?.from ?? '?'}: ${reply}`)
    checkRealCliContract(readFakeLog())
  }
  return observations
}

async function real() {
  const feed = []
  const observations = []
  for (const [limit, request] of [
    [10, '@vexa Quero que você e o vexa contem até 10 alternadamente.'],
    [20, '@ember Quero que você e o vexa contem até 20 alternadamente.'],
  ]) {
    const counted = await realCount(limit, request)
    feed.push(...counted.feed)
    observations.push(...counted.observations)
  }
  observations.push(...(await realFree(feed)))
  return { feed, observations }
}

const BHASKARA_REQUEST = 'Me fala a fórmula de bhaskara @vexa'
const BHASKARA_RE = /b\s*²|b\^2|b2|√|raiz|sqrt|Δ|delta|-b|−b|2a/i
const COUNT_VEXA_REQUEST = 'Conte até 20 vexa'
const ECHO_PREFIX = 'Entendi: '

function parsedInterpretation(log) {
  try {
    const text = interpreterCalls(log)[0]?.reply ?? ''
    return JSON.parse(text.slice(text.indexOf('{'), text.lastIndexOf('}') + 1))
  } catch {
    return null
  }
}

async function liveRequest(request, tag) {
  resetFake({ maxAgentCalls: REAL_AGENT_CALL_CAP })
  const run = await submit(request)
  const log = readFakeLog()
  const turns = turnsOf(run.feed)
  const definition = parsedInterpretation(log)
  const speakers = new Set(turns.map((entry) => entry.from))
  const capped = errorsOf(run.feed).some((entry) => entry.text.includes(REAL_LIMIT_MARK))
  check(`${tag} o pedido chegou ao CLI real (nenhuma resposta de eco do CLI falso)`, turns.length > 0 && turns.every((entry) => !entry.text.startsWith(ECHO_PREFIX)), turns.map((entry) => entry.text))
  check(`${tag} a alternância não acontece sem pedido: interpretador devolve alternar=false`, definition !== null && definition.alternar === false, definition)
  check(`${tag} só um agente fala (sem revezamento Ember/Vexa)`, speakers.size === 1, [...speakers])
  check(`${tag} o teto de segurança do teste não foi atingido`, !capped && agentCalls(log).length < REAL_AGENT_CALL_CAP, agentCalls(log).length)
  check(`${tag} sem erro e os dois agentes idle`, errorsOf(run.feed).length === 0 && allIdle(run.end), { errors: errorsOf(run.feed).map((entry) => entry.text), states: run.end.states })
  checkRealCliContract(log)
  return { run, log, turns, definition }
}

async function realBhaskara() {
  const { run, log, turns, definition } = await liveRequest(BHASKARA_REQUEST, '[2] "Me fala a fórmula de bhaskara @vexa"')
  const tag = '[2] "Me fala a fórmula de bhaskara @vexa"'
  const reply = toUser(run.feed)[0]
  check(`${tag} uma resposta ao usuário, vinda do Vexa`, toUser(run.feed).length === 1 && reply?.from === 'vexa', toUser(run.feed).map((entry) => `${entry.from}:${entry.text}`))
  check(`${tag} no máximo uma chamada de agente (sem Vexa -> Ember -> Vexa)`, agentCalls(log).length <= 1, agentCalls(log).map((entry) => speakerOf(entry)))
  check(`${tag} a resposta traz a fórmula de bhaskara`, BHASKARA_RE.test(reply?.text ?? ''), reply?.text ?? null, 'modelo')
  return { feed: run.feed, observations: [`Bhaskara (modelo real): ${turns.map((entry) => `${entry.from}->${entry.to}: ${JSON.stringify(entry.text)}`).join(' | ')}; interpretador: ${JSON.stringify(definition)}; chamadas de agente: ${agentCalls(log).length}`] }
}

async function realConteVexa() {
  const { run, log, turns, definition } = await liveRequest(COUNT_VEXA_REQUEST, '[2] "Conte até 20 vexa"')
  const tag = '[2] "Conte até 20 vexa"'
  check(`${tag} Vexa é quem responde`, turns.every((entry) => entry.from === 'vexa'), turns.map((entry) => entry.from))
  const spoken = turns.map((entry) => entry.text).join(' ')
  const counted = Array.from({ length: 20 }, (_, index) => index + 1).every((number) => new RegExp(`(^|\\D)${number}(\\D|$)`).test(spoken))
  check(`${tag} a resposta do Vexa realmente conta: traz todos os números de 1 a 20`, counted, turns.map((entry) => entry.text), 'modelo')
  return { feed: run.feed, observations: [`Conte até 20 vexa (modelo real): ${turns.length} mensagens: ${turns.map((entry) => `${entry.from}->${entry.to}: ${JSON.stringify(entry.text)}`).join(' | ')}; interpretador: ${JSON.stringify(definition)}; chamadas de agente: ${agentCalls(log).length}`] }
}

async function realLivre() {
  const feed = []
  return { feed, observations: await realFree(feed) }
}

async function realMisto() {
  resetFake({ script: [MIXED_REPLY] })
  const { feed, end } = await submit('@vexa Quero que você e o vexa contem até 5 alternadamente.')
  const log = readFakeLog()
  const calls = agentCalls(log)
  const turns = turnsOf(feed)
  const tag = '[6] resposta mista com o modelo real'
  check(`${tag}: só a primeira resposta de Vexa foi injetada; as demais vieram do modelo`, calls.length > 1 && calls[0].injected === true && calls.slice(1).every((entry) => entry.injected !== true), calls.map((entry) => entry.injected === true))
  check(`${tag}: rejeitada por inteiro, reenviada a Vexa com o motivo e contagem = 0`, calls.length > 1 && speakerOf(calls[1]) === 'Vexa' && calls[1].message.includes(`${REJECTION_PREFIX}valor vazio.`) && calls[1].message.includes('- contagem (número, compartilhada) = 0\n'), calls[1]?.message ?? null)
  check(`${tag}: o texto visível rejeitado ("1") vai ao feed de Vexa para Ember, primeiro`, turns[0]?.text === '1' && turns[0].from === 'vexa' && turns[0].to === 'ember', turns.slice(0, 2).map((entry) => `${entry.from}->${entry.to}:${entry.text}`))
  check(`${tag}: linhas $ não vazam para o feed`, feed.every((entry) => entry.type !== 'message' || !entry.text.includes('$')), turns.map((entry) => entry.text))
  check(`${tag}: os dois agentes ficam idle`, allIdle(end), end.states)
  check(`${tag}: termina pelo objetivo, sem erro, e o feed segue 1, 1, 2, 3, 4, 5`, finalOf(feed) !== null && errorsOf(feed).length === 0 && sameJson(turns.map((entry) => entry.text), ['1', '1', '2', '3', '4', '5']), { texts: turns.map((entry) => entry.text), errors: errorsOf(feed).map((entry) => entry.text) }, 'modelo')
  checkRealCliContract(log)
  return {
    feed,
    observations: [
      `Resposta mista (primeira resposta de Vexa injetada pelo shim: ${JSON.stringify(MIXED_REPLY)}; o resto é o modelo real): feed ${turns.map((entry) => `${entry.from}:${entry.text}`).join(', ')}; reenvio mostra contagem = ${/- contagem \(número, compartilhada\) = (\d+)/.exec(calls[1]?.message ?? '')?.[1] ?? '?'}.`,
    ],
  }
}

async function realAnimais() {
  resetFake({ maxAgentCalls: REAL_AGENT_CALL_CAP })
  const { feed, end } = await submit(ANIMAL_REQUEST)
  const turns = turnsOf(feed)
  const log = readFakeLog()
  const errors = errorsOf(feed).map((entry) => entry.text)
  const capped = errors.some((text) => text.includes(REAL_LIMIT_MARK))
  const productStop = errors.length === 1 && (errors[0] === LOOP_MESSAGE || errors[0].startsWith(PASS_STALL_PREFIX) || errors[0] === STALL_MESSAGE)
  const ending = capped ? `limite do teste (${REAL_LIMIT_MARK}: ${REAL_AGENT_CALL_CAP} turnos), não do produto` : errors.length > 0 ? `aviso do produto: ${errors.join(' / ')}` : 'sem aviso'
  check('[3] animais com o modelo real: o fluxo termina e os dois agentes ficam idle', allIdle(end), end.states)
  check('[3] os dois agentes falam', new Set(turns.map((entry) => entry.from)).size === 2, turns.map((entry) => `${entry.from}:${entry.text}`).join(' | '))
  check('[3] encerra pelo aviso de loop/estagnação do produto ou pelo teto do teste, não por outro erro', capped || productStop, errors)
  check('[3] linhas $ e @Nome: não vazam para o feed', turns.every((entry) => !/^\s*(\$|@\w+:)/m.test(entry.text) && !entry.text.includes('$')), turns.map((entry) => entry.text))
  check('[3] sem "Tarefa concluída" (não há parada)', finalOf(feed) === null)
  checkRealCliContract(log)
  return {
    feed,
    observations: [`Animais (modelo real): ${turns.length} mensagens de agentes em ${agentCalls(log).length} chamadas; encerramento: ${ending}; feed: ${turns.map((entry) => `${entry.from}:${entry.text}`).join(' | ')}`],
  }
}

const runners = { dev, contagem, rejeicao, 'tres-rejeicoes': tresRejeicoes, animais, livre, continuidade, privada, misto, estagnacao, objetivo, delegacao, 'delegacao-loop': delegacaoLoop, meio, 'falha-cli': falhaCli, interpretacao, longo, 'degrada-fresh': degradaFresh, real, 'real-misto': realMisto, 'real-bhaskara': realBhaskara, 'real-conte-vexa': realConteVexa, 'real-livre': realLivre, 'real-animais': realAnimais }

function nextRunNumber() {
  const existing = readdirSync(OUT_DIR).filter((file) => file.startsWith(`${SCENARIO}-run`) && file.endsWith('.json'))
  return existing.length + 1
}

function loadRuns() {
  return readdirSync(OUT_DIR)
    .filter((file) => file.endsWith('.json') && file.includes('-run'))
    .map((file) => JSON.parse(readFileSync(join(OUT_DIR, file), 'utf8')))
    .sort((a, b) => (a.scenario === b.scenario ? a.run - b.run : SCENARIOS.indexOf(a.scenario) - SCENARIOS.indexOf(b.scenario)))
}

const verdictOf = (run) => {
  const rules = run.checks.filter((item) => item.kind !== 'modelo')
  const failedRules = rules.filter((item) => !item.passed).length
  const failedModel = run.checks.filter((item) => item.kind === 'modelo' && !item.passed).length
  if (failedRules > 0) {
    return 'FALHOU'
  }
  return failedModel > 0 ? 'PASSOU (com registro do modelo)' : 'PASSOU'
}

const demote = (text, levels) =>
  text
    .split('\n')
    .map((line) => (line.startsWith('#') ? `${'#'.repeat(levels)}${line}` : line))
    .join('\n')

function renderRound(runs) {
  const notes = existsSync(NOTES_PATH) ? readFileSync(NOTES_PATH, 'utf8').trimEnd() : ''
  const lines = [
    ...(notes ? [notes, ''] : []),
    '## Execuções',
    '',
    '| Cenário | Execução | Início (UTC) | Checks | Resultado |',
    '|---|---|---|---|---|',
  ]
  for (const run of runs) {
    const passed = run.checks.filter((item) => item.passed).length
    lines.push(`| ${run.scenario} | ${run.run} | ${run.startedAt} | ${passed} de ${run.checks.length} | ${verdictOf(run)} |`)
  }
  lines.push('', '## Checks por execução', '')
  for (const run of runs) {
    lines.push(`### ${run.scenario} · execução ${run.run}`, '')
    for (const item of run.checks) {
      const label = item.passed ? 'PASSOU' : item.kind === 'modelo' ? 'REGISTRO' : 'FALHOU'
      lines.push(`- ${label} · ${item.name} · ${JSON.stringify(item.detail).slice(0, 400)}`)
    }
    lines.push('')
  }
  const observations = runs.flatMap((run) => (run.observations ?? []).map((text) => `${run.scenario} #${run.run}: ${text}`))
  lines.push('## Observações', '')
  lines.push(...(observations.length > 0 ? observations.map((text) => `- ${text}`) : ['- nenhuma']), '')
  return lines.join('\n')
}

// As rodadas anteriores ficam congeladas em rodada-N/ e são anexadas sem alteração; a rodada atual é regerada a cada execução.
function renderResult(runs) {
  const frozen = (path) => (existsSync(path) ? readFileSync(path, 'utf8').trimEnd() : '')
  return [
    '# Resultado · Etapa 6R-3 · Cache de contexto compartilhado',
    '',
    'Seis rodadas. A rodada 6 (abaixo) repete só `longo` e `degrada-fresh` (CLI falso) depois da marcação de `fresh_only` no caminho Minimal; as rodadas 5, 4, 3, 2 e 1 (no fim) estão preservadas sem alteração em `e2e/evidencias-cache-6r3/rodada-N/`. Gerado por `e2e/delegacao.cdp.mjs` a partir de `e2e/evidencias-cache-6r3/*-run*.json` (rodada 6). Repetível: `bash e2e/delegacao-rodar.sh fake` (CLI falso `e2e/fake-claude/`) e `bash e2e/delegacao-rodar.sh real` (modelo real).',
    '',
    '## Rodada 6 · repetição de longo e degrada-fresh (fresh_only no caminho Minimal)',
    '',
    demote(renderRound(runs), 1),
    '',
    '## Rodada 5 · anterior (preservada)',
    '',
    frozen(ROUND_FIVE_REPORT),
    '',
    '## Rodada 4 · anterior (preservada)',
    '',
    frozen(ROUND_FOUR_REPORT),
    '',
    '## Rodada 3 · anterior (preservada)',
    '',
    frozen(ROUND_THREE_REPORT),
    '',
    '## Rodada 2 · anterior (preservada)',
    '',
    frozen(ROUND_TWO_REPORT),
    '',
    '## Rodada 1 · anterior (preservada)',
    '',
    demote(frozen(ROUND_ONE_REPORT), 2),
    '',
  ].join('\n')
}

async function main() {
  if (SCENARIO === 'render') {
    writeFileSync(RESULT_PATH, renderResult(loadRuns()))
    return
  }
  if (SCENARIO === 'prova-misto') {
    provaMisto()
    return
  }
  if (!SCENARIOS.includes(SCENARIO)) {
    throw new Error(`cenário inválido: ${SCENARIO} (use ${SCENARIOS.join(', ')})`)
  }
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  observeIpc(socket)
  await send('Fetch.enable', { patterns: [{ urlPattern: '*ipc.localhost*', requestStage: 'Request' }] })
  const startedAt = new Date().toISOString()
  let extra = {}
  try {
    await waitForAppMount()
    await selectBaseProject(evaluate)
    // O front envia o projeto da store `projects`: selecionar por invoke exige recarregá-la.
    await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects').load()`)
    extra = await runners[SCENARIO]()
  } catch (error) {
    check('execução concluída sem erro de roteiro', false, String(error.message))
  } finally {
    socket.close()
  }
  const run = nextRunNumber()
  const feed = extra.feed ?? lastFeed
  const record = { scenario: SCENARIO, run, startedAt, checks, observations: extra.observations ?? [], feed, log: readFakeLog(), timeline }
  writeFileSync(join(OUT_DIR, `${SCENARIO}-run${run}.json`), JSON.stringify(record, null, 2))
  writeFileSync(RESULT_PATH, renderResult(loadRuns()))
  for (const item of checks) {
    const label = item.passed ? 'PASSOU' : item.kind === 'modelo' ? 'REGISTRO' : 'FALHOU'
    console.log(`${label} | ${SCENARIO} run${run} | ${item.name} | ${JSON.stringify(item.detail)}`)
  }
  const failed = checks.filter((item) => !item.passed && item.kind !== 'modelo').length
  console.log(`RESUMO | ${SCENARIO} run${run} | ${checks.length - checks.filter((item) => !item.passed).length} de ${checks.length} PASSOU | falhas de regra: ${failed}`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
