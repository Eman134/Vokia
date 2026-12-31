import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { APP_MOUNTED_JS, STORE } from './store-acessor.mjs'
import { TEAM_AGENTS, TEAM_LISTING_JS } from './time-fixture.mjs'

const CDP_PORT = process.env.ESTADO_CDP_PORT ?? '9222'
const APP_URL = process.env.ESTADO_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-estado'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-estado.md'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const EVENT_NAME = 'vokia://event'
const LISTENERS_EXPECTED = 2
const PROJECT_ID = 1
// O campo de pedido só existe fora das conversas, que têm composer próprio.
const PAGE_WITH_FIELD = 'backlog'
const REST_PLACEHOLDER = 'Peça algo ao projeto ou mencione @alguém'
const REST = { text: 'Tudo em dia · nada rodando', glyph: 'rest', tone: 'text-muted' }
const DONE = { text: 'Pedido concluído · tudo certo', glyph: 'done', tone: 'text-ok' }
const ERRORED = { text: 'falhou', glyph: 'err', tone: 'text-danger' }
const PAUSED = { text: 'Agentes pausados · retome pela barra', glyph: 'pause', tone: 'text-muted' }
const EMBER_THINKING = { text: 'Ember · Pensando…', glyph: 'think', tone: 'text-accent' }
const EMBER_WAITING = { text: 'Ember · Aguardando agentes', glyph: 'waitTeam', tone: 'text-muted' }
const DONE_HOLD_MS = 15000
const DONE_TOLERANCE_MS = 2000
const DONE_MID_CHECK_MS = 13000
const SETTLE_MS = 600
const READY_WAIT_MS = 1000
const RENDER_WAIT_MS = 150
const WAIT_TIMEOUT_MS = 5000
const LOAD_TIMEOUT_MS = 30000
const DONE_WAIT_TIMEOUT_MS = 25000
const POLL_MS = 50
const INPUT_SELECTOR = 'form input[role="combobox"]'
const PILL_EL = `document.querySelector('form:has(input[role="combobox"])')`
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const KEY_MAP = {
  Enter: { key: 'Enter', code: 'Enter', vk: 13, text: '\r' },
}

const CRITERIOS = {
  1: 'Erro e Trabalhando ao mesmo tempo mostram Erro (prioridade)',
  2: 'Depois de um erro, a próxima mensagem de agente tira o Erro',
  3: 'Último agente parado sem erro: Pedido concluído por DONE_HOLD_MS, depois Tudo em dia · nada rodando',
  4: 'Vários agentes ativos: um retrato com glifo por agente, no lugar do glifo único',
  5: 'Todos os agentes pausados: Agentes pausados com o glifo de pausa parado',
  6: 'Um agente trabalhando: glifo do estado em movimento',
  7: 'Extra (pedido delegado): Pedido concluído só no fim da delegação',
  8: 'Extra (formas de falha): sem trabalho não há Pedido concluído; intervalo liberado',
  9: 'Extra (formas de falha): placeholder do chip de destinatário preservado',
}
const NOT_VERIFIED = [
  'Backend real: a ordem da mensagem final antes do Idle (orchestrator.rs:105-106) não foi executada pelo Rust. O E2E emite os eventos nessa ordem, mas sem o CLI.',
  'Respostas e delegação reais do Claude CLI (ask_agent, delegation): não exercitadas; os eventos são emitidos pelo stub.',
  'Rede e offline: não tocados nesta etapa.',
  'Viewport 1200x780 e tema escuro: não executados; a verificação foi em 1440x900 e tema claro.',
]

// Tauri IPC é dependência externa: o stub registra os listeners de evento e os dispara pelo mesmo handler que o listen() usa.
const IPC_STUB = `(() => {
  window.__IPC_LOG__ = []
  let nextId = 1
  const callbacks = {}
  const listeners = []
  window.__TAURI_INTERNALS__ = {
    transformCallback(callback) {
      const id = nextId++
      callbacks[id] = callback
      return id
    },
    unregisterCallback(id) {
      delete callbacks[id]
    },
    invoke(cmd, args) {
      window.__IPC_LOG__.push({ cmd, args })
      if (cmd === 'list_agents') return Promise.resolve(${TEAM_LISTING_JS})
      if (cmd === 'check_connection') return Promise.resolve(true)
      if (cmd === 'get_settings') return Promise.resolve({ user_name: 'Estado E2E', user_avatar: '{"icone":"sol"}', guided_tour_state: '{"skippedAll":true}' })
      if (cmd === 'list_projects') return Promise.resolve([{ id: ${PROJECT_ID}, name: 'estado-e2e', path: 'C:/estado-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null }])
      if (cmd === 'list_backlog') return Promise.resolve({ items: [], plans: [], sprints: [] })
      if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
      if (cmd === 'plugin:event|listen') {
        listeners.push({ event: args.event, handler: args.handler })
        return Promise.resolve(nextId++)
      }
      return Promise.resolve(null)
    },
  }
  window.__emitVokiaEvent = (payload) => {
    for (const listener of listeners) {
      if (listener.event === '${EVENT_NAME}') callbacks[listener.handler]({ event: listener.event, id: 0, payload })
    }
  }
  window.__listenerCount = () => listeners.length
  // O relógio de 1 s do AgentThinking roda enquanto há agente pensando e não é o timer da Concluído: fica fora da contagem.
  const live = new Map()
  const nativeSetInterval = window.setInterval.bind(window)
  const nativeClearInterval = window.clearInterval.bind(window)
  window.setInterval = (...args) => {
    const id = nativeSetInterval(...args)
    live.set(id, new Error().stack.includes('AgentThinking'))
    return id
  }
  window.clearInterval = (id) => {
    live.delete(id)
    nativeClearInterval(id)
  }
  window.__liveIntervals = () => [...live.values()].filter((isConsoleClock) => !isConsoleClock).length
})()`

const results = []
const observations = []
let send

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function check(criterio, nome, esperado, obtido) {
  const passed = JSON.stringify(esperado) === JSON.stringify(obtido)
  results.push({ criterio, nome, passed, esperado, obtido })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${criterio} | ${nome} | esperado ${JSON.stringify(esperado)} | obtido ${JSON.stringify(obtido)}`)
}

const v = check

const msg = (from, to, text) => ({ type: 'message', from, to, text, time: Date.now(), projectId: PROJECT_ID })
const agentState = (agent, state) => ({ type: 'agent-state', agent, state, projectId: PROJECT_ID })
const agentPauses = (agents) => ({ type: 'agent-pauses-changed', pauses: agents.map((agent) => ({ projectId: PROJECT_ID, agent })) })
const failure = (message) => ({ type: 'error', message })

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page')
  if (!target) throw new Error(`nenhuma página no CDP (${DEBUG_LIST_URL})`)
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  return socket
}

function createClient(socket) {
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (waiter === undefined) return
    pending.delete(message.id)
    if (message.error) waiter.reject(new Error(message.error.message))
    else waiter.resolve(message.result)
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
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  return result.value
}

const call = (fn, ...args) => evaluate(`(${fn.toString()})(${args.map((arg) => JSON.stringify(arg)).join(', ')})`)

async function waitUntil(expression, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    if (await evaluate(expression)) return true
    await wait(POLL_MS)
  }
  return false
}

async function setViewport(viewport) {
  await send('Emulation.setDeviceMetricsOverride', { ...viewport, deviceScaleFactor: 1, mobile: false })
  await wait(RENDER_WAIT_MS)
}

async function pointAt(elementJs) {
  return evaluate(`(() => {
    const el = ${elementJs}
    if (!el) return null
    const box = el.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)
}

async function moveMouse(point) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await wait(RENDER_WAIT_MS)
}

async function clickAt(point) {
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(RENDER_WAIT_MS)
}

async function press(key) {
  const { code, vk, text } = KEY_MAP[key]
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, text })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk })
  await wait(RENDER_WAIT_MS)
}

async function typeText(text) {
  await send('Input.insertText', { text })
  await wait(RENDER_WAIT_MS)
}

async function openFresh() {
  const navigation = await send('Page.navigate', { url: APP_URL })
  if (navigation.errorText) throw new Error(`falha ao abrir ${APP_URL}: ${navigation.errorText}`)
  await wait(READY_WAIT_MS)
  // Recolhida, a barra não monta o campo: o mouse entra pela pílula e fica lá, como o usuário faria.
  await waitUntil(APP_MOUNTED_JS, LOAD_TIMEOUT_MS)
  await evaluate(`${STORE('navigation')}.goTo('${PAGE_WITH_FIELD}')`)
  await waitUntil(`!!document.querySelector('form [data-testid="status-ring-circle"]')`, LOAD_TIMEOUT_MS)
  await wait(SETTLE_MS)
  const pill = await evaluate(`(() => { const box = document.querySelector('form:has([data-testid="status-ring-circle"])').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pill.x, y: pill.y })
  const ready = await waitUntil(
    `document.readyState === 'complete' && !!document.querySelector('${INPUT_SELECTOR}') && window.__listenerCount() >= ${LISTENERS_EXPECTED}`,
    LOAD_TIMEOUT_MS,
  )
  if (!ready) throw new Error('app não ficou pronto com os listeners de evento')
  await evaluate(`document.documentElement.dataset.theme = 'light'`)
  await wait(SETTLE_MS)
  return (await call(readStatus)).liveIntervals
}

async function emit(event) {
  await evaluate(`window.__emitVokiaEvent(${JSON.stringify(event)})`)
  await wait(RENDER_WAIT_MS)
}

// O texto fica na dica do glifo: com o mouse na barra, os controles tomam o lugar do rótulo.
async function readStatus() {
  const { STATE_GLYPH_MARKUP, buildWaitTeamGlyph } = await import('/src/ui/stateGlyphs.ts')
  const normalize = (markup) => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
    svg.innerHTML = markup
    return svg.innerHTML
  }
  const drawings = [...Object.entries(STATE_GLYPH_MARKUP), ['waitTeam', buildWaitTeamGlyph(0, 3).markup]]
  const form = document.querySelector('form:has(input[role="combobox"])')
  const ring = form.querySelector('[data-testid="status-ring-circle"]')
  const dash = form.querySelector('[data-testid="agent-dash"]')
  const glyph = ring?.querySelector('svg.state-glyph') ?? null
  const chip = form.querySelector('span.bg-accent-soft')
  return {
    text: (ring ?? dash).parentElement.title,
    glyph: glyph && (drawings.find(([, markup]) => normalize(markup) === glyph.innerHTML)?.[0] ?? 'desconhecido'),
    tone: glyph && ([...glyph.classList].find((name) => name.startsWith('text-')) ?? null),
    moving: glyph !== null && glyph.getAnimations({ subtree: true }).some((animation) => animation.playState === 'running'),
    members: dash ? dash.querySelectorAll('svg.state-glyph').length : 0,
    placeholder: form.querySelector('input[role="combobox"]').placeholder,
    value: form.querySelector('input[role="combobox"]').value,
    chip: chip ? chip.childNodes[0].textContent.trim() : null,
    liveIntervals: window.__liveIntervals(),
  }
}

const look = ({ text, glyph, tone }) => ({ text, glyph, tone })

async function scenarioErroEPrioridade() {
  await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  const working = await call(readStatus)
  await emit(failure('falhou'))
  const errored = await call(readStatus)
  v(1, 'pré-condição: sem erro, Ember trabalhando', EMBER_THINKING, look(working))
  v(1, 'erro e Ember trabalhando: texto de Erro', ERRORED, look(errored))
  v(1, 'pré-condição: glifo de Pensando em movimento', true, working.moving)

  await emit(agentState('vexa', 'thinking'))
  const withVexa = await call(readStatus)
  observations.push(`dois agentes ativos com Erro: dica "${withVexa.text}", ${withVexa.members} retratos. Com dois agentes o glifo único não aparece, então o Erro não é visível nesse modo.`)
  await emit(agentState('ember', 'idle'))
  await emit(agentState('vexa', 'idle'))
  const afterIdle = await call(readStatus)
  v(2, 'erro com agentes ocioso: Erro continua', ERRORED, look(afterIdle))

  await emit(msg('user', 'ember', 'tenta de novo'))
  await emit(agentState('ember', 'thinking'))
  const newRequest = await call(readStatus)
  v(2, 'mensagem do usuário e novo trabalho: Erro continua', ERRORED, look(newRequest))

  await emit(msg('ember', 'user', 'resposta'))
  const replied = await call(readStatus)
  v(2, 'próxima mensagem de agente tira o Erro (Ember ainda trabalhando)', EMBER_THINKING, look(replied))

  await emit(agentState('ember', 'idle'))
  const done = await call(readStatus)
  v(2, 'depois da resposta e do Idle: Pedido concluído', DONE, look(done))
}

async function scenarioConcluidoERepouso() {
  const baseline = await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'pronto'))
  const startedAt = Date.now()
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(3, 'durante o intervalo: Pedido concluído · tudo certo', DONE, look(concluded))
  v(3, 'durante o intervalo: placeholder de Concluído', 'Peça a próxima feature', concluded.placeholder)
  v(3, 'durante o intervalo: um timer a mais (Concluído)', baseline + 1, concluded.liveIntervals)

  await wait(DONE_MID_CHECK_MS - (Date.now() - startedAt))
  const midway = await call(readStatus)
  v(3, `aos ${DONE_MID_CHECK_MS / 1000} s ainda: Pedido concluído`, DONE, look(midway))

  const backToRest = await waitUntil(
    `document.querySelector('[data-testid="status-ring-circle"]')?.parentElement.title === '${REST.text}'`,
    DONE_WAIT_TIMEOUT_MS,
  )
  const elapsed = Date.now() - startedAt
  const rest = await call(readStatus)
  v(3, 'volta a Tudo em dia · nada rodando dentro do tempo limite', true, backToRest)
  v(3, 'após o intervalo: Tudo em dia · nada rodando', REST, look(rest))
  v(3, 'após o intervalo: glifo parado e placeholder de repouso', { moving: false, placeholder: REST_PLACEHOLDER }, { moving: rest.moving, placeholder: rest.placeholder })
  v(3, 'volta ao repouso não antes de DONE_HOLD_MS', true, elapsed >= DONE_HOLD_MS)
  v(3, 'volta ao repouso em até DONE_HOLD_MS mais a tolerância', true, elapsed <= DONE_HOLD_MS + DONE_TOLERANCE_MS)
  observations.push(`tempo até o repouso: ${elapsed} ms após o Idle (DONE_HOLD_MS ${DONE_HOLD_MS} ms)`)
  v(8, 'repouso libera o timer da Concluído', baseline, rest.liveIntervals)

  await emit(msg('user', 'ember', 'nova'))
  await emit(agentState('ember', 'idle'))
  const noWork = await call(readStatus)
  v(8, 'Idle sem nova resposta de agente não mostra Pedido concluído', REST, look(noWork))
}

async function scenarioOutroAgenteInterrompeConcluido() {
  const baseline = await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'pronto'))
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(8, 'pré-condição: Pedido concluído antes do novo pedido', DONE, look(concluded))

  await emit(msg('user', 'ember', 'novo pedido'))
  await emit(agentState('ember', 'thinking'))
  const interrupted = await call(readStatus)
  v(3, 'outro agente começa e encerra a Concluído: Ember trabalhando', EMBER_THINKING, look(interrupted))
  v(8, 'o novo trabalho libera o timer da Concluído', baseline, interrupted.liveIntervals)
}

async function scenarioParalelo() {
  await openFresh()
  await emit(agentState('ember', 'thinking'))
  await emit(agentState('vexa', 'thinking'))
  const parallel = await call(readStatus)
  v(4, 'Ember e Vexa ativos: a dica traz o estado de cada um', 'Ember: Pensando…\nVexa: Pensando…', parallel.text)
  v(4, 'Ember e Vexa ativos: dois glifos e nenhum glifo único', { members: 2, glyph: null }, { members: parallel.members, glyph: parallel.glyph })
  v(4, 'Ember e Vexa ativos: placeholder do modo paralelo', 'Peça algo e escolha o projeto', parallel.placeholder)
  await emit(agentState('kairo', 'thinking'))
  const three = await call(readStatus)
  v(4, 'Ember, Vexa e Kairo ativos (Kairo sem estado prévio): três estados na dica', 'Ember: Pensando…\nVexa: Pensando…\nKairo: Pensando…', three.text)
  v(4, 'Ember, Vexa e Kairo ativos: três glifos e nenhum glifo único', { members: 3, glyph: null }, { members: three.members, glyph: three.glyph })
  await emit(agentState('sentry', 'waiting'))
  await emit(agentState('oracle', 'thinking'))
  const five = await call(readStatus)
  v(4, 'os cinco agentes ativos: cinco estados na dica', 5, five.text.split('\n').length)
  v(4, 'os cinco agentes ativos: a pilha mostra no máximo quatro retratos', 4, five.members)
  for (const agent of ['ember', 'vexa', 'kairo', 'sentry', 'oracle']) await emit(agentState(agent, 'idle'))
  const rest = await call(readStatus)
  v(4, 'os cinco agentes livres: sem retratos e com o glifo de repouso', { members: 0, ...REST }, { members: rest.members, ...look(rest) })
}

async function scenarioPausado() {
  await openFresh()
  const team = TEAM_AGENTS.map((agent) => agent.id)
  await emit(agentPauses(team.slice(1)))
  const partial = await call(readStatus)
  v(5, 'um agente ainda livre: o time não aparece pausado', REST, look(partial))

  await emit(agentPauses(team))
  const paused = await call(readStatus)
  v(5, 'todos pausados: Agentes pausados com o glifo de pausa', PAUSED, look(paused))
  v(5, 'todos pausados: glifo parado e placeholder de repouso (pausa só informa)', { moving: false, placeholder: REST_PLACEHOLDER }, { moving: paused.moving, placeholder: paused.placeholder })

  await emit(agentState('ember', 'thinking'))
  const pausedWorking = await call(readStatus)
  v(5, 'pausado tem prioridade sobre Ember trabalhando', PAUSED, look(pausedWorking))

  await emit(agentPauses([]))
  const resumed = await call(readStatus)
  v(5, 'ao retomar: volta a Ember pensando', EMBER_THINKING, look(resumed))
}

async function scenarioUmAgente() {
  await openFresh()
  await emit(agentState('ember', 'thinking'))
  const thinking = await call(readStatus)
  v(6, 'um agente trabalhando: Ember · Pensando…', EMBER_THINKING, look(thinking))
  v(6, 'um agente trabalhando: glifo em movimento', true, thinking.moving)
  v(6, 'placeholder mira o agente trabalhando', 'Mensagem para @Ember', thinking.placeholder)

  await emit(agentState('ember', 'waiting'))
  const waiting = await call(readStatus)
  v(6, 'agente em espera conta como trabalhando', { ...EMBER_WAITING, moving: true }, { ...look(waiting), moving: waiting.moving })
}

async function scenarioDelegado() {
  const baseline = await openFresh()
  await emit(msg('user', 'ember', 'pedido delegado'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'vou pedir ao Vexa'))
  await emit(agentState('ember', 'waiting'))
  await emit(msg('ember', 'vexa', 'faça a parte X'))
  await emit(agentState('vexa', 'thinking'))
  const delegating = await call(readStatus)
  v(7, 'durante a delegação: Ember espera Vexa, que trabalha', 'Ember: Aguardando Vexa\nVexa: Pensando…', delegating.text)

  await emit(agentState('vexa', 'idle'))
  const vexa = await call(readStatus)
  v(7, 'Vexa terminou e Ember ainda espera: não é Pedido concluído', EMBER_WAITING, look(vexa))

  await emit(msg('vexa', 'ember', 'parte X feita'))
  await emit(agentState('ember', 'thinking'))
  const summarizing = await call(readStatus)
  v(7, 'Ember resume a resposta do Vexa: continua trabalhando', EMBER_THINKING, look(summarizing))
  v(8, 'delegação sem fim: sem timer da Concluído', baseline, summarizing.liveIntervals)

  await emit(msg('ember', 'user', 'resumo final'))
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(7, 'fim da delegação: Pedido concluído · tudo certo', DONE, look(concluded))
  v(7, 'fim da delegação: um timer a mais (Concluído)', baseline + 1, concluded.liveIntervals)
}

async function scenarioChipPreservaPlaceholder() {
  await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'pronto'))
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(9, 'pré-condição: Pedido concluído com placeholder de Concluído', { ...DONE, placeholder: 'Peça a próxima feature' }, { ...look(concluded), placeholder: concluded.placeholder })

  await moveMouse(await pointAt(PILL_EL))
  await clickAt(await pointAt(INPUT_EL))
  await typeText('@v')
  await press('Enter')
  const chose = await call(readStatus)
  v(9, 'escolher Vexa com @ durante a Concluído: o campo vira "@Vexa " e não há chip', { chip: null, value: '@Vexa ' }, { chip: chose.chip, value: chose.value })
  // Com rascunho no campo, o anel de decisão ocupa o lugar do glifo; o texto do estado não muda.
  v(9, 'com rascunho: o texto continua Pedido concluído e o anel de decisão cobre o glifo', { text: DONE.text, glyph: null }, { text: chose.text, glyph: chose.glyph })
}

function renderResult(startedAt, browserVersion, failed) {
  const lines = [
    '# Resultado · Etapa 10 · Estado do time e mascote na barra (003, 004)',
    '',
    `Gerado por \`e2e/estado.cdp.mjs\` em ${startedAt}. Ambiente: Vite dev em \`${APP_URL}\` e ${browserVersion} via CDP, viewport ${VIEWPORT.width}x${VIEWPORT.height}, tema claro. Eventos \`vokia://event\` emitidos pelo stub do IPC do Tauri, pelo mesmo handler de \`listen\` do app. Relógio real para o intervalo de Concluído.`,
    '',
    '## Critérios de aceite',
    '',
    '| # | Critério | Verificações | Resultado |',
    '|---|---|---|---|',
  ]
  for (const [criterio, texto] of Object.entries(CRITERIOS)) {
    const rows = results.filter((result) => String(result.criterio) === criterio)
    const passed = rows.filter((result) => result.passed).length
    lines.push(`| ${criterio} | ${texto} | ${passed} de ${rows.length} | ${rows.length > 0 && passed === rows.length ? 'PASSOU' : 'FALHOU'} |`)
  }
  lines.push('', '## Não verificado', '')
  for (const item of NOT_VERIFIED) lines.push(`- ${item}`)
  lines.push('', '## Observações', '')
  for (const observation of observations) lines.push(`- ${observation}`)
  lines.push('', '## Falhas', '')
  if (failed.length === 0) lines.push('Nenhuma.')
  for (const result of failed) {
    lines.push(`- c${result.criterio} · ${result.nome}`)
    lines.push(`  - esperado: ${JSON.stringify(result.esperado).slice(0, 300)}`)
    lines.push(`  - obtido: ${JSON.stringify(result.obtido).slice(0, 300)}`)
  }
  lines.push('', `Total: ${results.length - failed.length} de ${results.length} verificações PASSOU.`, '')
  return lines.join('\n')
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const { Browser: browserVersion } = await (await fetch(DEBUG_VERSION_URL)).json()
  const startedAt = new Date().toISOString()
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Page.enable')
    await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
    await setViewport(VIEWPORT)
    await scenarioErroEPrioridade()
    await scenarioConcluidoERepouso()
    await scenarioOutroAgenteInterrompeConcluido()
    await scenarioParalelo()
    await scenarioPausado()
    await scenarioUmAgente()
    await scenarioDelegado()
    await scenarioChipPreservaPlaceholder()
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed)
  writeFileSync(join(OUT_DIR, 'resumo.json'), JSON.stringify({ results, observations }, null, 2))
  writeFileSync(RESULT_PATH, renderResult(startedAt, browserVersion, failed))
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
