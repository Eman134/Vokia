import { writeFileSync } from 'node:fs'

const CDP_PORT = process.env.TELAS_CDP_PORT ?? '9222'
const APP_URL = process.env.TELAS_APP_URL ?? 'http://localhost:4180/'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-telas-sistema.md'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const EVENT_NAME = 'vokia://event'
const SPLASH_TEXT = 'Conectando Claude Code…'
const CLI_TITLE = 'Claude Code não encontrado'
const RECHECK_LABEL = 'Verificar de novo'
const EMPTY_TITLE = 'Nenhuma mensagem ainda.'
const UPDATE_TITLE = 'Nova versão disponível'
const UPDATE_READY_TITLE = 'Versão 1.1.0 pronta'
const RESTART_LABEL = 'Reiniciar'
const INSTALL_LABEL = 'Atualizar agora'
const STARTUP_ERROR_PREFIX = 'Não foi possível iniciar a Vokia'
const READY_WAIT_MS = 800
const SETTLE_MS = 500
const RENDER_WAIT_MS = 200
const WAIT_TIMEOUT_MS = 8000
const POLL_MS = 50
const CLICK_SETTLE_MS = 400
const INPUT_SELECTOR = 'form input[role="combobox"]'
const FEED_EL = `document.querySelector('section.overflow-y-auto')`

const CRITERIOS = {
  1: 'Splash: assinatura e "Conectando Claude Code…" enquanto a CLI é checada; some ao fim da checagem',
  2: 'Atualização pronta: "Versão X pronta", "instala quando reiniciar" e Reiniciar; Reiniciar relança',
  3: 'Vazio: sem mensagens, bloco com "Peça a primeira na barra de ação."; some com mensagem',
  4: 'CLI ausente: título, instrução, motivo e comando; Verificar de novo reconsulta e muda a tela',
  5: 'Extra (forma de falha): erro de verificação não aparece como "Claude Code não encontrado"',
  6: 'Extra (forma de falha): Verificar de novo não duplica o listener do time',
  7: 'Extra (forma de falha): atualização pronta não reinicia sozinha',
}
const NOT_VERIFIED = [
  'PATH real: a ausência da CLI foi simulada pelo mock de cli_problem (telas-mock/core.mjs). O PATH do sistema não foi alterado nem consultado.',
  'Atualização real: download, install e assinatura do plugin não rodaram. O plugin foi substituído por mock no build de teste (plugin:updater|check, download e install).',
  'Reiniciar real: a chamada plugin:process|restart foi registrada pelo mock (telas-mock/process.mjs); o relançamento do app não foi observado.',
  'Erro de rede real na verificação: simulado pela rejeição do mock de cli_problem.',
  'Splash por captura de velocidade: o splash foi segurado por uma promessa (determinístico), não medido em tempo real.',
  'Runtime Tauri real e build de release: não executados; o build de teste troca os módulos @tauri-apps/* por mocks (e2e/telas-mock). Viewport único 1440x900 e tema claro.',
]

const results = []
let send

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const v = (criterio, nome, esperado, obtido) => {
  const passed = JSON.stringify(esperado) === JSON.stringify(obtido)
  results.push({ criterio, nome, passed, esperado, obtido })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${criterio} | ${nome} | esperado ${JSON.stringify(esperado)} | obtido ${JSON.stringify(obtido)}`)
}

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

async function waitUntil(expression, timeoutMs = WAIT_TIMEOUT_MS) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    if (await evaluate(expression)) return true
    await wait(POLL_MS)
  }
  return false
}

const bodyHas = (text) => `document.body.innerText.includes(${JSON.stringify(text)})`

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

async function clickButton(label) {
  const point = await pointAt(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`)
  if (point === null) throw new Error(`botão não encontrado: ${label}`)
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(CLICK_SETTLE_MS)
}

async function emit(event) {
  await evaluate(`window.__emitVokiaEvent(${JSON.stringify(event)})`)
  await wait(RENDER_WAIT_MS)
}

const ipcCount = (cmd) => evaluate(`window.__IPC_LOG__.filter((call) => call.cmd === ${JSON.stringify(cmd)}).length`)
const vokiaListenCount = () =>
  evaluate(`window.__IPC_LOG__.filter((call) => call.cmd === 'plugin:event|listen' && call.args.event === '${EVENT_NAME}').length`)

async function openFresh(cliMode, updateMode) {
  await send('Page.navigate', { url: APP_URL })
  await wait(READY_WAIT_MS)
  await evaluate(`sessionStorage.setItem('__cli_mode', ${JSON.stringify(cliMode)}); sessionStorage.setItem('__update', ${JSON.stringify(updateMode)})`)
  const navigation = await send('Page.navigate', { url: APP_URL })
  if (navigation.errorText) throw new Error(`falha ao abrir ${APP_URL}: ${navigation.errorText}`)
  await waitUntil(`document.readyState === 'complete'`)
  await wait(SETTLE_MS)
}

async function scenarioSplash() {
  await openFresh('deferred', 'no')
  const splashShown = await waitUntil(bodyHas(SPLASH_TEXT))
  const held = await call(readSplash)
  v(1, 'splash aparece enquanto a CLI é checada', true, splashShown)
  v(1, 'splash mostra "Conectando Claude Code…" e a assinatura', { text: SPLASH_TEXT, signature: true }, { text: held.text, signature: held.signature })
  v(1, 'splash segura: sem app e sem tela de CLI ausente', { app: false, cliScreen: false }, { app: held.app, cliScreen: held.cliScreen })

  await evaluate('window.__releaseCli()')
  const appShown = await waitUntil(`document.querySelector('${INPUT_SELECTOR}') !== null`)
  const after = await call(readSplash)
  v(1, 'após a checagem o app aparece e o splash some', { app: true, splash: false }, { app: appShown, splash: after.splashVisible })
}

function readSplash() {
  const main = document.querySelector('main')
  const text = main ? [...main.querySelectorAll('p')].map((p) => p.textContent.trim()).find((t) => t.includes('Conectando')) ?? null : null
  return {
    text,
    signature: main !== null && main.querySelector('svg') !== null,
    splashVisible: document.body.innerText.includes('Conectando Claude Code'),
    app: document.querySelector('form input[role="combobox"]') !== null,
    cliScreen: document.body.innerText.includes('Claude Code não encontrado'),
  }
}

function readCliScreen() {
  const title = [...document.querySelectorAll('h1')].find((h) => h.textContent.trim() === 'Claude Code não encontrado')
  const screen = title?.closest('main') ?? null
  const code = screen?.querySelector('code')?.textContent.trim() ?? null
  return {
    title: title?.textContent.trim() ?? null,
    help: screen?.innerText.includes('Instale a CLI e faça login nela. A Vokia não guarda seu login.') ?? false,
    reason: screen?.innerText.includes('Não encontrei o comando claude no PATH.') ?? false,
    command: code,
    button: [...(screen?.querySelectorAll('button') ?? [])].some((b) => b.textContent.trim() === 'Verificar de novo'),
    app: document.querySelector('form input[role="combobox"]') !== null,
  }
}

async function scenarioCliAusente() {
  await openFresh('missing', 'no')
  const shown = await waitUntil(bodyHas(CLI_TITLE))
  const screen = await call(readCliScreen)
  v(4, 'tela de CLI ausente aparece', true, shown)
  v(4, 'mostra título, instrução, motivo, comando e Verificar de novo', { title: CLI_TITLE, help: true, reason: true, command: 'npm install -g @anthropic-ai/claude-code', button: true }, { title: screen.title, help: screen.help, reason: screen.reason, command: screen.command, button: screen.button })
  const listensMissing = await vokiaListenCount()
  const checksBefore = await ipcCount('cli_problem')

  await clickButton(RECHECK_LABEL)
  const stillMissing = await call(readCliScreen)
  v(4, 'Verificar de novo com a CLI ainda ausente mantém a tela', { title: CLI_TITLE, app: false }, { title: stillMissing.title, app: stillMissing.app })
  v(6, 'Verificar de novo sem CLI não registra listener do time', listensMissing, await vokiaListenCount())

  await evaluate(`sessionStorage.setItem('__cli_mode', 'ok')`)
  await clickButton(RECHECK_LABEL)
  const appShown = await waitUntil(`document.querySelector('${INPUT_SELECTOR}') !== null`)
  v(4, 'Verificar de novo com a CLI instalada muda para o app', true, appShown)
  v(4, 'Verificar de novo reconsulta a CLI', true, (await ipcCount('cli_problem')) > checksBefore)
  v(6, 'Verificar de novo com CLI instalada registra um listener do time (total: usage + time)', listensMissing + 1, await vokiaListenCount())
}

async function scenarioErroDeVerificacao() {
  await openFresh('reject', 'no')
  const shown = await waitUntil(bodyHas(STARTUP_ERROR_PREFIX))
  const body = await evaluate(`document.body.innerText`)
  v(5, 'falha da verificação mostra o erro de inicialização', true, shown)
  v(5, 'falha da verificação não aparece como CLI ausente', false, body.includes(CLI_TITLE))
}

async function scenarioVazio() {
  await openFresh('ok', 'no')
  await waitUntil(`document.querySelector('${INPUT_SELECTOR}') !== null`)
  const empty = await call(readEmpty)
  v(3, 'sem mensagens: bloco Vazio com título e texto', { title: true, text: true }, { title: empty.title, text: empty.text })
  v(3, 'Vazio mostra o mascote', true, empty.mascot)

  await emit({ type: 'message', from: 'user', to: 'ember', text: 'oi', time: Date.now() })
  const gone = await waitUntil(`!document.body.innerText.includes(${JSON.stringify(EMPTY_TITLE)})`)
  v(3, 'com mensagem no feed o Vazio some', true, gone)
}

function readEmpty() {
  const title = [...document.querySelectorAll('p')].find((p) => p.textContent.trim() === 'Nenhuma mensagem ainda.')
  const text = [...document.querySelectorAll('p')].find((p) => p.textContent.trim() === 'Peça a primeira na barra de ação.')
  return {
    title: title !== undefined,
    text: text !== undefined,
    mascot: title?.parentElement.querySelector('svg') != null,
  }
}

async function scenarioAtualizacao() {
  await openFresh('ok', 'yes')
  const offered = await waitUntil(bodyHas(UPDATE_TITLE))
  v(2, 'atualização disponível mostra o aviso de nova versão', true, offered)

  await clickButton(INSTALL_LABEL)
  const ready = await waitUntil(bodyHas(UPDATE_READY_TITLE))
  const pronta = await call(readUpdate)
  v(2, 'após instalar: "Versão 1.1.0 pronta" e "instala quando reiniciar"', { ready: true, hint: true }, { ready, hint: pronta.hint })
  v(2, 'após instalar: botão Reiniciar e mascote do aviso', { button: true, mascot: true }, { button: pronta.button, mascot: pronta.mascot })
  v(7, 'pronta não reinicia sozinha', 0, await ipcCount('plugin:process|restart'))
  v(7, 'pronta chamou download e install antes do aviso', { download: 1, install: 1 }, { download: await ipcCount('plugin:updater|download'), install: await ipcCount('plugin:updater|install') })

  await clickButton(RESTART_LABEL)
  const restarted = await waitUntil(`window.__IPC_LOG__.some((call) => call.cmd === 'plugin:process|restart')`)
  v(2, 'Reiniciar chama o relançamento (plugin:process|restart)', { restarts: 1, called: true }, { restarts: await ipcCount('plugin:process|restart'), called: restarted })
}

function readUpdate() {
  const dialog = document.querySelector('section[role="dialog"]')
  return {
    hint: dialog?.innerText.includes('instala quando reiniciar') ?? false,
    button: [...(dialog?.querySelectorAll('button') ?? [])].some((b) => b.textContent.trim() === 'Reiniciar'),
    mascot: dialog?.querySelector('svg') != null,
  }
}

function renderResult(startedAt, browserVersion, failed) {
  const lines = [
    '# Resultado · Etapa 30 · Splash, atualização, vazio e CLI ausente (033)',
    '',
    `Gerado por \`e2e/telas-sistema.cdp.mjs\` em ${startedAt}. Ambiente: build de teste (e2e/vite.telas.config.ts) servido por \`vite preview\` em \`${APP_URL}\` e ${browserVersion} via CDP, viewport ${VIEWPORT.width}x${VIEWPORT.height}, tema claro. Módulos @tauri-apps/* substituídos por mocks (e2e/telas-mock); cenário por sessionStorage.`,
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
  const { Browser: browserVersion } = await (await fetch(DEBUG_VERSION_URL)).json()
  const startedAt = new Date().toISOString()
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Page.enable')
    await setViewport(VIEWPORT)
    await scenarioSplash()
    await scenarioCliAusente()
    await scenarioErroDeVerificacao()
    await scenarioVazio()
    await scenarioAtualizacao()
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed)
  writeFileSync(RESULT_PATH, renderResult(startedAt, browserVersion, failed))
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
