import { mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { BASE_PROJECT_NAME, selectBaseProject } from './cdp-comum.mjs'
import { STORE, APP_MOUNTED_JS } from './store-acessor.mjs'

const CDP_PORT = process.env.CAMPO_CDP_PORT ?? '9243'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const APP_URL_PREFIX = process.env.CAMPO_APP_URL ?? 'http://localhost:1441'
const OUT_DIR = 'e2e/evidencias-campo-pedido'
const RUNS_DIR = join(OUT_DIR, 'inline')
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAKE_CONFIG = join(FAKE_DIR, 'fake-config.json')
const RESULT_PATH = 'e2e/RESULTADO-campo-pedido.md'
const SCENARIO = process.argv[2]
const SCENARIOS = ['placeholders', 'menu', 'confirmacao', 'destino', 'agentlist', 'espelho', 'ocupado', 'fila', 'erro-placeholder', 'tela', 'canal']
const POLL_MS = 100
const SETTLE_MS = 300
const RENDER_MS = 150
const APP_MOUNT_TIMEOUT_MS = 60000
const STEP_TIMEOUT_MS = 120000
const QUIET_MS = 2000
const SHORT_TIMEOUT_MS = 3000
const MENU_ANCHOR_TOLERANCE_PX = 4
const MIRROR_ALIGN_TOLERANCE_PX = 1
const MIRROR_MENTION_TOLERANCE_PX = 2
const MENU_WIDTH_PX = 260
const LONG_PHRASE = 'palavra longa '
const LONG_PHRASE_REPEATS = 20
const CTRL_MODIFIER = 2

const INPUT_SELECTOR = 'form input[role="combobox"]'
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const MIRROR_SELECTOR = 'form div[aria-hidden="true"].whitespace-pre'
const SEGMENT_SELECTOR = 'span.text-accent, span.text-ink'
const STORE_JS = STORE('team')
const RAIL_JS = (label) => `[...document.querySelectorAll('button')].find((button) => button.getAttribute('aria-label') === '${label}')`
const RAIL_READY_JS = `Boolean(${RAIL_JS('Projetos')})`
const MENTION_CARD_JS = (name) => `document.querySelector('aside button[aria-label="Mencionar ${name}"]')`
const OPTION_JS = (name) => `[...document.querySelectorAll('[role="listbox"] [role="option"]')].find((option) => option.textContent.includes('${name}'))`

const KEY_MAP = {
  Enter: { code: 'Enter', vk: 13, text: '\r' },
  Tab: { code: 'Tab', vk: 9 },
  Escape: { code: 'Escape', vk: 27 },
  Backspace: { code: 'Backspace', vk: 8, commands: ['deleteBackward'] },
  Home: { code: 'Home', vk: 36, commands: ['moveToBeginningOfLine'] },
  End: { code: 'End', vk: 35, commands: ['moveToEndOfLine'] },
}

// Desde 7eb4346 o agente fica em 'sending' até a primeira saída do CLI e só então vai a 'thinking'; "em voo" cobre os dois.
const IN_FLIGHT_STATES = ['sending', 'thinking']
const PLACEHOLDER = {
  projetos: 'Peça algo e escolha o projeto',
  repouso: 'Peça algo ao projeto ou mencione @alguém',
  conversas: 'Mensagem para o time · #geral',
  conversasProjeto: `Mensagem para #${BASE_PROJECT_NAME}`,
  agenteVexa: 'Mensagem para Vexa',
  vexa: 'Mensagem para @Vexa',
  erro: 'Explique o que esperava',
}
const QUEUE_GHOST = ' · entra na fila dele'
const FAILED_TEXT = 'falha simulada'
const replyTo = (text) => `Entendi: ${text}`

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const invokes = []
const checks = []
const timeline = []
let send
let lastSnapshot = null

function check(name, passed, detail = '') {
  checks.push({ name, passed: Boolean(passed), detail })
}

const sameJson = (left, right) => JSON.stringify(left) === JSON.stringify(right)
const sendRequests = () => invokes.filter((call) => call.cmd === 'send_request')
const ipcTexts = () => sendRequests().map((call) => ({ text: call.args.text, to: call.args.to }))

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
  while (!(await evaluate(APP_MOUNTED_JS)) || !(await evaluate(RAIL_READY_JS))) {
    if (Date.now() > deadline) {
      throw new Error(`app Vue não montou o store team em ${APP_MOUNT_TIMEOUT_MS} ms`)
    }
    await sleep(POLL_MS)
  }
}

const SNAPSHOT_JS = `(() => {
  const team = ${STORE_JS}
  const input = document.querySelector('${INPUT_SELECTOR}')
  const mirror = document.querySelector('${MIRROR_SELECTOR}')
  const listbox = document.querySelector('[role="listbox"]')
  const segments = mirror ? [...mirror.querySelectorAll('${SEGMENT_SELECTOR}')] : []
  const textOf = (predicate) => segments.filter(predicate).map((segment) => segment.textContent)
  return {
    placeholder: input ? input.placeholder : null,
    value: input ? input.value : null,
    disabled: input ? input.disabled : null,
    focused: document.activeElement === input,
    expanded: input ? input.getAttribute('aria-expanded') : null,
    caret: input ? input.selectionStart : null,
    scrollLeft: input ? input.scrollLeft : null,
    menu: listbox ? [...listbox.querySelectorAll('[role="option"]')].map((option) => option.textContent.trim()) : null,
    mirrorText: segments.map((segment) => segment.textContent).join(''),
    blue: textOf((segment) => segment.classList.contains('text-accent')),
    plain: textOf((segment) => segment.classList.contains('text-ink')),
    blueColor: segments.find((segment) => segment.classList.contains('text-accent')) ? getComputedStyle(segments.find((segment) => segment.classList.contains('text-accent'))).color : null,
    plainColor: segments.find((segment) => segment.classList.contains('text-ink')) ? getComputedStyle(segments.find((segment) => segment.classList.contains('text-ink'))).color : null,
    ghost: mirror ? (mirror.querySelector('span.text-muted')?.textContent ?? null) : null,
    chips: [...document.querySelectorAll('form span.bg-accent-soft')].filter((element) => !element.closest('[role="listbox"]')).length
      + document.querySelectorAll('form button[aria-label^="Remover destinatário"]').length,
    decisions: document.querySelector('button[aria-label="Decisões"]') !== null,
    pressedCards: document.querySelectorAll('aside button[aria-pressed]').length,
    pressedOn: [...document.querySelectorAll('aside button[aria-pressed="true"]')].map((button) => button.getAttribute('aria-label')),
    pendingMention: team.pendingMention ?? null,
    states: { ...team.states },
    queue: team.queue.map((request) => ({ text: request.text, to: request.to })),
    feed: team.feed.map((entry) =>
      entry.type === 'message'
        ? { type: 'message', from: entry.from, to: entry.to, text: entry.text }
        : { type: entry.type, text: entry.message },
    ),
  }
})()`

// Posições x do caractere de índice i no espelho (Range sobre o texto renderizado) e no input (canvas com a fonte do input), para comparar sem usar o código do componente.
const geometryJs = (indices) => `(() => {
  const input = ${INPUT_EL}
  const mirror = document.querySelector('${MIRROR_SELECTOR}')
  const pillEl = input.closest('form')
  const pill = pillEl.getBoundingClientRect()
  const listbox = document.querySelector('[role="listbox"]')
  const menu = listbox ? listbox.parentElement.getBoundingClientRect() : null
  const nodes = [...mirror.querySelectorAll('${SEGMENT_SELECTOR}')].map((segment) => segment.firstChild).filter((node) => node && node.nodeType === 3)
  const total = nodes.reduce((sum, node) => sum + node.textContent.length, 0)
  const charRect = (index) => {
    let offset = 0
    for (const node of nodes) {
      const length = node.textContent.length
      if (index < offset + length) {
        const range = document.createRange()
        range.setStart(node, index - offset)
        range.setEnd(node, index - offset + 1)
        return range.getBoundingClientRect()
      }
      offset += length
    }
    return null
  }
  const mirrorX = (index) => (index < total ? charRect(index)?.left : charRect(total - 1)?.right) ?? null
  const style = getComputedStyle(input)
  const context = document.createElement('canvas').getContext('2d')
  context.font = style.fontStyle + ' ' + style.fontWeight + ' ' + style.fontSize + ' ' + style.fontFamily
  context.letterSpacing = style.letterSpacing
  const box = input.getBoundingClientRect()
  const inputX = (index) => box.left + parseFloat(style.paddingLeft) + context.measureText(input.value.slice(0, index)).width - input.scrollLeft
  return {
    pill: { left: pill.left, right: pill.right, top: pill.top, clientWidth: pillEl.clientWidth },
    menu: menu ? { left: menu.left, right: menu.right, bottom: menu.bottom } : null,
    points: ${JSON.stringify(indices)}.map((index) => ({ index, mirror: mirrorX(index), input: inputX(index) })),
  }
})()`

const geometry = (indices = []) => evaluate(geometryJs(indices))

async function snapshot() {
  const snap = await evaluate(SNAPSHOT_JS)
  lastSnapshot = snap
  return snap
}

function recordTimeline(snap) {
  const last = timeline.at(-1)
  const key = JSON.stringify({ states: snap.states, queue: snap.queue.length, placeholder: snap.placeholder, value: snap.value, blue: snap.blue, ghost: snap.ghost, menu: snap.menu, disabled: snap.disabled, feed: snap.feed.length })
  if (last?.key !== key) {
    timeline.push({ t: Date.now(), key, states: snap.states, queue: snap.queue.length, placeholder: snap.placeholder, value: snap.value, blue: snap.blue, ghost: snap.ghost, menu: snap.menu, disabled: snap.disabled, feedLength: snap.feed.length })
  }
}

async function waitFor(predicate, description, timeoutMs = STEP_TIMEOUT_MS) {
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

async function settled() {
  await sleep(RENDER_MS)
  return snapshot()
}

const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')

async function waitForIdle(description) {
  let quietSince = Date.now()
  let lastLength = -1
  return waitFor(
    (snap) => {
      if (snap.feed.length !== lastLength) {
        lastLength = snap.feed.length
        quietSince = Date.now()
      }
      return allIdle(snap) && snap.queue.length === 0 && Date.now() - quietSince >= QUIET_MS
    },
    description,
  )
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

// Recolhida, a barra deixa o campo sr-only (1px): o clique CDP não o alcança, então o foco vem explícito.
async function focusInput() {
  await clickElement(INPUT_EL)
  await evaluate(`${INPUT_EL}.focus()`)
}

async function sendKey({ key, code, vk, modifiers = 0, text, commands }) {
  const common = { key, code, windowsVirtualKeyCode: vk, modifiers }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text, commands })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

const press = (key) => sendKey({ key, ...KEY_MAP[key] })
const type = (text) => send('Input.insertText', { text })

async function clearInput() {
  const { value } = await snapshot()
  if (value === '') {
    return
  }
  await sendKey({ key: 'a', code: 'KeyA', vk: 65, modifiers: CTRL_MODIFIER, commands: ['selectAll'] })
  await press('Backspace')
}

// Com a barra recolhida o campo nem está montado: o mouse entra pela pílula e só então ele aparece.
async function wakeBar() {
  const point = await evaluate(`(() => { const box = document.querySelector('form').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
}

async function freshField() {
  await wakeBar()
  await waitFor((s) => s.disabled === false, 'campo habilitado')
  await focusInput()
  await clearInput()
  await evaluate(`${INPUT_EL}.focus()`)
  return settled()
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

// Digita e envia. O campo só trava durante a checagem de conexão, então o envio é feito sem esperar o pedido terminar.
async function sendText(text) {
  await freshField()
  await type(text)
  await sleep(SETTLE_MS)
  await press('Enter')
}

async function sendFromField() {
  const before = sendRequests().length
  await press('Enter')
  await waitFor(() => sendRequests().length > before, 'pedido chega ao backend')
}

async function caretToStart() {
  await press('Home')
  await waitFor((snap) => snap.caret === 0, 'cursor no início do campo', SHORT_TIMEOUT_MS)
}

async function chooseWith(how, name) {
  if (how === 'click') {
    await clickElement(OPTION_JS(name))
  } else {
    await press(how)
  }
  return settled()
}

function resetFake(config = {}) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
  writeFileSync(FAKE_CONFIG, JSON.stringify(config))
}

const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message')
const toUser = (feed) => messagesOf(feed).filter((entry) => entry.to === 'user')
const emberReplies = (feed) => toUser(feed).filter((entry) => entry.from === 'ember').map((entry) => entry.text)

async function goPage(label) {
  await clickElement(RAIL_JS(label))
  await sleep(SETTLE_MS)
  await wakeBar()
  await sleep(SETTLE_MS)
}

// Bolha do usuário no feed: texto completo e trechos em azul (text-accent).
async function bubbleBlue(text) {
  return evaluate(`(() => {
    const bubble = [...document.querySelectorAll('div.justify-end p')].reverse().find((paragraph) => paragraph.textContent.trim() === ${JSON.stringify(text)})
    return bubble ? [...bubble.querySelectorAll('span.text-accent')].map((span) => span.textContent) : null
  })()`)
}

const ownsMenu = (snap, name) => snap.menu !== null && snap.menu.some((option) => option.includes(name))

async function placeholders() {
  resetFake()
  await goPage('Projetos')
  let snap = await waitFor((s) => s.placeholder !== null, 'campo de pedido visível')
  check('[8] página Projetos, campo vazio: "Peça algo e escolha o projeto"', snap.placeholder === PLACEHOLDER.projetos && snap.value === '', snap.placeholder)
  check('[9] sem chip e com o botão Decisões sempre visível em Projetos', snap.chips === 0 && snap.decisions === true, { chips: snap.chips, decisions: snap.decisions })
  await goPage('Agentes e camadas')
  snap = await snapshot()
  check('[8] Repouso em página sem texto próprio: placeholder do status', snap.placeholder === PLACEHOLDER.repouso, snap.placeholder)
  await goPage('Conversas')
  snap = await snapshot()
  check('[8] Repouso em Conversas (tela #geral): "Mensagem para o time · #geral"', snap.placeholder === PLACEHOLDER.conversas, snap.placeholder)
  check('[9] sem chip e com o botão Decisões sempre visível em Conversas', snap.chips === 0 && snap.decisions === true, { chips: snap.chips, decisions: snap.decisions })
  return {}
}

async function menu() {
  resetFake()
  await goPage('Conversas')

  await freshField()
  await type('peça a @')
  let snap = await waitFor((s) => s.menu !== null, 'menu abre com "@" depois de espaço')
  let geo = await geometry([snap.value.length - 1])
  const anchorX = geo.points[0].mirror
  check('[1] "peça a @" abre o menu com Ember e Vexa', ownsMenu(snap, 'Ember') && ownsMenu(snap, 'Vexa'), snap.menu)
  check('[1] menu acima da pílula', geo.menu !== null && geo.menu.bottom <= geo.pill.top + 1, { menuBottom: geo.menu?.bottom, pillTop: geo.pill.top })
  check('[1] borda esquerda do menu sobre o @ (±4 px)', geo.menu !== null && Math.abs(geo.menu.left - anchorX) <= MENU_ANCHOR_TOLERANCE_PX, { menuLeft: geo.menu?.left, atX: anchorX })
  check('[1] menu não está colado na borda esquerda da pílula', geo.menu !== null && geo.menu.left - geo.pill.left > MENU_ANCHOR_TOLERANCE_PX, { menuLeft: geo.menu?.left, pillLeft: geo.pill.left })
  check('[1] menu não passa da borda direita da pílula', geo.menu !== null && geo.menu.right <= geo.pill.right + 1, { menuRight: geo.menu?.right, pillRight: geo.pill.right })
  await screenshot('01-menu-sobre-o-arroba')

  await freshField()
  await type(LONG_PHRASE.repeat(LONG_PHRASE_REPEATS) + '@')
  snap = await waitFor((s) => s.menu !== null, 'menu abre com o campo rolado')
  geo = await geometry([snap.value.length - 1])
  const clamped = Math.min(Math.max(geo.points[0].mirror - geo.pill.left, 0), geo.pill.clientWidth - MENU_WIDTH_PX) + geo.pill.left
  check('[1] pré-condição: o texto longo rolou o campo (scrollLeft > 0)', snap.scrollLeft > 0, snap.scrollLeft)
  check('[1] campo rolado: menu acompanha o @ visível, limitado à pílula', geo.menu !== null && Math.abs(geo.menu.left - clamped) <= MENU_ANCHOR_TOLERANCE_PX, { menuLeft: geo.menu?.left, expected: clamped, atX: geo.points[0].mirror })
  check('[1] campo rolado: menu não passa da borda direita', geo.menu !== null && geo.menu.right <= geo.pill.right + 1, { menuRight: geo.menu?.right, pillRight: geo.pill.right })

  await freshField()
  await type('a@')
  snap = await settled()
  check('[falha] "a@" (@ colado em palavra) não abre o menu', snap.menu === null && snap.expanded === 'false', { menu: snap.menu, expanded: snap.expanded })

  await freshField()
  await type('@')
  await waitFor((s) => s.menu !== null, 'menu abre com "@"')
  await press('Home')
  snap = await settled()
  check('[falha] cursor levado para antes do @ fecha o menu', snap.menu === null && snap.caret === 0, { menu: snap.menu, caret: snap.caret })
  await press('End')
  snap = await settled()
  check('[falha] cursor de volta depois do @ reabre o menu', snap.menu !== null, snap.menu)
  return {}
}

async function confirmacao() {
  resetFake()
  await goPage('Conversas')
  const ipcBefore = sendRequests().length

  await freshField()
  await type('peça a @')
  await waitFor((s) => s.menu !== null, 'menu abre')
  let snap = await chooseWith('Enter')
  check('[2] Enter escolhe Ember: texto "peça a @Ember "', snap.value === 'peça a @Ember ', snap.value)
  check('[2] só "@Ember" fica azul; o resto é texto comum', sameJson(snap.blue, ['@Ember']) && snap.plain.join('') === 'peça a  ', { blue: snap.blue, plain: snap.plain })
  check('[2] a cor da menção difere da do texto comum', snap.blueColor !== null && snap.blueColor !== snap.plainColor, { blue: snap.blueColor, plain: snap.plainColor })
  check('[2] cursor após o espaço da menção', snap.caret === snap.value.length, snap.caret)
  check('[falha] Enter com menu aberto escolhe e não envia', sendRequests().length === ipcBefore && snap.menu === null, { ipc: sendRequests().length - ipcBefore, menu: snap.menu })
  await screenshot('02-mencao-azul')

  await freshField()
  await type('@d')
  await waitFor((s) => ownsMenu(s, 'Vexa') && s.menu.length === 1, 'menu filtrado em Vexa')
  snap = await chooseWith('Tab')
  check('[2] Tab escolhe Vexa: "@Vexa " com "@Vexa" azul', snap.value === '@Vexa ' && sameJson(snap.blue, ['@Vexa']), { value: snap.value, blue: snap.blue })

  await freshField()
  await type('@')
  await waitFor((s) => s.menu !== null, 'menu abre')
  snap = await chooseWith('click', 'Vexa')
  check('[2] clique em Vexa: "@Vexa " com "@Vexa" azul', snap.value === '@Vexa ' && sameJson(snap.blue, ['@Vexa']), { value: snap.value, blue: snap.blue })
  check('[2] depois do clique o foco continua no campo', snap.focused === true, snap.focused)

  await freshField()
  await type('@Ember')
  await waitFor((s) => s.menu !== null, 'menu abre com "@Ember"')
  await press('Escape')
  snap = await settled()
  check('[3] "@Ember" + Esc: menu fecha e o texto continua "@Ember"', snap.menu === null && snap.value === '@Ember', { menu: snap.menu, value: snap.value })
  check('[3][falha] "@Ember" sem confirmação não fica azul', snap.blue.length === 0 && snap.plain.join('') === '@Ember', { blue: snap.blue, plain: snap.plain })

  await freshField()
  await type('@Ember')
  await type(' continua')
  snap = await settled()
  check('[3][falha] seguir digitando depois de "@Ember" deixa texto comum', snap.blue.length === 0 && snap.value === '@Ember continua', { blue: snap.blue, value: snap.value })

  await freshField()
  await type('oi @')
  await waitFor((s) => s.menu !== null, 'menu abre')
  snap = await chooseWith('Enter')
  check('[6] pré-condição: "oi @Ember " com "@Ember" azul', snap.value === 'oi @Ember ' && sameJson(snap.blue, ['@Ember']), { value: snap.value, blue: snap.blue })
  await press('Backspace')
  snap = await settled()
  check('[6] apagar só o espaço depois de "@Ember" mantém o azul', snap.value === 'oi @Ember' && sameJson(snap.blue, ['@Ember']), { value: snap.value, blue: snap.blue })
  await press('Backspace')
  snap = await settled()
  check('[6] apagar uma letra de "@Ember" confirmado: deixa de ser azul', snap.value === 'oi @Iar' && snap.blue.length === 0, { value: snap.value, blue: snap.blue })

  await freshField()
  await type('oi @')
  await waitFor((s) => s.menu !== null, 'menu abre')
  await chooseWith('Enter')
  await clearInput()
  await type('@Ember')
  await press('Escape')
  snap = await settled()
  check('[falha] confirmação some quando o token é apagado: "@Ember" redigitado fica comum', snap.blue.length === 0, { blue: snap.blue, value: snap.value })
  return {}
}

async function destino() {
  resetFake()
  await goPage('Conversas')
  let sent = sendRequests().length

  await freshField()
  await type('@d')
  await waitFor((s) => ownsMenu(s, 'Vexa') && s.menu.length === 1, 'menu filtrado em Vexa')
  await chooseWith('Enter')
  await type('corrige o botão')
  await sendFromField()
  let after = await waitForIdle('pedido ao Vexa até o fim')
  check('[4] "@Vexa corrige o botão" confirmado: send_request com to vexa e texto inteiro', sameJson(ipcTexts().slice(sent), [{ text: '@Vexa corrige o botão', to: 'vexa' }]), ipcTexts().slice(sent))
  check('[4] depois do envio o campo fica vazio', after.value === '', after.value)
  sent = sendRequests().length

  await freshField()
  await type('@Vexa ')
  let snap = await settled()
  check('[falha] confirmação zerada no envio: "@Vexa " digitado depois não fica azul', snap.blue.length === 0, snap.blue)

  await freshField()
  await type('@d')
  await waitFor((s) => ownsMenu(s, 'Vexa') && s.menu.length === 1, 'menu filtrado em Vexa')
  await chooseWith('Enter')
  await caretToStart()
  await type(' ')
  await caretToStart()
  await type('@i')
  await waitFor((s) => ownsMenu(s, 'Ember') && s.menu.length === 1, 'menu filtrado em Ember no começo do texto')
  await chooseWith('Enter')
  await press('End')
  await type('faz isso')
  snap = await settled()
  check('[5] pré-condição: "@Ember  @Vexa faz isso" com as duas menções azuis', snap.value === '@Ember  @Vexa faz isso' && sameJson(snap.blue, ['@Ember', '@Vexa']), { value: snap.value, blue: snap.blue })
  await sendFromField()
  await waitForIdle('pedido com duas menções até o fim')
  check('[5][falha] duas menções: destino é a primeira do texto (Ember), não a primeira escolhida (Vexa)', sameJson(ipcTexts().slice(sent), [{ text: '@Ember  @Vexa faz isso', to: 'ember' }]), ipcTexts().slice(sent))
  check('[feed] bolha pinta só a menção do destinatário (@Ember) e não a outra (@Vexa)', sameJson(await bubbleBlue('@Ember  @Vexa faz isso'), ['@Ember']), await bubbleBlue('@Ember  @Vexa faz isso'))
  sent = sendRequests().length

  await freshField()
  await type('Ember pede @Vexa')
  await waitFor((s) => s.menu !== null, 'menu abre')
  await press('Escape')
  await settled()
  await sendFromField()
  await waitForIdle('pedido com menção não confirmada até o fim')
  check('[3][falha] "@Vexa" sem confirmação não roteia por menção: vale a 6R (primeiro nome, Ember)', sameJson(ipcTexts().slice(sent), [{ text: 'Ember pede @Vexa', to: 'ember' }]), ipcTexts().slice(sent))
  check('[feed] pedido sem menção confirmada: bolha sem trecho azul', sameJson(await bubbleBlue('Ember pede @Vexa'), []), await bubbleBlue('Ember pede @Vexa'))
  sent = sendRequests().length

  await freshField()
  await type('Ember pede @')
  await waitFor((s) => s.menu !== null, 'menu abre')
  await chooseWith('click', 'Vexa')
  await type('hoje')
  await sendFromField()
  await waitForIdle('pedido com menção confirmada até o fim')
  check('[3][falha] o mesmo texto com "@Vexa" confirmado roteia para Vexa', sameJson(ipcTexts().slice(sent), [{ text: 'Ember pede @Vexa hoje', to: 'vexa' }]), ipcTexts().slice(sent))
  check('[feed] bolha do pedido ao Vexa pinta só "@Vexa"', sameJson(await bubbleBlue('Ember pede @Vexa hoje'), ['@Vexa']), await bubbleBlue('Ember pede @Vexa hoje'))
  sent = sendRequests().length

  await freshField()
  await type('@Ember')
  await waitFor((s) => s.menu !== null, 'menu abre')
  await press('Escape')
  await settled()
  await sendFromField()
  after = await waitForIdle('pedido "@Ember" até o fim')
  check('[3] "@Ember" + Esc + Enter: envia o texto inteiro, destino pela 6R (Ember)', sameJson(ipcTexts().slice(sent), [{ text: '@Ember', to: 'ember' }]), ipcTexts().slice(sent))
  return { feed: after.feed }
}

async function agentlist() {
  resetFake()
  await goPage('Conversas')
  const snapStart = await freshField()
  const createdChannels = await evaluate(`${STORE('channels')}.channels.length`)
  check('[10] AgentList, #geral e cada canal criado têm aria-pressed (5 agentes + #geral + canais) e só o canal aberto (#geral) está pressionado', snapStart.pressedCards === 6 + createdChannels && sameJson(snapStart.pressedOn, ['Abrir canal #geral']), { cards: snapStart.pressedCards, createdChannels, on: snapStart.pressedOn })

  await clickElement(MENTION_CARD_JS('Vexa'))
  let snap = await settled()
  check('[10] clique em Vexa: campo recebe "@Vexa " com "@Vexa" azul', snap.value === '@Vexa ' && sameJson(snap.blue, ['@Vexa']), { value: snap.value, blue: snap.blue })
  check('[10] o campo recebe foco, com cursor após o espaço', snap.focused === true && snap.caret === snap.value.length, { focused: snap.focused, caret: snap.caret })
  check('[falha] um clique insere uma vez só e consome a menção pendente', snap.value.split('@Vexa').length === 2 && snap.pendingMention === null, { value: snap.value, pending: snap.pendingMention })

  await clickElement(MENTION_CARD_JS('Ember'))
  snap = await settled()
  check('[10] segundo clique (Ember) acrescenta sem espaço duplo: "@Vexa @Ember "', snap.value === '@Vexa @Ember ' && sameJson(snap.blue, ['@Vexa', '@Ember']), { value: snap.value, blue: snap.blue })

  await freshField()
  await type('peça')
  await clickElement(MENTION_CARD_JS('Vexa'))
  snap = await settled()
  check('[10] com texto sem espaço final, a menção entra separada: "peça @Vexa "', snap.value === 'peça @Vexa ' && sameJson(snap.blue, ['@Vexa']), { value: snap.value, blue: snap.blue })
  return {}
}

async function espelho() {
  resetFake()
  await goPage('Conversas')
  const tolerance = MIRROR_ALIGN_TOLERANCE_PX
  const aligned = (geo) => geo.points.every((point) => point.mirror !== null && Math.abs(point.mirror - point.input) <= tolerance)

  await freshField()
  await type('abc def')
  let snap = await settled()
  let geo = await geometry([0, 3, 7])
  check('[falha] espelho tem o mesmo texto do input', snap.mirrorText === snap.value, { mirror: snap.mirrorText, value: snap.value })
  check('[falha] texto curto: espelho alinhado ao input nos índices 0, 3 e 7 (±1 px)', aligned(geo), geo.points)

  await freshField()
  await type(LONG_PHRASE.repeat(LONG_PHRASE_REPEATS))
  snap = await settled()
  const end = snap.value.length
  geo = await geometry([end - 10, end])
  check('[falha] pré-condição: texto longo rolou o campo (scrollLeft > 0)', snap.scrollLeft > 0, snap.scrollLeft)
  check('[falha] texto longo rolado: espelho alinhado ao input no fim (±1 px)', snap.mirrorText === snap.value && aligned(geo), geo.points)
  await press('Home')
  snap = await settled()
  geo = await geometry([0, 5])
  check('[falha] depois de voltar ao início (scrollLeft 0), espelho acompanha a rolagem (±1 px)', snap.scrollLeft === 0 && aligned(geo), { scrollLeft: snap.scrollLeft, points: geo.points })

  await freshField()
  await type('oi @')
  await waitFor((s) => s.menu !== null, 'menu abre')
  await chooseWith('Enter')
  await type('texto depois')
  snap = await settled()
  const afterMention = 'oi @Ember '.length
  geo = await geometry([afterMention])
  const drift = Math.abs(geo.points[0].mirror - geo.points[0].input)
  check('[falha] texto depois da menção azul continua alinhado ao input (±2 px)', snap.mirrorText === snap.value && drift <= MIRROR_MENTION_TOLERANCE_PX, { drift, points: geo.points })
  return {}
}

async function ocupado() {
  resetFake({ delayMs: 4000 })
  await goPage('Conversas')
  await sendText('@vexa longo')
  await waitFor((s) => IN_FLIGHT_STATES.includes(s.states.vexa), 'Vexa em voo')
  await freshField()
  let snap = await snapshot()
  check('[7] campo vazio com Vexa trabalhando: placeholder do status, sem destinatário', snap.placeholder === PLACEHOLDER.vexa, snap.placeholder)

  await type('@i')
  await waitFor((s) => ownsMenu(s, 'Ember') && s.menu.length === 1, 'menu filtrado em Ember')
  snap = await chooseWith('Enter')
  check('[7] "@Ember " com Ember livre: sem fantasma de fila', snap.value === '@Ember ' && snap.ghost === null, { value: snap.value, ghost: snap.ghost })

  await freshField()
  await type('@d')
  await waitFor((s) => ownsMenu(s, 'Vexa') && s.menu.length === 1, 'menu filtrado em Vexa')
  await chooseWith('Enter')
  snap = await waitFor((s) => s.ghost !== null, 'fantasma de fila aparece')
  check('[7] Vexa thinking, campo "@Vexa ": fantasma " · entra na fila dele"', snap.ghost === QUEUE_GHOST && snap.value === '@Vexa ', { ghost: snap.ghost, value: snap.value })
  check('[falha] fantasma não entra no valor do campo', !snap.value.includes('fila'), snap.value)
  await screenshot('07-fantasma-de-fila')

  await type('x')
  snap = await settled()
  check('[7] digitar "x" faz o fantasma sumir', snap.ghost === null && snap.value === '@Vexa x', { ghost: snap.ghost, value: snap.value })
  await press('Backspace')
  snap = await settled()
  check('[7] voltando a "@Vexa ", o fantasma reaparece', snap.ghost === QUEUE_GHOST, snap.ghost)

  await type('na fila')
  await press('Enter')
  const queued = await waitFor((s) => s.queue.length === 1, 'pedido ao Vexa ocupado entra na fila')
  check('[7] enviar entra na fila e não vai ao backend antes do fim', sendRequests().length === 1 && queued.queue[0].to === 'vexa', { ipc: sendRequests().length, queue: queued.queue })
  const end = await waitForIdle('fila de Vexa até o fim')
  check('[7][falha] o fantasma não vai no texto enviado', sameJson(ipcTexts(), [{ text: '@vexa longo', to: 'vexa' }, { text: '@Vexa na fila', to: 'vexa' }]), ipcTexts())
  return { feed: end.feed }
}

// Corre desde o primeiro envio: para cada envio ao IPC, guarda se o feed já tinha resposta da Ember ao usuário no instante em que ele apareceu.
function watchInvokes() {
  const observed = []
  let running = true
  const loop = (async () => {
    while (running) {
      while (observed.length < sendRequests().length) {
        const snap = await snapshot()
        observed.push({
          index: observed.length + 1,
          replied: snap.feed.some((entry) => entry.type === 'message' && entry.from === 'ember' && entry.to === 'user'),
          states: snap.states,
        })
      }
      await sleep(POLL_MS)
    }
  })()
  return {
    observed,
    async stop() {
      running = false
      await loop
    },
  }
}

async function fila() {
  resetFake({ delayMs: 3000, fail: { match: 'quebra', text: FAILED_TEXT } })
  await goPage('Conversas')
  const watcher = watchInvokes()
  const feedBase = (await snapshot()).feed.length
  await sendText('@ember primeiro')
  await waitFor((s) => sendRequests().length === 1 && IN_FLIGHT_STATES.includes(s.states.ember), 'primeiro pedido em voo')
  await sendText('segundo')
  const queued = await waitFor((s) => s.queue.length === 1, 'segundo entra na fila')
  check('[11] segundo pedido entra na fila enquanto o primeiro roda (IPC ainda 1)', sendRequests().length === 1 && queued.queue[0].text === 'segundo', { ipc: sendRequests().length, queue: queued.queue })
  check('[11] campo aceita enviar com pedido em voo (não travado)', queued.disabled === false, queued.disabled)
  await sendText('quebra')
  await sendText('terceiro')
  await waitFor((s) => emberReplies(s.feed.slice(feedBase)).includes(replyTo('terceiro')), 'resposta ao terceiro')
  const end = await waitForIdle('fila até o fim')
  await watcher.stop()
  check('[11] envios saem para o backend um por vez, na ordem de entrada', sameJson(ipcTexts(), [
    { text: '@ember primeiro', to: 'ember' },
    { text: 'segundo', to: 'ember' },
    { text: 'quebra', to: 'ember' },
    { text: 'terceiro', to: 'ember' },
  ]), ipcTexts())
  check('[11] segundo só sai depois que a resposta do primeiro já está no feed', watcher.observed[1]?.replied === true, watcher.observed[1])
  check('[falha] erro do pedido "quebra" aparece no feed', end.feed.some((entry) => entry.type === 'error' && entry.text.includes(FAILED_TEXT)), end.feed.filter((entry) => entry.type === 'error').map((entry) => entry.text))
  check('[falha] o erro não trava a fila: a Ember responde a "primeiro", "segundo" e "terceiro"', sameJson(emberReplies(end.feed.slice(feedBase)), ['@ember primeiro', 'segundo', 'terceiro'].map(replyTo)), emberReplies(end.feed.slice(feedBase)))
  check('[11] fila vazia e os dois agentes idle no fim', end.queue.length === 0 && allIdle(end), end.states)
  return { feed: end.feed }
}

async function erroPlaceholder() {
  resetFake({ fail: { match: 'quebra', text: FAILED_TEXT } })
  await goPage('Conversas')
  await sendText('@ember quebra')
  await waitFor((s) => s.feed.some((entry) => entry.type === 'error' && entry.text.includes(FAILED_TEXT)), 'erro aparece no feed')
  const end = await waitForIdle('erro até o fim')
  await goPage('Projetos')
  const snap = await waitFor((s) => s.placeholder !== null, 'campo visível em Projetos')
  check('[falha] com status Erro, a página Projetos não sobrescreve o placeholder: "Explique o que esperava"', snap.placeholder === PLACEHOLDER.erro, snap.placeholder)
  check('[falha] o status Erro vem do último erro no feed', end.feed.at(-1)?.type === 'error', end.feed.at(-1))
  return { feed: end.feed }
}

const openAgentScreen = async (name) => {
  await clickElement(`document.querySelector('aside button[aria-label="Abrir conversa de ${name}"]')`)
  await sleep(SETTLE_MS)
  await wakeBar()
  await sleep(SETTLE_MS)
}
const openGeneralScreen = async () => {
  await clickElement(`document.querySelector('aside button[aria-label="Abrir canal #geral"]')`)
  await sleep(SETTLE_MS)
  await wakeBar()
  await sleep(SETTLE_MS)
}
const QUEUE_DELAY_MS = 4000
const DONE_PLACEHOLDER = 'Peça a próxima feature'
const DONE_WAIT_MS = 25000
const ZETA_FOLDER = mkdtempSync(join(tmpdir(), 'vokia-e2e-zeta-'))
const PLANO_PROMPT = 'Quebre este pedido em lotes, com tarefas curtas por lote: '
// O onboarding não aceita pergunta (sem campo); o fluxo de novo projeto aceita.
const FLOW_PLACEHOLDER = 'Pergunte algo sobre a configuração do projeto'

async function tela() {
  resetFake({ fail: { match: 'quebra', text: FAILED_TEXT } })
  await goPage('Conversas')
  // O cenário anterior termina com "Pedido concluído": o placeholder de Concluído (15 s) vence o da tela.
  await waitFor((s) => s.placeholder !== null && s.placeholder !== DONE_PLACEHOLDER, 'status fora de Concluído', DONE_WAIT_MS)

  // placeholder segue a tela aberta
  await openAgentScreen('Vexa')
  let snap = await snapshot()
  check('[MC-1] tela do Vexa: placeholder "Mensagem para Vexa"', snap.placeholder === PLACEHOLDER.agenteVexa, snap.placeholder)
  await openAgentScreen('Ember')
  snap = await snapshot()
  check('[MC-1] tela da Ember: placeholder "Mensagem para Ember"', snap.placeholder === 'Mensagem para Ember', snap.placeholder)
  await openGeneralScreen()
  snap = await snapshot()
  check('[MC-1] tela #geral: placeholder "Mensagem para o time · #geral"', snap.placeholder === PLACEHOLDER.conversas, snap.placeholder)

  // baseline: destino de uma mensagem sem menção em #geral (comportamento de hoje)
  let sent = sendRequests().length
  await sendText('baseline sem tela')
  await waitForIdle('baseline em #geral até o fim')
  const baselineTo = ipcTexts().slice(sent)[0]?.to
  check('[MC-1] #geral sem menção: o destino não é o de um agente de tela (comportamento de hoje)', sameJson(ipcTexts().slice(sent).map((call) => call.text), ['baseline sem tela']), ipcTexts().slice(sent))
  sent = sendRequests().length

  // enviar ao agente da tela sem menção
  await openAgentScreen('Vexa')
  await sendText('bom dia na tela do vexa')
  let end = await waitForIdle('mensagem à tela do Vexa até o fim')
  check('[MC-1] tela do Vexa, sem menção: send_request vai ao Vexa com o texto digitado', sameJson(ipcTexts().slice(sent), [{ text: 'bom dia na tela do vexa', to: 'vexa' }]), ipcTexts().slice(sent))
  check('[MC-1] tela do Vexa: quem responde é o Vexa', end.feed.some((entry) => entry.type === 'message' && entry.from === 'vexa' && entry.to === 'user' && entry.text === replyTo('bom dia na tela do vexa')), end.feed.slice(-3))
  sent = sendRequests().length

  // menção vence a tela
  await freshField()
  await type('@i')
  await waitFor((s) => ownsMenu(s, 'Ember') && s.menu.length === 1, 'menu filtrado em Ember')
  await chooseWith('Enter')
  await type('faz isso')
  await sendFromField()
  await waitForIdle('menção à Ember na tela do Vexa até o fim')
  check('[MC-1] tela do Vexa com "@Ember faz isso": a menção vence a tela e vai à Ember', sameJson(ipcTexts().slice(sent), [{ text: '@Ember faz isso', to: 'ember' }]), ipcTexts().slice(sent))
  sent = sendRequests().length

  // comando / vai ao agente da tela
  await sendText('/plano checkout')
  await waitForIdle('comando /plano na tela do Vexa até o fim')
  check('[MC-1] tela do Vexa com "/plano checkout": o prompt expandido vai ao Vexa', sameJson(ipcTexts().slice(sent), [{ text: `${PLANO_PROMPT}checkout`, to: 'vexa' }]), ipcTexts().slice(sent))
  sent = sendRequests().length

  // fora de Conversas a tela aberta não vale: destino e texto voltam ao de hoje
  await goPage('Projetos')
  snap = await waitFor((s) => s.placeholder !== null, 'campo visível em Projetos')
  check('[MC-1] fora de Conversas o placeholder não é o da tela do Vexa', snap.placeholder !== PLACEHOLDER.agenteVexa, snap.placeholder)
  await sendText('fora de conversas')
  await waitForIdle('mensagem fora de Conversas até o fim')
  const outside = ipcTexts().slice(sent)
  check('[MC-1] fora de Conversas a tela do Vexa não vira destinatário', outside.length === 1 && outside[0].text === 'fora de conversas' && outside[0].to === baselineTo, { outside, baselineTo })
  sent = sendRequests().length
  await goPage('Conversas')

  // fluxo vence o placeholder da tela
  await openAgentScreen('Vexa')
  await evaluate(`${STORE('flow')}.start('novo-projeto')`)
  try {
    await sleep(SETTLE_MS * 2)
    await wakeBar()
    snap = await waitFor((s) => s.placeholder === FLOW_PLACEHOLDER, 'placeholder do fluxo', SHORT_TIMEOUT_MS)
    check('[MC-1] fluxo ativo na tela do Vexa: o placeholder do fluxo vence "Mensagem para Vexa"', snap.placeholder === FLOW_PLACEHOLDER, snap.placeholder)
  } finally {
    await evaluate(`${STORE('flow')}.finish()`)
  }
  snap = await waitFor((s) => s.placeholder === PLACEHOLDER.agenteVexa, 'placeholder volta ao da tela')
  check('[MC-1] fim do fluxo: volta "Mensagem para Vexa"', snap.placeholder === PLACEHOLDER.agenteVexa, snap.placeholder)

  // erro vence o placeholder da tela
  await sendText('quebra')
  await waitFor((s) => s.feed.some((entry) => entry.type === 'error' && entry.text.includes(FAILED_TEXT)), 'erro aparece no feed')
  end = await waitForIdle('erro na tela do Vexa até o fim')
  check('[MC-1] o pedido que falhou foi ao Vexa (destino da tela)', sameJson(ipcTexts().slice(sent), [{ text: 'quebra', to: 'vexa' }]), ipcTexts().slice(sent))
  snap = await snapshot()
  check('[MC-1] status Erro na tela do Vexa: "Explique o que esperava" vence "Mensagem para Vexa"', snap.placeholder === PLACEHOLDER.erro, snap.placeholder)
  return { feed: end.feed }
}

const sentFull = () => sendRequests().map((call) => ({ text: call.args.text, to: call.args.to, channelId: call.args.channelId ?? null, hasChannelKey: 'channelId' in call.args }))
const createChannelByStore = (name, members) => evaluate(`${STORE('channels')}.create(${JSON.stringify(name)}, ${JSON.stringify(members)}).then((channel) => channel.id)`)
const openChannelScreen = async (name) => {
  await clickElement(`document.querySelector('aside button[aria-label="Abrir canal #${name}"]')`)
  await sleep(SETTLE_MS)
  await wakeBar()
  await sleep(SETTLE_MS)
}
const panelText = () => evaluate(`document.querySelector('[data-testid="conversation-screen"]').closest('section').innerText`)
const mentionAgent = async (prefix, name) => {
  await type(prefix)
  await waitFor((s) => ownsMenu(s, name) && s.menu.length === 1, `menu filtrado em ${name}`)
  await chooseWith('Enter')
}

async function canal() {
  resetFake()
  await goPage('Conversas')
  // O diretório de dados persiste entre execuções: parte sem canais e sem histórico (mensagens órfãs cairiam em #geral).
  await evaluate(`${STORE('feed')}.clearFeed()`)
  await evaluate(`Promise.all(${STORE('channels')}.channels.map((channel) => ${STORE('channels')}.remove(channel.id)))`)
  const front = await createChannelByStore('front', ['vexa', 'kairo'])
  const withEmber = await createChannelByStore('comember', ['kairo', 'ember'])
  const ordered = await createChannelByStore('ordem', ['kairo', 'vexa'])

  // (7) placeholder segue o canal e o destinatário
  await openChannelScreen('front')
  let snap = await snapshot()
  check('[MC-3] #front {Vexa, Kairo}: placeholder "Mensagem para #front · vai para Vexa"', snap.placeholder === 'Mensagem para #front · vai para Vexa', snap.placeholder)
  await openChannelScreen('comember')
  snap = await snapshot()
  check('[MC-3] canal com a Ember: "vai para Ember" (a Ember é o padrão)', snap.placeholder === 'Mensagem para #comember · vai para Ember', snap.placeholder)
  await openChannelScreen('ordem')
  snap = await snapshot()
  check('[MC-3] canal {Kairo, Vexa}: vai ao primeiro do roster que é membro (Vexa)', snap.placeholder === 'Mensagem para #ordem · vai para Vexa', snap.placeholder)
  await openGeneralScreen()
  snap = await snapshot()
  check('[MC-3] voltando a #geral o placeholder é o da MC-1', snap.placeholder === PLACEHOLDER.conversas, snap.placeholder)

  // (3) sem menção: o destinatário do canal e o canal
  let sent = sendRequests().length
  await openChannelScreen('front')
  await sendText('bom dia no front')
  await waitForIdle('mensagem ao canal #front até o fim')
  check('[MC-3] #front sem menção: vai ao Vexa (Ember não é membro) com o channelId do canal', sameJson(sentFull().slice(sent), [{ text: 'bom dia no front', to: 'vexa', channelId: front, hasChannelKey: true }]), sentFull().slice(sent))
  const inFront = await panelText()
  check('[MC-3] a mensagem e a resposta do Vexa aparecem em #front', inFront.includes('bom dia no front') && inFront.includes('Entendi: bom dia no front'), inFront.slice(-300))
  await openGeneralScreen()
  check('[MC-3] e não aparecem em #geral', !(await panelText()).includes('bom dia no front'), (await panelText()).slice(-300))
  sent = sendRequests().length

  await openChannelScreen('comember')
  await sendText('bom dia com a ember')
  await waitForIdle('mensagem ao canal com a Ember até o fim')
  check('[MC-3] canal com a Ember, sem menção: vai à Ember com o channelId', sameJson(sentFull().slice(sent), [{ text: 'bom dia com a ember', to: 'ember', channelId: withEmber, hasChannelKey: true }]), sentFull().slice(sent))
  sent = sendRequests().length

  await openChannelScreen('ordem')
  await sendText('bom dia na ordem')
  await waitForIdle('mensagem ao canal ordem até o fim')
  check('[MC-3] canal {Kairo, Vexa}: vai ao Vexa (primeiro do roster) com o channelId', sameJson(sentFull().slice(sent), [{ text: 'bom dia na ordem', to: 'vexa', channelId: ordered, hasChannelKey: true }]), sentFull().slice(sent))
  sent = sendRequests().length

  // (1) menção a membro leva o canal; (2) menção a não membro vai sem canal
  await openChannelScreen('front')
  await freshField()
  await mentionAgent('@n', 'Kairo')
  await type('olá kairo')
  await sendFromField()
  await waitForIdle('menção à Kairo em #front até o fim')
  check('[MC-3] "@Kairo" em #front (membro): vai à Kairo com o channelId', sameJson(sentFull().slice(sent), [{ text: '@Kairo olá kairo', to: 'kairo', channelId: front, hasChannelKey: true }]), sentFull().slice(sent))
  sent = sendRequests().length

  await freshField()
  await mentionAgent('@i', 'Ember')
  await type('olá ember')
  await sendFromField()
  await waitForIdle('menção à Ember em #front até o fim')
  check('[MC-3] "@Ember" em #front (não membro): vai à Ember sem a chave channelId', sameJson(sentFull().slice(sent), [{ text: '@Ember olá ember', to: 'ember', channelId: null, hasChannelKey: false }]), sentFull().slice(sent))
  check('[MC-3] a mensagem à Ember não aparece em #front', !(await panelText()).includes('olá ember'), (await panelText()).slice(-300))
  await openAgentScreen('Ember')
  check('[MC-3] e aparece na tela da Ember', (await panelText()).includes('olá ember'), (await panelText()).slice(-300))
  sent = sendRequests().length

  // (6) canal excluído: a mensagem cai em #geral
  const ephemeral = await createChannelByStore('efemero', ['vexa', 'kairo'])
  await openChannelScreen('efemero')
  await sendText('mensagem do efemero')
  await waitForIdle('mensagem ao canal efêmero até o fim')
  check('[MC-3] canal efêmero: a mensagem vai com o channelId', sentFull().slice(sent).every((call) => call.channelId === ephemeral) && sentFull().length > sent, sentFull().slice(sent))
  check('[MC-3] a mensagem aparece em #efemero antes de excluir', (await panelText()).includes('mensagem do efemero'), (await panelText()).slice(-300))
  await evaluate(`${STORE('channels')}.remove(${ephemeral})`)
  await openGeneralScreen()
  check('[MC-3] depois de excluir o canal a mensagem passa a aparecer em #geral', (await panelText()).includes('mensagem do efemero'), (await panelText()).slice(-300))
  sent = sendRequests().length

  // (5) fila: cada pedido guarda o próprio canal
  resetFake({ delayMs: QUEUE_DELAY_MS })
  await openChannelScreen('front')
  await sendText('primeiro pedido na fila')
  await waitFor((s) => IN_FLIGHT_STATES.includes(s.states.vexa), 'Vexa em voo')
  await openChannelScreen('ordem')
  await sendText('segundo pedido na fila')
  await waitFor((s) => s.queue.length === 1, 'segundo pedido entra na fila')
  await waitForIdle('os dois pedidos até o fim')
  check('[MC-3] fila: o 1º vai com o canal front e o 2º, que esperou, com o canal ordem', sameJson(sentFull().slice(sent).map((call) => [call.text, call.channelId]), [['primeiro pedido na fila', front], ['segundo pedido na fila', ordered]]), sentFull().slice(sent))
  sent = sendRequests().length
  resetFake()

  // (4) texto que cita outro projeto descarta o canal (por último: troca o projeto da tela)
  await evaluate(`(async () => { const projects = ${STORE('projects')}; if (!projects.projects.some((project) => project.name === 'Zeta')) { await window.__TAURI_INTERNALS__.invoke('create_project', { input: { name: 'Zeta', symbol: 'folder', description: '', origin: { kind: 'folder', path: ${JSON.stringify(ZETA_FOLDER)} } } }); await projects.load() } })()`)
  await openChannelScreen('front')
  await sendText('bom dia no projeto Zeta')
  await waitFor(() => sendRequests().length > sent, 'pedido ao outro projeto chega ao backend')
  await waitForIdle('pedido ao outro projeto até o fim')
  const crossProject = sentFull().slice(sent)
  check('[MC-3] texto que cita outro projeto: o pedido sai sem a chave channelId', crossProject.length === 1 && crossProject[0].text === 'bom dia no projeto Zeta' && crossProject[0].hasChannelKey === false, crossProject)
  return {}
}

const runners = { placeholders, menu, confirmacao, destino, agentlist, espelho, ocupado, fila, 'erro-placeholder': erroPlaceholder, tela, canal }

function nextRunNumber() {
  return readdirSync(RUNS_DIR).filter((file) => file.startsWith(`${SCENARIO}-run`) && file.endsWith('.json')).length + 1
}

function loadRuns() {
  return readdirSync(RUNS_DIR)
    .filter((file) => file.endsWith('.json') && file.includes('-run'))
    .map((file) => JSON.parse(readFileSync(join(RUNS_DIR, file), 'utf8')))
    .sort((a, b) => (a.scenario === b.scenario ? a.run - b.run : SCENARIOS.indexOf(a.scenario) - SCENARIOS.indexOf(b.scenario)))
}

function renderResult(runs) {
  const lines = [
    '# Resultado · Etapa 13 · Campo de pedido e @ (006, 007)',
    '',
    'Gerado por `e2e/campo-pedido.cdp.mjs` a partir de `e2e/evidencias-campo-pedido/inline/*-run*.json` (modelo de menção inline: menção azul no texto, menu acima do @, sem chip). App Tauri real (`tauri dev`, devUrl `http://localhost:1441`, CDP do WebView2 na porta 9243) com o CLI falso de `e2e/fake-claude/`. Roteiro: `e2e/campo-pedido-rodar.sh`. Os números entre colchetes são os critérios de aceite da nota da etapa; `[falha]` marca as formas de falha.',
    '',
    '## Execuções',
    '',
    '| Cenário | Execução | Início (UTC) | Checks | Resultado |',
    '|---|---|---|---|---|',
  ]
  for (const run of runs) {
    const passed = run.checks.filter((item) => item.passed).length
    lines.push(`| ${run.scenario} | ${run.run} | ${run.startedAt} | ${passed} de ${run.checks.length} | ${passed === run.checks.length ? 'PASSOU' : 'FALHOU'} |`)
  }
  lines.push('', '## Checks por execução', '')
  for (const run of runs) {
    lines.push(`### ${run.scenario} · execução ${run.run}`, '')
    for (const item of run.checks) {
      lines.push(`- ${item.passed ? 'PASSOU' : 'FALHOU'} · ${item.name} · ${JSON.stringify(item.detail).slice(0, 220)}`)
    }
    lines.push('')
  }
  lines.push('## Prova de mutação (2026-10-31)', '')
  lines.push('Uma linha de produção alterada por vez; cada arquivo foi restaurado a partir de cópia e o sha256 conferido. As execuções mutadas aparecem como FALHOU nas tabelas acima (destino 6, agentlist 5, fila 5 e 6).', '')
  lines.push('| Mutação | Arquivo | Cenário | Resultado |', '|---|---|---|---|')
  lines.push('| Bolha pinta qualquer menção (`new Set(AGENTS.map((agent) => agent.id))`) | `MessageEntry.vue` | destino | PEGOU: 2 checks de bolha falham (`["@Ember","@Vexa"]` e `["@Vexa"]` sem menção confirmada) |')
  lines.push('| `takePendingMention()` dentro do `find` | `ActionBar.vue` | agentlist | PEGOU: 5 de 6 checks falham (campo continua vazio) |')
  lines.push('| `drain` sem trava (`if (false as boolean)`) | `useTeam.ts` | fila | PEGOU: `tempo esgotado: segundo entra na fila`. A execução 5 passou porque o app ainda rodava o store antigo (sem recarregar a página); inválida, repetida na execução 6 depois de `Page.reload` |', '')
  lines.push('## Não verificado', '')
  lines.push('- Rascunho e menções confirmadas preservados quando `send` devolve false (offline): o check_connection é TCP real para api.anthropic.com e a emulação de rede do CDP tira a barra do ar em vez de fazer o envio falhar.')
  lines.push('- Placeholder do status Pausado: não há como provocar o status no app com o CLI falso.')
  lines.push('- Dois drains simultâneos: coberto indiretamente pela ordem do IPC (cada pedido só sai depois da resposta do anterior); não há instrumentação da concorrência do drain.')
  lines.push('- Regressão de `e2e/mencoes.cdp.mjs`: seus cenários dependem do chip, removido neste modelo, e não fazem parte desta execução.', '')
  return lines.join('\n')
}

async function main() {
  if (!SCENARIOS.includes(SCENARIO)) {
    throw new Error(`cenário inválido: ${SCENARIO} (use ${SCENARIOS.join(', ')})`)
  }
  mkdirSync(RUNS_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  observeIpc(socket)
  await send('Fetch.enable', { patterns: [{ urlPattern: '*ipc.localhost*', requestStage: 'Request' }] })
  const startedAt = new Date().toISOString()
  let extra = {}
  try {
    await waitForAppMount()
    await selectBaseProject(evaluate)
    extra = await runners[SCENARIO]()
  } catch (error) {
    const page = await evaluate(`({ forms: document.querySelectorAll('form').length, input: Boolean(${INPUT_EL}), text: document.body.innerText.slice(-400) })`).catch(() => null)
    check('execução concluída sem erro de roteiro', false, { message: String(error.message), page })
  } finally {
    socket.close()
  }
  const run = nextRunNumber()
  const record = { scenario: SCENARIO, run, startedAt, checks, feed: extra.feed ?? lastSnapshot?.feed ?? [], ipc: ipcTexts(), timeline }
  writeFileSync(join(RUNS_DIR, `${SCENARIO}-run${run}.json`), JSON.stringify(record, null, 2))
  writeFileSync(RESULT_PATH, renderResult(loadRuns()))
  for (const item of checks) {
    console.log(`${item.passed ? 'PASSOU' : 'FALHOU'} | ${SCENARIO} run${run} | ${item.name} | ${JSON.stringify(item.detail)}`)
  }
  const failed = checks.filter((item) => !item.passed).length
  console.log(`RESUMO | ${SCENARIO} run${run} | ${checks.length - failed} de ${checks.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
