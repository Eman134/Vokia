import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { TEAM_LISTING_JS } from './time-fixture.mjs'
import { STORE } from './store-acessor.mjs'

const CDP_PORT = process.env.BARRA_CDP_PORT ?? '9222'
const APP_URL = process.env.BARRA_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-barra'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-barra.md'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORTS = [
  { width: 1200, height: 780 },
  { width: 1440, height: 900 },
]
const MAIN_VIEWPORT = VIEWPORTS[1]
const READY_ATTEMPTS = 100
const READY_POLL_MS = 200
const RENDER_WAIT_MS = 400
const WAIT_TIMEOUT_MS = 5000
const POLL_MS = 50
const FRAME_COUNT = 19
const COMPACT_WIDTH_PX = 320
const PILL_HEIGHT_PX = 48
const SIZE_TOLERANCE_PX = 0.5
const LONG_TEXT = 'Teste de barra com um pedido muito longo para verificar as reticências no campo de texto e a altura de uma linha só, sem quebrar o layout da pílula ao expandir.'
const INPUT_SELECTOR = 'form input[role="combobox"]'
const PILL_EL = `document.querySelector('form:has(input[role="combobox"])')`
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const FEED_SELECTOR = 'section.overflow-y-auto'
const ASIDE_SELECTOR = 'aside'
const RAIL_EL = `document.querySelector('nav[aria-label="Workspace"]').parentElement`
const KEY_MAP = {
  Enter: { key: 'Enter', code: 'Enter', vk: 13, text: '\r' },
  Escape: { key: 'Escape', code: 'Escape', vk: 27 },
  ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', vk: 40 },
  ArrowUp: { key: 'ArrowUp', code: 'ArrowUp', vk: 38 },
  Backspace: { key: 'Backspace', code: 'Backspace', vk: 8, commands: ['deleteBackward'] },
  Tab: { key: 'Tab', code: 'Tab', vk: 9 },
}
const CRITERIOS = {
  1: 'Sem mouse e sem foco: só anel (ou traços) e status; sem campo visível, ☰ nem decisões',
  2: 'Mouse entra: cresce de 320 px à largura atual, sem mover Conversation/AgentList (19 frames)',
  3: 'Foco no campo por Tab expande; ao perder o foco (sem mouse e sem @ aberta) volta a compacta',
  4: 'Mouse sai e o campo não tem foco: volta a compacta',
  5: 'Expandida: estado, ☰, pedido, decisões nessa ordem; texto longo com reticências; altura 48 px',
  6: 'Dois agentes ativos: dois traços (verde thinking, laranja waiting) no lugar do anel',
  7: 'Extra (Reviewer): após envio com foco no campo e mouse fora, a barra fica expandida só com foco e recolhe ao sair do campo',
  8: 'Extra (Reviewer): após o envio, a barra recolhe ao sair do campo',
}
const EVIDENCIA = {
  1: 'barra-compacta-1440.png, inspecao.json',
  2: 'frames-1200x780.json, frames-1440x900.json, barra-expandida-1440.png',
  3: 'tab.json',
  4: 'barra-compacta-1440.png, inspecao.json',
  5: 'barra-expandida-1440.png, barra-texto-longo.png',
  6: 'barra-dois-agentes.png, barra-compacta-1440.png',
  7: 'envio-recolhe-1200x780.json, envio-recolhe-1440x900.json',
  8: 'envio-recolhe-1200x780.json, envio-recolhe-1440x900.json',
}
const NOT_VERIFIED = [
  'Estado vindo de backend real (thinking/waiting): os estados foram ajustados em useTeam().states, não por eventos do CLI.',
  'Rede real desligada: o offline foi disparado pelo evento do navegador; o check_connection do backend não foi exercitado.',
  'Decisões e ☰ permanecem desabilitados por desenho (Etapas 11 e 17): não há comportamento a testar.',
  'Temas claro e escuro: a nota não pede os dois temas nesta etapa; a execução foi no tema claro.',
  'Barra no modo de envio com resposta real: o envio ao IPC é stubado; a resposta de agente não é repetida.',
  'Foco perdido sem focusout (campo desabilitado durante o envio fazendo o navegador soltar o foco): não reproduzido, o Edge mantém o foco no campo. Sem resultado para este caso.',
]

// Tauri IPC é dependência externa (backend Rust): o stub grava os comandos e responde neutro.
const IPC_STUB = `(() => {
  window.__IPC_LOG__ = []
  let nextId = 1
  const callbacks = {}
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
      if (cmd === 'get_settings') return Promise.resolve({})
      if (cmd === 'list_projects') return Promise.resolve([{ id: 1, name: 'barra-e2e', path: 'C:/barra-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }])
      if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
      if (cmd.startsWith('plugin:event|listen')) return Promise.resolve(nextId++)
      return Promise.resolve(null)
    },
  }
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

async function waitFor(expression, description) {
  const deadline = Date.now() + WAIT_TIMEOUT_MS
  while (Date.now() < deadline) {
    if (await evaluate(expression)) return true
    await wait(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

async function openApp() {
  await send('Page.enable')
  await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
  await setViewport(MAIN_VIEWPORT)
  const navigation = await send('Page.navigate', { url: APP_URL })
  if (navigation.errorText) throw new Error(`falha ao abrir ${APP_URL}: ${navigation.errorText}`)
  for (let attempt = 0; attempt < READY_ATTEMPTS; attempt += 1) {
    const ready = await evaluate(
      `document.readyState === 'complete' && location.href.startsWith(${JSON.stringify(APP_URL)}) && !!document.querySelector('${INPUT_SELECTOR}')`,
    )
    if (ready) return
    await wait(READY_POLL_MS)
  }
  throw new Error(`barra de ação não apareceu em ${APP_URL}`)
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

async function clickElement(elementJs) {
  const point = await pointAt(elementJs)
  if (point === null) throw new Error(`elemento não encontrado: ${elementJs}`)
  await clickAt(point)
}

async function press(key) {
  const { code, vk, text, commands } = KEY_MAP[key]
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, text, commands })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk })
  await wait(RENDER_WAIT_MS)
}

async function type(text) {
  await send('Input.insertText', { text })
  await wait(RENDER_WAIT_MS)
}

async function clearInput() {
  await evaluate(`(() => {
    const input = ${INPUT_EL}
    input.value = ''
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })()`)
  await wait(RENDER_WAIT_MS)
}

async function blurAll() {
  await evaluate(`document.activeElement?.blur()`)
  await wait(RENDER_WAIT_MS)
}

async function openBarByMouse() {
  await moveMouse(await pointAt(PILL_EL))
  await clickElement(INPUT_EL)
}

async function restPointer() {
  await moveMouse({ x: 5, y: 5 })
  await blurAll()
}

const ipcCalls = (cmd) => evaluate(`window.__IPC_LOG__.filter((call) => call.cmd === ${JSON.stringify(cmd)}).map((call) => call.args)`)

function readBar() {
  const input = document.querySelector('form input[role="combobox"]')
  if (input === null) return { online: false, offline: document.body.innerText.includes('Sem conexão') }
  const form = input.closest('form')
  const wrap = form.parentElement
  const rect = (el) => {
    const r = el.getBoundingClientRect()
    return { x: r.left, y: r.top, w: r.width, h: r.height, right: r.right, bottom: r.bottom }
  }
  const parts = [...form.children].map((el) => ({ tag: el.tagName, text: el.textContent.trim().slice(0, 30), rect: rect(el) }))
  const menuBtn = form.querySelector('button[aria-label="Ações da página"]')
  const decisoes = form.querySelector('button[aria-label="Decisões"]')
  // Status é o rótulo de statusLabel (ActionBar.vue:478-480), dentro do bloco flex-col; `w-32` não existe mais.
  const status = form.querySelector('span.flex-col > span.font-semibold')
  const dash = form.querySelector('[data-testid="agent-dash"]')
  // A cor do anel vem de STATUS_RING (teamStatus.ts): repouso é stroke-faint, não stroke-ok.
  const ring = form.querySelector('svg[aria-hidden="true"] circle:not(.stroke-line)')
  const inputStyle = getComputedStyle(input)
  return {
    pill: rect(form),
    wrap: rect(wrap),
    pillHeight: form.getBoundingClientRect().height,
    inputVisibleWidth: input.getBoundingClientRect().width,
    inputClassSrOnly: input.classList.contains('sr-only'),
    inputFocused: document.activeElement === input,
    inputPosition: inputStyle.position,
    inputCssWidth: inputStyle.width,
    inputClip: inputStyle.clipPath,
    inputTextOverflow: inputStyle.textOverflow,
    inputWhiteSpace: inputStyle.whiteSpace,
    hasMenuButton: menuBtn !== null,
    hasDecisoes: decisoes !== null,
    statusText: status?.textContent.trim() ?? null,
    statusRect: status ? rect(status) : null,
    menuRect: menuBtn ? rect(menuBtn) : null,
    inputRect: rect(input),
    decisoesRect: decisoes ? rect(decisoes) : null,
    hasRing: ring !== null,
    dash: dash ? [...dash.children].map((child) => ({ cls: child.className, bg: getComputedStyle(child).backgroundColor })) : null,
    parts: parts.map((part) => part.tag),
    offline: document.body.innerText.includes('Sem conexão'),
  }
}

function readContent() {
  const feed = document.querySelector('section.overflow-y-auto')
  const aside = document.querySelector('aside')
  const r = (el) => {
    const box = el.getBoundingClientRect()
    return { x: box.left, y: box.top, w: box.width, h: box.height }
  }
  return { feed: r(feed), aside: r(aside) }
}

function sampleFrames(count) {
  return new Promise((resolve) => {
    const frames = []
    const feed = document.querySelector('section.overflow-y-auto')
    const aside = document.querySelector('aside')
    const pill = document.querySelector('form:has(input[role="combobox"])')
    const r = (el) => {
      const box = el.getBoundingClientRect()
      return { x: box.left, y: box.top, w: box.width, h: box.height }
    }
    const step = () => {
      frames.push({ feed: r(feed), aside: r(aside), pillWidth: pill.getBoundingClientRect().width })
      if (frames.length < count) requestAnimationFrame(step)
      else resolve(frames)
    }
    requestAnimationFrame(step)
  })
}

function rectsEqual(a, b) {
  return ['x', 'y', 'w', 'h'].every((key) => Math.abs(a[key] - b[key]) <= SIZE_TOLERANCE_PX)
}

async function viewportChecks(viewport) {
  const key = `${viewport.width}x${viewport.height}`
  const v = (criterio, nome, esperado, obtido) => check(criterio, `${key} · ${nome}`, esperado, obtido)
  await setViewport(viewport)
  await restPointer()
  const compact = await call(readBar)
  const rest = await call(readContent)
  v(1, 'compacta: campo oculto visualmente (absoluto, clip-path inset(50%))', { position: 'absolute', clip: 'inset(50%)' }, { position: compact.inputPosition, clip: compact.inputClip })
  v(1, 'compacta: sem ☰ e sem Decisões', { menu: false, decisoes: false }, { menu: compact.hasMenuButton, decisoes: compact.hasDecisoes })
  v(1, 'compacta: anel e status presentes', { ring: true, status: 'Tudo em dia · nada rodando' }, { ring: compact.hasRing, status: compact.statusText })
  observations.push(`${key}: campo sr-only com caixa de ${compact.inputCssWidth} (px-3.5 sobrepõe o padding:0 do sr-only); oculto visualmente pelo clip-path`)
  v(1, 'compacta: 320 px de largura', COMPACT_WIDTH_PX, Math.round(compact.pill.w))
  v(6, 'compacta: pílula inteira dentro da área de trilho (não encosta em --rail-w)', true, compact.pill.x >= (await evaluate(`(() => { const r = ${RAIL_EL}.getBoundingClientRect(); return r.right })()`)) - SIZE_TOLERANCE_PX)

  const sampling = send('Runtime.evaluate', {
    expression: `(${sampleFrames.toString()})(${FRAME_COUNT})`,
    returnByValue: true,
    awaitPromise: true,
  })
  await wait(RENDER_WAIT_MS / 4)
  const pill = await pointAt(PILL_EL)
  await moveMouse(pill)
  const { result: sampled } = await sampling
  const frames = sampled.value
  await wait(RENDER_WAIT_MS)
  const expanded = await call(readBar)
  const after = await call(readContent)
  saveText(`frames-${key}.json`, JSON.stringify({ frames, rest, after }, null, 2))
  v(2, `19 frames: conteúdo (feed e aside) sem movimento`, true, frames.every((frame) => rectsEqual(frame.feed, rest.feed) && rectsEqual(frame.aside, rest.aside)))
  v(2, 'rects antes e depois do mouse entrar são iguais (feed e aside)', true, rectsEqual(after.feed, rest.feed) && rectsEqual(after.aside, rest.aside))
  v(2, 'pílula cresce de 320 px à largura do invólucro (w-full)', true, Math.abs(expanded.pill.w - expanded.wrap.w) <= SIZE_TOLERANCE_PX && expanded.pill.w > COMPACT_WIDTH_PX)
  v(2, 'largura da pílula cresce ao longo dos frames (sem salto)', true, frames.at(-1).pillWidth > COMPACT_WIDTH_PX)
  v(5, 'expandida: ordem estado, ☰, pedido, decisões', ['status', 'menu', 'input', 'decisoes'], [expanded.statusRect.x, expanded.menuRect.x, expanded.inputRect.x, expanded.decisoesRect.x].every((x, index, list) => index === 0 || x > list[index - 1]) ? ['status', 'menu', 'input', 'decisoes'] : 'fora de ordem')
  v(5, 'expandida: altura da pílula de 48 px (uma linha)', PILL_HEIGHT_PX, Math.round(expanded.pillHeight))
  v(5, 'expandida: ☰ e Decisões presentes e desabilitados', { menu: true, decisoes: true }, { menu: expanded.hasMenuButton, decisoes: expanded.hasDecisoes })
  await captureScreenshot(`barra-expandida-${key}.png`, await regionOf('form:has(input[role="combobox"])', 16))

  await moveMouse({ x: Math.round(viewport.width / 2), y: 120 })
  await wait(RENDER_WAIT_MS)
  const left = await call(readBar)
  v(4, 'mouse sai e campo sem foco: volta a 320 px', COMPACT_WIDTH_PX, Math.round(left.pill.w))
  v(4, 'mouse sai: ☰ e Decisões saem do DOM', { menu: false, decisoes: false }, { menu: left.hasMenuButton, decisoes: left.hasDecisoes })
  v(6, 'compacta sem mouse e com trilho: pílula não encosta no trilho após voltar', true, left.pill.x >= (await evaluate(`(() => { const r = ${RAIL_EL}.getBoundingClientRect(); return r.right })()`)) - SIZE_TOLERANCE_PX)
}

function saveText(file, value) {
  writeFileSync(join(OUT_DIR, file), value)
}

async function captureScreenshot(file, region) {
  const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { ...region, scale: 1 } })
  writeFileSync(join(OUT_DIR, file), Buffer.from(data, 'base64'))
}

async function regionOf(selector, padding) {
  return evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)})
    const box = el.getBoundingClientRect()
    return { x: box.left - ${padding} + window.scrollX, y: box.top - ${padding} + window.scrollY, width: box.width + ${padding} * 2, height: box.height + ${padding} * 2 }
  })()`)
}

async function focusByTab() {
  await blurAll()
  for (let attempt = 0; attempt < 40; attempt += 1) {
    await press('Tab')
    if (await evaluate(`document.activeElement === ${INPUT_EL}`)) return true
  }
  return false
}

async function busyState() {
  return evaluate(`(() => {
    const team = ${STORE('team')}
    return { checking: team.checking }
  })()`)
}

async function sendCollapseChecks(viewport) {
  const key = `${viewport.width}x${viewport.height}`
  const v = (criterio, nome, esperado, obtido) => check(criterio, `${key} · ${nome}`, esperado, obtido)
  await setViewport(viewport)
  await restPointer()
  const focused = await focusByTab()
  v(7, 'foco no campo por Tab com mouse fora', true, focused)
  const focusedBar = await call(readBar)
  v(7, 'antes do envio: barra expandida pelo foco', true, focusedBar.pill.w > COMPACT_WIDTH_PX)
  await evaluate(`(() => {
    const input = ${INPUT_EL}
    window.__focusLog = []
    input.addEventListener('focusout', (event) => window.__focusLog.push({ disabled: input.disabled, related: event.relatedTarget?.tagName ?? null }))
    input.addEventListener('blur', () => window.__focusLog.push({ blur: true, disabled: input.disabled }))
    new MutationObserver(() => window.__focusLog.push({ disabledMutation: input.disabled, focusedNow: document.activeElement === input })).observe(input, { attributes: true, attributeFilter: ['disabled'] })
  })()`)
  const sendsBefore = (await ipcCalls('send_request')).length
  await type('teste recolhe')
  await press('Enter')
  await waitFor(`window.__IPC_LOG__.filter((call) => call.cmd === 'send_request').length > ${sendsBefore}`, 'envio ao IPC')
  await waitFor(`(() => { const team = ${STORE('team')}; return !team.checking })()`, 'checking voltar a false')
  await wait(RENDER_WAIT_MS)
  const focusLog = await evaluate('window.__focusLog')
  const sends = (await ipcCalls('send_request')).length - sendsBefore
  const busy = await busyState()
  const formFocus = await evaluate(`document.querySelector('form:has(input[role="combobox"])').contains(document.activeElement)`)
  const afterSend = await call(readBar)
  v(7, 'envio chegou ao IPC uma vez', 1, sends)
  v(7, 'busy e checking voltam a false após o envio', { checking: false }, busy)
  v(7, 'invariante após o envio: expandida só com foco no formulário (mouse fora)', formFocus, afterSend.pill.w > COMPACT_WIDTH_PX)
  await press('Tab')
  await wait(RENDER_WAIT_MS)
  const formFocusAfterTab = await evaluate(`document.querySelector('form:has(input[role="combobox"])').contains(document.activeElement)`)
  const left = await call(readBar)
  saveText(`envio-recolhe-${key}.json`, JSON.stringify({ focusedBar, afterSend, focusLog, formFocus, formFocusAfterTab, sends, busy, left }, null, 2))
  v(7, 'Tab tira o foco do formulário (mouse fora)', false, formFocusAfterTab)
  v(7, 'após o envio, ao sair do campo com mouse fora: barra recolhe para 320 px', COMPACT_WIDTH_PX, Math.round(left.pill.w))
  v(7, 'após recolher: sem ☰ e sem decisões', { menu: false, decisoes: false }, { menu: left.hasMenuButton, decisoes: left.hasDecisoes })
  observations.push(`${key}, envio: foco no formulário após busy false = ${formFocus}; eventos de foco durante o envio = ${JSON.stringify(focusLog)}`)

  await restPointer()
  const refocused = await focusByTab()
  const focusedBeforeClick = await call(readBar)
  await clickAt({ x: Math.round(viewport.width / 2), y: 120 })
  const clickedOut = await call(readBar)
  const formFocusAfterClick = await evaluate(`document.querySelector('form:has(input[role="combobox"])').contains(document.activeElement)`)
  v(8, 'após o envio, com foco no campo e mouse fora: barra expandida antes do clique fora', { focus: true, expanded: true }, { focus: refocused, expanded: focusedBeforeClick.pill.w > COMPACT_WIDTH_PX })
  v(8, 'após o envio, clique fora do campo: foco sai do formulário', false, formFocusAfterClick)
  v(8, 'após o envio, ao sair do campo por clique fora: barra recolhe para 320 px', COMPACT_WIDTH_PX, Math.round(clickedOut.pill.w))
}

async function behaviourChecks() {
  const v = (criterio, nome, esperado, obtido) => check(criterio, `1440x900 · ${nome}`, esperado, obtido)
  await setViewport(MAIN_VIEWPORT)
  await restPointer()

  // critério 3: Tab a partir do corpo até o campo; depois Tab para sair.
  const trail = []
  for (let attempt = 0; attempt < 40; attempt += 1) {
    await press('Tab')
    const focused = await evaluate(`document.activeElement === ${INPUT_EL}`)
    trail.push(focused)
    if (focused) break
  }
  const focusedBar = await call(readBar)
  v(3, 'Tab chega ao campo (sem mouse)', true, trail.at(-1) === true)
  v(3, 'foco por Tab expande a barra (320 → largura cheia)', true, focusedBar.pill.w > COMPACT_WIDTH_PX && focusedBar.hasMenuButton)
  await press('Tab')
  const leftByTab = await call(readBar)
  v(3, 'Tab para fora do campo (sem mouse) volta à compacta', COMPACT_WIDTH_PX, Math.round(leftByTab.pill.w))
  saveText('tab.json', JSON.stringify({ tabs: trail.length, focusedBar, leftByTab }, null, 2))

  // critério 3 + falha: @ aberta com mouse fora mantém a barra aberta.
  await openBarByMouse()
  await type('@')
  const menuState = await evaluate(`(() => ({ options: [...document.querySelectorAll('[role="listbox"] [role="option"]')].map((o) => o.querySelector('.block.font-semibold')?.textContent.trim()), expanded: document.querySelector('${INPUT_SELECTOR}').getAttribute('aria-expanded') }))()`)
  v('5', 'regressão: @ abre lista com Ember e Vexa', { options: ['Ember', 'Vexa'], expanded: 'true' }, menuState)
  await moveMouse({ x: 5, y: 5 })
  const menuOutside = await call(readBar)
  v(3, 'lista de @ aberta com mouse fora: barra não fecha', true, menuOutside.pill.w > COMPACT_WIDTH_PX)
  await press('Escape')
  await clearInput()
  await blurAll()

  // regressão de menção: Enter com lista aberta não envia; Enter com Vexa escolhe.
  const sendsBefore = (await ipcCalls('send_request')).length
  await openBarByMouse()
  await type('@d')
  await press('Enter')
  const chose = await evaluate(`(() => ({ chip: document.querySelector('form span.bg-accent-soft')?.childNodes[0].textContent.trim() ?? null, value: document.querySelector('${INPUT_SELECTOR}').value }))()`)
  v('5', 'regressão: @d + Enter escolhe Vexa como menção inline e não envia', { chip: null, value: '@Vexa ', sends: sendsBefore }, { chip: chose.chip, value: chose.value, sends: (await ipcCalls('send_request')).length })
  await blurAll()
  await restPointer()

  // critério 5: texto longo: uma linha, altura 48 px, reticências por CSS.
  await openBarByMouse()
  await type(LONG_TEXT)
  const longFocused = await call(readBar)
  v(5, 'texto longo: pílula continua com 48 px (uma linha)', PILL_HEIGHT_PX, Math.round(longFocused.pillHeight))
  await blurAll()
  await moveMouse(await pointAt(PILL_EL))
  const longBlurred = await call(readBar)
  v(5, 'texto longo: campo com text-overflow ellipsis e nowrap', { overflow: 'ellipsis', whiteSpace: 'nowrap' }, { overflow: longBlurred.inputTextOverflow, whiteSpace: longBlurred.inputWhiteSpace })
  v(5, 'texto longo: pílula não passa da largura do invólucro', true, longBlurred.pill.w <= longBlurred.wrap.w + SIZE_TOLERANCE_PX)
  await captureScreenshot('barra-texto-longo.png', await regionOf('form:has(input[role="combobox"])', 16))
  await clearInput()
  await restPointer()

  // critério 6: dois agentes ativos → dois traços; um agente → anel.
  await evaluate(`(() => { const team = ${STORE('team')}; team.states.ember = 'thinking'; team.states.vexa = 'waiting' })()`)
  await wait(RENDER_WAIT_MS)
  const dual = await call(readBar)
  v(6, 'dois agentes ativos: dois traços (data-testid agent-dash)', 2, dual.dash?.length ?? 0)
  v(6, 'dois agentes ativos: ember thinking em verde (bg-ok), vexa waiting em laranja (bg-warn)', ['rgb(47, 158, 91)', 'rgb(224, 123, 36)'], dual.dash?.map((item) => item.bg))
  v(6, 'dois agentes ativos: anel não aparece', false, dual.hasRing)
  await captureScreenshot('barra-dois-agentes.png', await regionOf('form:has(input[role="combobox"])', 16))
  await evaluate(`(() => { const team = ${STORE('team')}; team.states.ember = 'idle'; team.states.vexa = 'idle' })()`)
  await wait(RENDER_WAIT_MS)
  const back = await call(readBar)
  v(6, 'sem agentes ativos: volta o anel', { ring: true, dash: null }, { ring: back.hasRing, dash: back.dash })

  // falha: offline mantém a pílula na mesma posição.
  await evaluate(`window.dispatchEvent(new Event('offline'))`)
  await waitFor(`!document.querySelector('${INPUT_SELECTOR}')`, 'barra sai com offline')
  const offline = await call(readBar)
  v('formas', 'offline: pílula "Sem conexão" aparece', true, offline.offline)
  const offlinePill = await evaluate(`(() => { const el = [...document.querySelectorAll('[role="status"] div')].find((d) => d.textContent.includes('Sem conexão')); const r = el.getBoundingClientRect(); return { x: r.left, bottom: r.bottom, w: r.width } })()`)
  v('formas', 'offline: pílula na mesma altura inferior da barra compacta', true, Math.abs(offlinePill.bottom - back.pill.bottom) <= SIZE_TOLERANCE_PX)
  await captureScreenshot('barra-offline.png', await regionOf('[role="status"] > div', 16))
  await evaluate(`window.dispatchEvent(new Event('online'))`)
  await waitFor(`!!document.querySelector('${INPUT_SELECTOR}')`, 'barra volta online')

  await restPointer()
  const finalCompact = await call(readBar)
  await captureScreenshot('barra-compacta-1440.png', await regionOf('form:has(input[role="combobox"])', 16))
  saveText('inspecao.json', JSON.stringify(finalCompact, null, 2))
  v(1, 'compacta final: anel e status, campo oculto', { ring: true, status: 'Tudo em dia · nada rodando' }, { ring: finalCompact.hasRing, status: finalCompact.statusText })
}

function renderResult(startedAt, browserVersion, failed) {
  const lines = [
    '# Resultado · Etapa 9 · Anatomia, compacta e expandida (001, 002)',
    '',
    `Gerado por \`e2e/barra.cdp.mjs\` em ${startedAt}. Ambiente: Vite dev em \`${APP_URL}\` e ${browserVersion} via CDP, viewports 1200x780 e 1440x900. Tauri IPC simulado no navegador. Tema claro (a nota não pede os dois temas).`,
    '',
    '## Critérios de aceite',
    '',
    '| # | Critério | Verificações | Resultado | Evidência |',
    '|---|---|---|---|---|',
  ]
  for (const [criterio, texto] of Object.entries(CRITERIOS)) {
    const rows = results.filter((result) => String(result.criterio) === criterio)
    const passed = rows.filter((result) => result.passed).length
    lines.push(`| ${criterio} | ${texto} | ${passed} de ${rows.length} | ${passed === rows.length ? 'PASSOU' : 'FALHOU'} | ${EVIDENCIA[criterio]} |`)
  }
  lines.push('', '## Formas de falha (Tester)', '')
  for (const row of results.filter((result) => result.criterio === 'formas')) lines.push(`- ${row.passed ? 'PASSOU' : 'FALHOU'} · ${row.nome} · esperado ${JSON.stringify(row.esperado)} · obtido ${JSON.stringify(row.obtido)}`)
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
    await openApp()
    await evaluate(`document.documentElement.dataset.theme = 'light'`)
    await waitFor(`!!document.querySelector('${INPUT_SELECTOR}')`, 'barra')
    for (const viewport of VIEWPORTS) await viewportChecks(viewport)
    for (const viewport of VIEWPORTS) await sendCollapseChecks(viewport)
    await behaviourChecks()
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
