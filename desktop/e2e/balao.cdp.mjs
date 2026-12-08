import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const CDP_PORT = process.env.BALAO_CDP_PORT ?? '9333'
const APP_URL = process.env.BALAO_APP_URL ?? 'http://localhost:4183/'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-balao'
const VIEWPORT = { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false }
const MOMENT_TIMEOUT_MS = 8000
const CONFIRM_VISIBLE_MS = 2000
const TIMING_TOLERANCE_MS = 800
const POLL_MS = 100
const SETTLE_MS = 200
const RELOAD_SETTLE_MS = 800
const READY_TIMEOUT_MS = 15000
const KEY_ESCAPE = { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 }
const SOURCES = ['conversa', 'codigo', 'chat', 'grafo', 'uso do plano']
// Instrumentação antes de qualquer script: conta ouvintes de keydown na janela pelo nome da função.
const LISTENER_TRACKER = `(() => {
  const tracked = new Map()
  const addOriginal = EventTarget.prototype.addEventListener
  const removeOriginal = EventTarget.prototype.removeEventListener
  EventTarget.prototype.addEventListener = function (type, listener, options) {
    if (this === window && type === 'keydown' && typeof listener === 'function') {
      if (!tracked.has(listener.name)) tracked.set(listener.name, new Set())
      tracked.get(listener.name).add(listener)
    }
    return addOriginal.call(this, type, listener, options)
  }
  EventTarget.prototype.removeEventListener = function (type, listener, options) {
    if (this === window && type === 'keydown' && typeof listener === 'function') {
      tracked.get(listener.name)?.delete(listener)
    }
    return removeOriginal.call(this, type, listener, options)
  }
  window.__keydownListeners = (name) => tracked.get(name)?.size ?? 0
})()`

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
const observations = []
const runtimeErrors = []
let send

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
}

function observe(name, value) {
  observations.push({ name, value })
}

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page' && item.url === 'about:blank') ?? targets.find((item) => item.type === 'page')
  if (!target) {
    throw new Error(`nenhuma página no CDP ${DEBUG_LIST_URL} (suba o Edge com --remote-debugging-port=${CDP_PORT})`)
  }
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    if (message.method === 'Runtime.exceptionThrown') {
      runtimeErrors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text)
    }
    if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
      runtimeErrors.push(`console.error: ${message.params.args.map((arg) => arg.value ?? arg.description).join(' ')}`)
    }
  })
  return socket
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

// Cada função de página é serializada e roda dentro do WebView: não pode usar constantes do Node.
function pageRun(fn, ...args) {
  return evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)
}

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...KEY_ESCAPE })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...KEY_ESCAPE })
  await wait(SETTLE_MS)
}

async function clickBalloonButton(label) {
  const rect = await pageRun(pageBalloonButtonRect, label)
  if (rect === null) {
    throw new Error(`botão "${label}" não está no balão visível`)
  }
  const mouse = { x: rect.cx, y: rect.cy, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

function pageBalloonButtonRect(label) {
  const button = [...document.querySelectorAll('[role="status"] button')].find((item) => item.textContent.trim() === label)
  if (button === undefined) return null
  const box = button.getBoundingClientRect()
  return { cx: box.left + box.width / 2, cy: box.top + box.height / 2 }
}

async function reloadApp() {
  await send('Page.navigate', { url: APP_URL })
  await wait(RELOAD_SETTLE_MS)
  const deadline = Date.now() + READY_TIMEOUT_MS
  while (!(await pageRun(pageBarReady))) {
    if (Date.now() > deadline) {
      throw new Error('barra da conversa não apareceu (app não carregou no vite de teste)')
    }
    await wait(200)
  }
  await pageRun(pageInstallHelpers)
}

function pageBarReady() {
  return Boolean(document.querySelector('#app')?.__vue_app__) && document.querySelector('input[role="combobox"]') !== null
}

// Expõe o store da mesma instância de Pinia do app (mesmo módulo que o Balloon.vue importa).
async function pageInstallHelpers() {
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia
  const { useBalloons } = await import('/src/features/balloon/useBalloons.ts')
  const store = useBalloons(pinia)
  const toItem = (spec) => ({
    id: spec.id,
    kind: spec.kind,
    source: spec.source,
    title: spec.title,
    text: spec.text,
    actions: spec.actions.map((action) => ({
      id: action.id,
      label: action.label,
      primary: action.primary,
      disabled: action.disabled,
      ...(action.returns === undefined ? {} : { run: () => action.returns }),
    })),
  })
  window.__balloon = {
    store,
    enqueue: (spec) => store.enqueue(toItem(spec)),
    setPanelOpen: (open) => store.setPanelOpen(open),
    state: () => ({
      current: store.current?.id ?? null,
      queue: store.queue.map((item) => item.id),
      suggestions: store.suggestions.map((item) => item.id),
      panelOpen: store.panelOpen,
      confirmation: store.confirmation,
      visible: [...document.querySelectorAll('[role="status"]')]
        .filter((el) => el.textContent.trim() !== '')
        .map((el) => ({ source: el.querySelector('p')?.textContent.trim() ?? null, sourceClass: el.querySelector('p')?.className ?? null, text: el.textContent.trim(), buttons: el.querySelectorAll('button').length })),
    }),
  }
}

const state = () => pageRun(() => window.__balloon.state())
const enqueue = (spec) => pageRun((item) => window.__balloon.enqueue(item), spec)
const setPanel = (open) => pageRun((value) => window.__balloon.setPanelOpen(value), open)
const keydownCount = (name) => pageRun((fn) => window.__keydownListeners(fn), name)

async function pollUntil(predicate, timeoutMs) {
  const start = Date.now()
  while (Date.now() - start < timeoutMs) {
    const current = await state()
    if (predicate(current)) {
      return { ok: true, elapsed: Date.now() - start, state: current }
    }
    await wait(POLL_MS)
  }
  return { ok: false, elapsed: Date.now() - start, state: await state() }
}

const visibleTitles = (current) => current.visible.map((item) => item.text)

function moment(id, title, extra = {}) {
  return { id, kind: 'moment', source: 'conversa', title, actions: [{ id: 'ok', label: 'Ok' }], ...extra }
}

function limit(id, title, extra = {}) {
  return { id, kind: 'limit', source: 'uso do plano', title, text: 'Plano em 90%', actions: [{ id: 'agora-nao', label: 'Agora não' }], ...extra }
}

function request(id, title, extra = {}) {
  return { id, kind: 'request', source: 'chat', title, actions: [{ id: 'responder', label: 'Responder', primary: true }], ...extra }
}

async function scenarioQueueAndSaving() {
  const scenario = 'Fila de um balão por vez'
  await reloadApp()
  await enqueue(moment('m1', 'Momento um'))
  await wait(SETTLE_MS)
  await enqueue(limit('l1', 'Limite um'))
  await enqueue(request('r1', 'Pedido um'))
  const first = await state()
  check(scenario, 'com o momento aberto, novos itens entram na fila e não aparecem', first.current === 'm1' && JSON.stringify(first.queue) === '["l1","r1"]' && visibleTitles(first).length === 1 && visibleTitles(first)[0].includes('Momento um'), first)

  await enqueue(limit('l1', 'Limite um'))
  await enqueue(moment('m1', 'Momento um'))
  const duplicates = await state()
  check(scenario, 'id repetido (na fila e no atual) é ignorado', JSON.stringify(duplicates.queue) === '["l1","r1"]' && duplicates.current === 'm1', duplicates)

  await pressEscape()
  const second = await state()
  check(scenario, 'Esc no momento: o próximo da fila vira atual, só um balão visível', second.current === 'l1' && second.visible.length === 1 && second.visible[0].text.includes('Limite um'), second)

  await clickBalloonButton('Agora não')
  const third = await state()
  check(scenario, '"Agora não" fecha o limite e o pedido vira atual', third.current === 'r1' && third.visible.length === 1 && third.visible[0].text.includes('Pedido um'), third)

  await pressEscape()
  const empty = await state()
  check(scenario, 'Esc no pedido esvazia a fila e a tela sem balão', empty.current === null && empty.queue.length === 0 && empty.visible.length === 0, empty)
  check(scenario, 'fechar por Esc ou "Agora não" não grava nada em sugestões (sugestões só vêm de momento sem resposta)', empty.suggestions.length === 0, empty.suggestions)
  observe('após Esc e "Agora não" a fila fica vazia e sugestões continuam vazias', JSON.stringify(empty))
}

async function scenarioTimeoutOnlyForMoments() {
  const scenario = 'Timer de 8 s só para momento'
  await reloadApp()
  const startedAt = Date.now()
  await enqueue(moment('m2', 'Momento dois'))
  const shown = await pollUntil((current) => current.current === 'm2', 1000)
  check(scenario, 'momento aparece com origem "conversa"', shown.ok && shown.state.visible[0].source === 'conversa', shown.state)

  const gone = await pollUntil((current) => current.current === null, MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS * 2)
  const elapsed = Date.now() - startedAt
  check(scenario, `momento sem resposta some em ${MOMENT_TIMEOUT_MS} ms (±${TIMING_TOLERANCE_MS} ms)`, gone.ok && elapsed >= MOMENT_TIMEOUT_MS - TIMING_TOLERANCE_MS && elapsed <= MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS, {
    elapsedMs: elapsed,
  })
  const afterTimeout = await state()
  check(scenario, 'o momento expirado está em sugestões (lista em memória)', JSON.stringify(afterTimeout.suggestions) === '["m2"]', afterTimeout.suggestions)
  const persisted = await pageRun(pageStoredBalloonKeys)
  check(scenario, 'nada de sugestões foi guardado em localStorage/sessionStorage', persisted.length === 0, persisted)

  await enqueue(limit('l2', 'Limite dois'))
  await wait(MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS)
  const limitState = await state()
  check(scenario, 'balão de limite não expira por timer (ainda visível após 8 s)', limitState.current === 'l2' && limitState.visible.length === 1, limitState)
  await pressEscape()

  await enqueue(request('r2', 'Pedido dois'))
  await wait(MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS)
  const requestState = await state()
  check(scenario, 'balão de pedido não expira por timer (ainda visível após 8 s)', requestState.current === 'r2' && requestState.visible.length === 1, requestState)
  check(scenario, 'limite e pedido não entram em sugestões', JSON.stringify(requestState.suggestions) === '["m2"]', requestState.suggestions)
  await pressEscape()
}

function pageStoredBalloonKeys() {
  const keys = [...Object.keys(localStorage), ...Object.keys(sessionStorage)]
  return keys.filter((key) => /balo|sugest|suggest|balloon/i.test(key))
}

async function scenarioConfirmation() {
  const scenario = 'Confirmação após ação com retorno'
  await reloadApp()
  await enqueue(moment('g1', 'Guardar esta mensagem?', { actions: [{ id: 'guardar', label: 'Guardar', primary: true, returns: 'Guardado' }] }))
  await wait(SETTLE_MS)
  const startedAt = Date.now()
  await clickBalloonButton('Guardar')
  const confirming = await state()
  check(scenario, 'após a ação com retorno, mostra "✓ Guardado" e não mostra mais botões', confirming.confirmation === '✓ Guardado' && confirming.visible.length === 1 && confirming.visible[0].buttons === 0 && confirming.visible[0].text.endsWith('✓ Guardado'), confirming)

  const closed = await pollUntil((current) => current.current === null, CONFIRM_VISIBLE_MS + TIMING_TOLERANCE_MS * 2)
  const elapsed = Date.now() - startedAt
  check(scenario, `confirmação some em ${CONFIRM_VISIBLE_MS} ms (±${TIMING_TOLERANCE_MS} ms) e volta a sem balão`, closed.ok && elapsed >= CONFIRM_VISIBLE_MS - TIMING_TOLERANCE_MS && elapsed <= CONFIRM_VISIBLE_MS + TIMING_TOLERANCE_MS && closed.state.visible.length === 0, {
    elapsedMs: elapsed,
    visible: closed.state.visible,
  })
  await wait(MOMENT_TIMEOUT_MS)
  const afterWait = await state()
  check(scenario, 'ação executada cancela o timer do momento: nada vai para sugestões depois', afterWait.suggestions.length === 0 && afterWait.current === null, afterWait)
}

async function scenarioOriginOnEveryBalloon() {
  const scenario = 'Origem visível em todo balão'
  await reloadApp()
  for (const [index, source] of SOURCES.entries()) {
    await enqueue({ id: `o${index}`, kind: 'limit', source, title: `Origem ${source}`, actions: [{ id: 'agora-nao', label: 'Agora não' }] })
    const shown = await pollUntil((current) => current.current === `o${index}`, 1000)
    const origin = shown.state.visible[0]
    check(scenario, `origem "${source}" aparece como texto pequeno e muted`, shown.ok && origin.source === source && origin.sourceClass.includes('text-tiny') && origin.sourceClass.includes('text-muted'), origin)
    await pressEscape()
  }
}

async function scenarioEscAndRecovery() {
  const scenario = 'Fechar por Esc não bloqueia a sessão'
  await reloadApp()
  await enqueue(limit('e1', 'Esc um'))
  await enqueue(limit('e2', 'Esc dois'))
  await pressEscape()
  const second = await state()
  check(scenario, 'Esc no primeiro mostra o segundo', second.current === 'e2' && second.visible[0].text.includes('Esc dois'), second)
  await pressEscape()
  await enqueue(request('e3', 'Esc três'))
  const third = await state()
  check(scenario, 'depois de fechar tudo, o próximo enfileirado aparece normalmente', third.current === 'e3' && third.visible[0].text.includes('Esc três'), third)
  await pressEscape()
}

async function scenarioPanelOpen() {
  const scenario = 'Painel aberto esconde balões sem perder a fila'
  await reloadApp()
  await enqueue(moment('p1', 'Momento painel'))
  await enqueue(limit('p2', 'Limite painel'))
  await wait(SETTLE_MS)
  await setPanel(true)
  const hidden = await state()
  check(scenario, 'com o painel aberto nenhum balão aparece (nem o atual)', hidden.visible.length === 0 && hidden.panelOpen === true, hidden)
  check(scenario, 'o atual volta ao início da fila sem se perder', hidden.current === null && JSON.stringify(hidden.queue) === '["p1","p2"]', hidden)

  await enqueue(request('p3', 'Pedido painel'))
  const hiddenEnqueue = await state()
  check(scenario, 'item enfileirado com painel aberto segue escondido', hiddenEnqueue.visible.length === 0 && hiddenEnqueue.queue.length === 3, hiddenEnqueue)

  await wait(MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS)
  const noTimer = await state()
  check(scenario, 'timer do momento não dispara com o painel aberto (nada em sugestões)', noTimer.suggestions.length === 0 && noTimer.queue.length === 3, noTimer)

  await setPanel(false)
  const back = await state()
  check(scenario, 'ao fechar o painel, o balão volta (o primeiro da fila)', back.current === 'p1' && back.visible.length === 1 && back.visible[0].text.includes('Momento painel') && back.panelOpen === false, back)
  await pressEscape()
  await pressEscape()
  await pressEscape()
}

async function scenarioDuplicateAndTimers() {
  const scenario = 'Falhas: timer antigo e itens duplicados'
  await reloadApp()
  await enqueue(moment('t5', 'Momento cinco'))
  await wait(3000)
  await pressEscape()
  await enqueue(moment('t6', 'Momento seis'))
  const startedNew = Date.now()
  await wait(5000)
  const midway = await state()
  check(scenario, 'timer do balão fechado não derruba o novo: o novo segue visível após 5 s', midway.current === 't6' && midway.visible.length === 1, midway)
  const gone = await pollUntil((current) => current.current === null, MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS * 2)
  const elapsedNew = Date.now() - startedNew
  check(scenario, `o novo momento some 8 s depois de aparecer (±${TIMING_TOLERANCE_MS} ms)`, gone.ok && elapsedNew >= MOMENT_TIMEOUT_MS - TIMING_TOLERANCE_MS && elapsedNew <= MOMENT_TIMEOUT_MS + TIMING_TOLERANCE_MS, { elapsedNewMs: elapsedNew })
  const after = await state()
  check(scenario, 'o momento fechado por Esc não foi para sugestões; só o expirado foi', JSON.stringify(after.suggestions) === '["t6"]', after.suggestions)

  await enqueue(limit('d1', 'Duplicado'))
  await enqueue(limit('d1', 'Duplicado'))
  await enqueue(request('d2', 'Duplicado dois'))
  await enqueue(request('d2', 'Duplicado dois'))
  const dup = await state()
  check(scenario, 'item com mesmo id não entra duas vezes na fila', dup.current === 'd1' && JSON.stringify(dup.queue) === '["d2"]', dup)
  await pressEscape()
  await pressEscape()
}

async function scenarioEscListenerLifecycle() {
  const scenario = 'Listener de Esc sem vazamento'
  await reloadApp()
  // PanelShell e PinnedProject também registram um `onKeydown` na janela: a contagem por nome é relativa à base com o balão do app.
  const single = await keydownCount('onKeydown')
  check(scenario, 'a base tem ao menos o ouvinte do balão do app', single >= 1, { listeners: single })
  await pageRun(pageMountSecondBalloon)
  const doubled = await keydownCount('onKeydown')
  check(scenario, 'montar outra instância registra mais um ouvinte', doubled === single + 1, { base: single, listeners: doubled })
  await pageRun(pageUnmountSecondBalloon)
  const afterUnmount = await keydownCount('onKeydown')
  check(scenario, 'desmontar a instância remove o ouvinte dela (volta à base)', afterUnmount === single, { base: single, listeners: afterUnmount })
}

async function pageMountSecondBalloon() {
  const vue = await import('/node_modules/.vite/deps/vue.js')
  const module = await import('/src/features/balloon/Balloon.vue')
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia
  const host = document.createElement('div')
  host.style.cssText = 'position:fixed;left:0;top:0;width:0;height:0;overflow:hidden'
  document.body.append(host)
  const app = vue.createApp({ render: () => vue.h(module.default) })
  app.use(pinia)
  app.mount(host)
  window.__secondBalloon = { app, host }
}

function pageUnmountSecondBalloon() {
  window.__secondBalloon.app.unmount()
  window.__secondBalloon.host.remove()
  delete window.__secondBalloon
}

async function runScenario(scenario, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, 'cenário roda até o fim', false, error.message)
  }
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: VIEWPORT.width, height: VIEWPORT.height, scale: 1 } })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Runtime.enable')
    await send('Page.enable')
    await send('Emulation.setDeviceMetricsOverride', VIEWPORT)
    await send('Page.addScriptToEvaluateOnNewDocument', { source: LISTENER_TRACKER })
    await runScenario('Fila de um balão por vez', scenarioQueueAndSaving)
    await runScenario('Timer de 8 s só para momento', scenarioTimeoutOnlyForMoments)
    await runScenario('Confirmação após ação com retorno', scenarioConfirmation)
    await runScenario('Origem visível em todo balão', scenarioOriginOnEveryBalloon)
    await runScenario('Fechar por Esc não bloqueia a sessão', scenarioEscAndRecovery)
    await runScenario('Painel aberto esconde balões sem perder a fila', scenarioPanelOpen)
    await runScenario('Falhas: timer antigo e itens duplicados', scenarioDuplicateAndTimers)
    await runScenario('Listener de Esc sem vazamento', scenarioEscListenerLifecycle)
    check('erros de runtime', 'nenhuma exceção ou console.error durante todo o roteiro', runtimeErrors.length === 0, runtimeErrors.slice(0, 5))
    observe('ambiente', `build de teste (e2e/vite.telas.config.ts) em ${APP_URL}, Edge headless via CDP ${CDP_PORT}, mocks @tauri-apps`)
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify({ checks: results, observacoes: observations, erros: runtimeErrors }, null, 2))
  for (const result of results) {
    console.log(`${result.passed ? 'PASSOU' : 'FALHOU'} | ${result.scenario} | ${result.name} | ${JSON.stringify(result.detail)}`)
  }
  for (const observation of observations) {
    console.log(`OBSERVAÇÃO | ${observation.name} | ${observation.value}`)
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
