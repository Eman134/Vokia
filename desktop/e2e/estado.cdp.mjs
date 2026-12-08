import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { TEAM_LISTING_JS } from './time-fixture.mjs'

const CDP_PORT = process.env.ESTADO_CDP_PORT ?? '9222'
const APP_URL = process.env.ESTADO_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-estado'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-estado.md'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const EVENT_NAME = 'vokia://event'
const LISTENERS_EXPECTED = 2
// Repouso na página Conversas mostra o texto da tela aberta, não o do status (composerPlaceholder.ts); a tela padrão é #geral.
const REST_CONVERSAS_PLACEHOLDER = 'Mensagem para o time · #geral'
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
  4: 'Ember e Vexa ativos: 2 em paralelo e dois traços',
  5: 'fiveHour >= 90: Time pausado com anel stroke-danger',
  6: 'Um agente trabalhando: anel girando, sem mascote',
  7: 'Extra (pedido delegado): Pedido concluído só no fim da delegação',
  8: 'Extra (formas de falha): sem trabalho não há Pedido concluído; intervalo liberado',
  9: 'Extra (formas de falha): placeholder do chip de destinatário preservado',
}
const NOT_VERIFIED = [
  'Backend real: a ordem da mensagem final antes do Idle (orchestrator.rs:105-106) não foi executada pelo Rust. O E2E emite os eventos nessa ordem, mas sem o CLI.',
  'Respostas e delegação reais do Claude CLI (ask_agent, delegation): não exercitadas; os eventos são emitidos pelo stub.',
  'Uso real do plano: o plan-usage foi emitido pelo stub, não veio do CLI.',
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
      if (cmd === 'cli_problem') return Promise.resolve(null)
      if (cmd === 'list_agents') return Promise.resolve(${TEAM_LISTING_JS})
      if (cmd === 'check_connection') return Promise.resolve(true)
      if (cmd === 'get_settings') return Promise.resolve({ user_name: 'Estado E2E' })
      if (cmd === 'list_projects') return Promise.resolve([{ id: 1, name: 'estado-e2e', path: 'C:/estado-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }])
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

const msg = (from, to, text) => ({ type: 'message', from, to, text, time: Date.now() })
const agentState = (agent, state) => ({ type: 'agent-state', agent, state })
const failure = (message) => ({ type: 'error', message })
const planUsage = (percent) => ({
  type: 'plan-usage',
  fiveHour: { percent, resetsAt: Math.floor(Date.now() / 1000) + 3600 },
  sevenDay: { percent: 10, resetsAt: Math.floor(Date.now() / 1000) + 86400 },
})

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
  await waitUntil(`!!document.querySelector('form')`, LOAD_TIMEOUT_MS)
  const pill = await evaluate(`(() => { const box = document.querySelector('form').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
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

function readStatus() {
  const form = document.querySelector('form:has(input[role="combobox"])')
  const ring = form.querySelector('svg[aria-hidden="true"] circle:not(.stroke-line)')
  const chip = form.querySelector('span.bg-accent-soft')
  return {
    text: form.querySelector('span.flex-col > span.font-semibold').textContent.trim(),
    ring: ring ? ring.getAttribute('class') : null,
    spinning: form.querySelector('svg.animate-spin') !== null,
    dashes: form.querySelectorAll('[data-testid="agent-dash"] > span').length,
    placeholder: form.querySelector('input[role="combobox"]').placeholder,
    value: form.querySelector('input[role="combobox"]').value,
    chip: chip ? chip.childNodes[0].textContent.trim() : null,
    liveIntervals: window.__liveIntervals(),
  }
}

async function scenarioErroEPrioridade() {
  await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  const working = await call(readStatus)
  await emit(failure('falhou'))
  const errored = await call(readStatus)
  v(1, 'pré-condição: sem erro, Ember trabalhando', 'Ember trabalhando · um agente', working.text)
  v(1, 'erro e Ember trabalhando: texto de Erro', 'Algo quebrou · o último pedido falhou', errored.text)
  v(1, 'erro e Ember trabalhando: anel stroke-danger sem giro', { ring: 'stroke-danger', spinning: false }, { ring: errored.ring, spinning: errored.spinning })

  await emit(agentState('vexa', 'thinking'))
  const withVexa = await call(readStatus)
  observations.push(`dois agentes ativos com Erro: texto "${withVexa.text}", traços ${withVexa.dashes}, anel ${withVexa.ring}. Com dois agentes o anel não aparece, então a cor de Erro não é visível nesse modo.`)
  await emit(agentState('ember', 'idle'))
  await emit(agentState('vexa', 'idle'))
  const afterIdle = await call(readStatus)
  v(2, 'erro com agentes ocioso: Erro continua', 'Algo quebrou · o último pedido falhou', afterIdle.text)

  await emit(msg('user', 'ember', 'tenta de novo'))
  await emit(agentState('ember', 'thinking'))
  const newRequest = await call(readStatus)
  v(2, 'mensagem do usuário e novo trabalho: Erro continua', 'Algo quebrou · o último pedido falhou', newRequest.text)

  await emit(msg('ember', 'user', 'resposta'))
  const replied = await call(readStatus)
  v(2, 'próxima mensagem de agente tira o Erro (Ember ainda trabalhando)', 'Ember trabalhando · um agente', replied.text)

  await emit(agentState('ember', 'idle'))
  const done = await call(readStatus)
  v(2, 'depois da resposta e do Idle: Pedido concluído', 'Pedido concluído · tudo certo', done.text)
}

async function scenarioConcluidoERepouso() {
  const baseline = await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'pronto'))
  const startedAt = Date.now()
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(3, 'durante o intervalo: Pedido concluído · tudo certo', 'Pedido concluído · tudo certo', concluded.text)
  v(3, 'durante o intervalo: anel stroke-ok e placeholder de Concluído', { ring: 'stroke-ok', placeholder: 'Peça a próxima feature' }, { ring: concluded.ring, placeholder: concluded.placeholder })
  v(3, 'durante o intervalo: um timer a mais (Concluído)', baseline + 1, concluded.liveIntervals)

  await wait(DONE_MID_CHECK_MS - (Date.now() - startedAt))
  const midway = await call(readStatus)
  v(3, `aos ${DONE_MID_CHECK_MS / 1000} s ainda: Pedido concluído`, 'Pedido concluído · tudo certo', midway.text)

  const backToRest = await waitUntil(
    `document.querySelector('form:has(input[role="combobox"]) span.flex-col > span.font-semibold').textContent.trim() === 'Tudo em dia · nada rodando'`,
    DONE_WAIT_TIMEOUT_MS,
  )
  const elapsed = Date.now() - startedAt
  const rest = await call(readStatus)
  v(3, 'volta a Tudo em dia · nada rodando dentro do tempo limite', true, backToRest)
  v(3, 'após o intervalo: Tudo em dia · nada rodando', 'Tudo em dia · nada rodando', rest.text)
  v(3, 'após o intervalo: anel stroke-faint e placeholder de repouso da página Conversas', { ring: 'stroke-faint', placeholder: REST_CONVERSAS_PLACEHOLDER }, { ring: rest.ring, placeholder: rest.placeholder })
  v(3, 'volta ao repouso não antes de DONE_HOLD_MS', true, elapsed >= DONE_HOLD_MS)
  v(3, 'volta ao repouso em até DONE_HOLD_MS mais a tolerância', true, elapsed <= DONE_HOLD_MS + DONE_TOLERANCE_MS)
  observations.push(`tempo até o repouso: ${elapsed} ms após o Idle (DONE_HOLD_MS ${DONE_HOLD_MS} ms)`)
  v(8, 'repouso libera o timer da Concluído', baseline, rest.liveIntervals)

  await emit(msg('user', 'ember', 'nova'))
  await emit(agentState('ember', 'idle'))
  const noWork = await call(readStatus)
  v(8, 'Idle sem nova resposta de agente não mostra Pedido concluído', 'Tudo em dia · nada rodando', noWork.text)
}

async function scenarioOutroAgenteInterrompeConcluido() {
  const baseline = await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'pronto'))
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(8, 'pré-condição: Pedido concluído antes do novo pedido', 'Pedido concluído · tudo certo', concluded.text)

  await emit(msg('user', 'ember', 'novo pedido'))
  await emit(agentState('ember', 'thinking'))
  const interrupted = await call(readStatus)
  v(3, 'outro agente começa e encerra a Concluído: Ember trabalhando', 'Ember trabalhando · um agente', interrupted.text)
  v(8, 'o novo trabalho libera o timer da Concluído', baseline, interrupted.liveIntervals)
}

async function scenarioParalelo() {
  await openFresh()
  await emit(agentState('ember', 'thinking'))
  await emit(agentState('vexa', 'thinking'))
  const parallel = await call(readStatus)
  v(4, 'Ember e Vexa ativos: 2 em paralelo', '2 em paralelo · várias coisas ao mesmo tempo', parallel.text)
  v(4, 'Ember e Vexa ativos: dois traços e sem anel', { dashes: 2, ring: null }, { dashes: parallel.dashes, ring: parallel.ring })
  v(4, 'Ember e Vexa ativos: placeholder do modo paralelo', 'Peça algo e escolha o projeto', parallel.placeholder)
  await emit(agentState('kairo', 'thinking'))
  const three = await call(readStatus)
  v(4, 'Ember, Vexa e Kairo ativos (Kairo sem estado prévio): 3 em paralelo', '3 em paralelo · várias coisas ao mesmo tempo', three.text)
  v(4, 'Ember, Vexa e Kairo ativos: três traços e sem anel', { dashes: 3, ring: null }, { dashes: three.dashes, ring: three.ring })
  await emit(agentState('sentry', 'waiting'))
  await emit(agentState('oracle', 'thinking'))
  const five = await call(readStatus)
  v(4, 'os cinco agentes ativos: 5 em paralelo', '5 em paralelo · várias coisas ao mesmo tempo', five.text)
  v(4, 'os cinco agentes ativos: cinco traços', 5, five.dashes)
  for (const agent of ['ember', 'vexa', 'kairo', 'sentry', 'oracle']) await emit(agentState(agent, 'idle'))
  const rest = await call(readStatus)
  v(4, 'os cinco agentes livres: sem traços e com anel', { dashes: 0, ring: 'stroke-faint' }, { dashes: rest.dashes, ring: rest.ring })
}

async function scenarioPausado() {
  await openFresh()
  const noData = await call(readStatus)
  v(5, 'fiveHour nulo (sem dados) não pausa', { text: 'Tudo em dia · nada rodando', ring: 'stroke-faint' }, { text: noData.text, ring: noData.ring })

  await emit(planUsage(89))
  const below = await call(readStatus)
  v(5, 'fiveHour 89 não pausa (limite é 90)', 'Tudo em dia · nada rodando', below.text)

  await emit(planUsage(92))
  const paused = await call(readStatus)
  v(5, 'fiveHour 92: Time pausado com anel stroke-danger', { text: 'Time pausado · retome pela barra', ring: 'stroke-danger' }, { text: paused.text, ring: paused.ring })
  v(5, 'pausado: placeholder de repouso (pausa só informa)', 'Peça algo ao projeto ou mencione @alguém', paused.placeholder)
  await evaluate(`document.querySelector('aside button[aria-label="Abrir conversa de Vexa"]')?.click()`)
  await wait(RENDER_WAIT_MS)
  const pausedOnAgentScreen = await call(readStatus)
  v(5, 'pausado na tela do Vexa: o placeholder do status vence "Mensagem para Vexa"', 'Peça algo ao projeto ou mencione @alguém', pausedOnAgentScreen.placeholder)

  await emit(agentState('ember', 'thinking'))
  const pausedWorking = await call(readStatus)
  v(5, 'pausado tem prioridade sobre Ember trabalhando', 'Time pausado · retome pela barra', pausedWorking.text)

  await emit(planUsage(50))
  const resumed = await call(readStatus)
  v(5, 'uso abaixo de 90: volta a Ember trabalhando', 'Ember trabalhando · um agente', resumed.text)
}

async function scenarioUmAgente() {
  await openFresh()
  await emit(agentState('ember', 'thinking'))
  const thinking = await call(readStatus)
  v(6, 'um agente trabalhando: Ember trabalhando · um agente', 'Ember trabalhando · um agente', thinking.text)
  v(6, 'um agente trabalhando: anel girando e stroke-ok', { spinning: true, ring: 'stroke-ok' }, { spinning: thinking.spinning, ring: thinking.ring })
  v(6, 'placeholder mira o agente trabalhando', 'Mensagem para @Ember', thinking.placeholder)

  await emit(agentState('ember', 'waiting'))
  const waiting = await call(readStatus)
  v(6, 'agente em espera conta como trabalhando', { text: 'Ember trabalhando · um agente', spinning: true }, { text: waiting.text, spinning: waiting.spinning })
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
  v(7, 'durante a delegação: 2 em paralelo', '2 em paralelo · várias coisas ao mesmo tempo', delegating.text)

  await emit(agentState('vexa', 'idle'))
  const vexa = await call(readStatus)
  v(7, 'Vexa terminou e Ember ainda espera: não é Pedido concluído', 'Ember trabalhando · um agente', vexa.text)

  await emit(msg('vexa', 'ember', 'parte X feita'))
  await emit(agentState('ember', 'thinking'))
  const summarizing = await call(readStatus)
  v(7, 'Ember resume a resposta do Vexa: continua trabalhando', 'Ember trabalhando · um agente', summarizing.text)
  v(8, 'delegação sem fim: sem timer da Concluído', baseline, summarizing.liveIntervals)

  await emit(msg('ember', 'user', 'resumo final'))
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(7, 'fim da delegação: Pedido concluído · tudo certo', 'Pedido concluído · tudo certo', concluded.text)
  v(7, 'fim da delegação: um timer a mais (Concluído)', baseline + 1, concluded.liveIntervals)
}

async function scenarioChipPreservaPlaceholder() {
  await openFresh()
  await emit(msg('user', 'ember', 'pedido'))
  await emit(agentState('ember', 'thinking'))
  await emit(msg('ember', 'user', 'pronto'))
  await emit(agentState('ember', 'idle'))
  const concluded = await call(readStatus)
  v(9, 'pré-condição: Pedido concluído com placeholder de Concluído', { text: 'Pedido concluído · tudo certo', placeholder: 'Peça a próxima feature' }, { text: concluded.text, placeholder: concluded.placeholder })

  await moveMouse(await pointAt(PILL_EL))
  await clickAt(await pointAt(INPUT_EL))
  await typeText('@d')
  await press('Enter')
  const chose = await call(readStatus)
  v(9, 'escolher Vexa com @ durante a Concluído: o campo vira "@Vexa " e não há chip', { chip: null, value: '@Vexa ' }, { chip: chose.chip, value: chose.value })
  v(9, 'status continua Pedido concluído com o chip', 'Pedido concluído · tudo certo', chose.text)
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
