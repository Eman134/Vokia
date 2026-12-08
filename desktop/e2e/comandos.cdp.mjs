import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { selectBaseProject } from './cdp-comum.mjs'
import { STORE, APP_MOUNTED_JS } from './store-acessor.mjs'

const CDP_PORT = process.env.COMANDOS_CDP_PORT ?? process.env.CAMPO_CDP_PORT ?? '9243'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const APP_URL_PREFIX = process.env.COMANDOS_APP_URL ?? process.env.CAMPO_APP_URL ?? 'http://localhost:1441'
const OUT_DIR = 'e2e/evidencias-comandos'
const RUNS_DIR = join(OUT_DIR, 'inline')
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR ?? join(OUT_DIR, 'fake')
const FAKE_CONFIG = join(FAKE_DIR, 'fake-config.json')
const RESULT_PATH = 'e2e/RESULTADO-comandos.md'
const SCENARIO = process.argv[2]
const SCENARIOS = ['lista', 'gatilho', 'teclado', 'expansao', 'arroba', 'destaque']
const POLL_MS = 100
const SETTLE_MS = 300
const RENDER_MS = 150
const APP_MOUNT_TIMEOUT_MS = 60000
const STEP_TIMEOUT_MS = 120000
const QUIET_MS = 2000
const MENU_ANCHOR_TOLERANCE_PX = 4
const MENU_WIDTH_PX = { command: 300, mention: 260 }
const MENU_WIDTH_TOLERANCE_PX = 1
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
  ArrowDown: { code: 'ArrowDown', vk: 40 },
  Home: { code: 'Home', vk: 36, commands: ['moveToBeginningOfLine'] },
  End: { code: 'End', vk: 35, commands: ['moveToEndOfLine'] },
}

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
    menus: [...document.querySelectorAll('[role="listbox"]')].map((box) => ({
      kind: box.getAttribute('aria-label') === 'Comandos' ? 'command' : 'mention',
      options: [...box.querySelectorAll('[role="option"]')].map((option) => ({
        text: option.textContent.trim(),
        disabled: option.getAttribute('aria-disabled') === 'true',
        dimmed: option.classList.contains('opacity-40'),
        selected: option.getAttribute('aria-selected') === 'true',
      })),
    })),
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

async function selectAll() {
  await sendKey({ key: 'a', code: 'KeyA', vk: 65, modifiers: CTRL_MODIFIER, commands: ['selectAll'] })
}

async function clearInput() {
  const { value } = await snapshot()
  if (value === '') {
    return
  }
  await sendKey({ key: 'a', code: 'KeyA', vk: 65, modifiers: CTRL_MODIFIER, commands: ['selectAll'] })
  await press('Backspace')
}

async function freshField() {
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

async function sendFromField() {
  const before = sendRequests().length
  await press('Enter')
  await waitFor(() => sendRequests().length > before, 'pedido chega ao backend')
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
async function goPage(label) {
  await clickElement(RAIL_JS(label))
  await sleep(SETTLE_MS)
}
const COMMANDS = [
  { id: '/plano', description: 'quebrar o pedido em lotes', enabled: true },
  { id: '/revisar', description: 'chamar o revisor agora', enabled: true },
  { id: '/pausar', description: 'pausar um agente ou o time', enabled: false },
  { id: '/lembrar', description: 'salvar um fato na memória', enabled: false },
]
const PLANO_PROMPT = 'Quebre este pedido em lotes, com tarefas curtas por lote: '
const PLANO_PROMPT_TRIMMED = PLANO_PROMPT.trimEnd()
const REVISAR_PROMPT = 'Faça agora a revisão do que foi feito até aqui. '

const menuOfKind = (snap, kind) => snap.menus.find((menu) => menu.kind === kind) ?? null
const onlyMenu = (snap, kind) => snap.menus.length === 1 && snap.menus[0].kind === kind
const optionTexts = (menu) => (menu === null ? [] : menu.options.map((option) => option.text))
const hasOption = (menu, name) => menu !== null && menu.options.some((option) => option.text.includes(name))
const selectedIndex = (menu) => (menu === null ? -1 : menu.options.findIndex((option) => option.selected))
const sentSince = (count) => ipcTexts().slice(count)

async function openCommands(text = '/') {
  await freshField()
  await type(text)
  return waitFor((s) => menuOfKind(s, 'command') !== null, `lista de comandos abre com "${text}"`)
}

async function sendAndWait(description) {
  await sendFromField()
  return waitForIdle(description)
}

async function lista() {
  resetFake()
  await goPage('Conversas')
  let snap = await openCommands('/')
  const commands = menuOfKind(snap, 'command')
  const geo = await geometry([0])
  check('[1] "/" no campo vazio lista /plano, /revisar, /pausar e /lembrar com as descrições, nessa ordem', commands.options.length === COMMANDS.length && COMMANDS.every((command, index) => commands.options[index].text.includes(command.id) && commands.options[index].text.includes(command.description)), optionTexts(commands))
  check('[5] /pausar e /lembrar com aria-disabled="true" e opacidade reduzida; /plano e /revisar normais', sameJson(commands.options.map((option) => [option.disabled, option.dimmed]), COMMANDS.map((command) => [!command.enabled, !command.enabled])), commands.options.map((option) => [option.disabled, option.dimmed]))
  check('[1] lista com 300 px de largura', geo.menu !== null && Math.abs(geo.menu.right - geo.menu.left - MENU_WIDTH_PX.command) <= MENU_WIDTH_TOLERANCE_PX, geo.menu && geo.menu.right - geo.menu.left)
  check('[2] primeiro comando destacado ao abrir', selectedIndex(commands) === 0, selectedIndex(commands))
  check('[1] lista acima da pílula', geo.menu !== null && geo.menu.bottom <= geo.pill.top + 1, { menuBottom: geo.menu?.bottom, pillTop: geo.pill.top })
  check('[1] borda esquerda da lista sobre o "/" (±4 px)', geo.menu !== null && Math.abs(geo.menu.left - geo.points[0].mirror) <= MENU_ANCHOR_TOLERANCE_PX, { menuLeft: geo.menu?.left, slashX: geo.points[0].mirror })
  check('[1] lista não passa da borda direita da pílula', geo.menu !== null && geo.menu.right <= geo.pill.right + 1, { menuRight: geo.menu?.right, pillRight: geo.pill.right })
  check('[7] só a lista de comandos está aberta (sem menu de @)', onlyMenu(snap, 'command'), snap.menus.map((menu) => menu.kind))
  check('[2] com a lista aberta o campo continua em foco', snap.focused === true, snap.focused)
  await screenshot('14-lista-de-comandos')

  await type('p')
  snap = await settled()
  const afterP = menuOfKind(snap, 'command')
  check('[2] digitar "p" filtra por prefixo: /plano e /pausar', snap.value === '/p' && afterP !== null && afterP.options.length === 2 && hasOption(afterP, '/plano') && hasOption(afterP, '/pausar'), { value: snap.value, options: optionTexts(afterP) })
  await type('l')
  snap = await settled()
  const afterL = menuOfKind(snap, 'command')
  check('[2] digitar "l" deixa só /plano e o campo continua digitável', snap.value === '/pl' && afterL !== null && afterL.options.length === 1 && hasOption(afterL, '/plano'), { value: snap.value, options: optionTexts(afterL) })

  await press('Backspace')
  await press('Backspace')
  snap = await settled()
  check('[3] com "/" sozinho a lista segue aberta', snap.value === '/' && menuOfKind(snap, 'command') !== null, snap.value)
  await press('Backspace')
  snap = await settled()
  check('[3] apagar o "/" fecha a lista', snap.value === '' && snap.menus.length === 0, { value: snap.value, menus: snap.menus.length })
  return {}
}

async function gatilho() {
  resetFake()
  await goPage('Conversas')

  await freshField()
  await type('peça /')
  let snap = await settled()
  check('[3][falha] "/" no meio do texto ("peça /") não abre a lista', snap.menus.length === 0 && snap.expanded === 'false', { menus: snap.menus.length, expanded: snap.expanded })

  await freshField()
  await type('a/')
  snap = await settled()
  check('[3][falha] "a/" (/ colado em palavra) não abre a lista', snap.menus.length === 0, snap.menus.length)

  await freshField()
  await type(' /')
  snap = await settled()
  check('[3][falha] "/" depois de um espaço inicial (posição 1) não abre a lista', snap.menus.length === 0, snap.menus.length)

  await openCommands('/')
  await press('Home')
  snap = await settled()
  check('[3][falha] cursor antes do "/" fecha a lista', snap.menus.length === 0 && snap.caret === 0, { menus: snap.menus.length, caret: snap.caret })
  await press('End')
  snap = await settled()
  check('[3][falha] cursor de volta depois do "/" reabre a lista', menuOfKind(snap, 'command') !== null, snap.menus.length)

  await freshField()
  await type('/plano ')
  snap = await settled()
  check('[3] espaço depois do comando fecha a lista', snap.menus.length === 0 && snap.value === '/plano ', { menus: snap.menus.length, value: snap.value })
  check('[falha] comando digitado não fica azul (só menções)', snap.blue.length === 0, snap.blue)
  return {}
}

async function teclado() {
  resetFake()
  await goPage('Conversas')
  const sent = sendRequests().length

  await openCommands('/')
  await press('Escape')
  let snap = await settled()
  check('[6] Esc fecha a lista e o campo continua "/"', snap.menus.length === 0 && snap.value === '/', { menus: snap.menus.length, value: snap.value })

  await openCommands('/')
  snap = await chooseWith('Enter')
  check('[4] Enter escolhe o primeiro comando: "/plano " com cursor depois do espaço', snap.value === '/plano ' && snap.caret === '/plano '.length, { value: snap.value, caret: snap.caret })
  check('[6] Enter com a lista aberta não envia', sendRequests().length === sent && snap.menus.length === 0, { ipc: sendRequests().length - sent, menus: snap.menus.length })
  check('[4][falha] o comando inserido não fica azul e não vira chip', snap.blue.length === 0 && snap.chips === 0, { blue: snap.blue, chips: snap.chips })

  await openCommands('/')
  await press('ArrowDown')
  snap = await chooseWith('Enter')
  check('[4] seta para baixo + Enter escolhe /revisar', snap.value === '/revisar ', snap.value)

  await openCommands('/r')
  snap = await chooseWith('Tab')
  check('[4] "/r" + Tab escolhe /revisar', snap.value === '/revisar ', snap.value)

  await openCommands('/')
  snap = await chooseWith('click', '/plano')
  check('[4] clique em /plano insere "/plano " e mantém o foco', snap.value === '/plano ' && snap.focused === true, { value: snap.value, focused: snap.focused })

  for (const command of COMMANDS.filter((item) => !item.enabled)) {
    const prefix = command.id.slice(0, 3)
    const outcomes = []
    await openCommands(prefix)
    for (const how of ['Enter', 'Tab', 'click']) {
      snap = await chooseWith(how, command.id)
      outcomes.push({ how, value: snap.value })
    }
    check(`[5] ${command.id} (desabilitado) não é escolhível por Enter, Tab nem clique`, outcomes.every((outcome) => outcome.value === prefix) && sendRequests().length === sent, { outcomes, ipc: sendRequests().length - sent })
  }
  return {}
}

async function expansao() {
  resetFake()
  await goPage('Conversas')
  let sent = sendRequests().length

  await openCommands('/')
  await chooseWith('Enter')
  await type('checkout')
  let snap = await settled()
  check('[4] o campo mostra "/plano checkout" antes de enviar', snap.value === '/plano checkout', snap.value)
  await sendAndWait('pedido /plano até o fim')
  check('[4] "/plano checkout" manda à Ember o prompt do /plano seguido de "checkout"', sameJson(sentSince(sent), [{ text: `${PLANO_PROMPT}checkout`, to: 'ember' }]), sentSince(sent))
  check('[falha] o "/plano" literal não chega ao agente e o pedido sai uma vez só', sentSince(sent).length === 1 && !sentSince(sent)[0].text.startsWith('/plano'), sentSince(sent))
  sent = sendRequests().length

  await openCommands('/')
  await chooseWith('Enter')
  await sendAndWait('pedido /plano sozinho até o fim')
  check('[falha] "/plano" sozinho envia o prompt sem espaço final', sameJson(sentSince(sent), [{ text: PLANO_PROMPT_TRIMMED, to: 'ember' }]), sentSince(sent))
  sent = sendRequests().length

  await openCommands('/r')
  await chooseWith('Tab')
  await type('agora')
  await sendAndWait('pedido /revisar até o fim')
  check('[4] "/revisar agora" manda à Ember o prompt do /revisar seguido de "agora"', sameJson(sentSince(sent), [{ text: `${REVISAR_PROMPT}agora`, to: 'ember' }]), sentSince(sent))
  sent = sendRequests().length

  await openCommands('/')
  await chooseWith('Enter')
  await type('checkout @')
  await waitFor((s) => onlyMenu(s, 'mention'), 'menu de @ abre depois do comando')
  snap = await chooseWith('click', 'Vexa')
  check('[7] depois do comando, "@" abre o menu de menções e escolher insere "@Vexa " azul', snap.value === '/plano checkout @Vexa ' && sameJson(snap.blue, ['@Vexa']), { value: snap.value, blue: snap.blue })
  await sendAndWait('pedido /plano com @Vexa até o fim')
  check('[4][falha] "/plano checkout @Vexa" (Vexa confirmado) vai a Vexa com o prompt expandido', sameJson(sentSince(sent), [{ text: `${PLANO_PROMPT}checkout @Vexa`, to: 'vexa' }]), sentSince(sent))
  sent = sendRequests().length

  await freshField()
  await type('/foo bar')
  await settled()
  await sendAndWait('pedido com / desconhecido até o fim')
  check('[falha] "/foo bar" (comando desconhecido) segue como texto normal, destino padrão Ember', sameJson(sentSince(sent), [{ text: '/foo bar', to: 'ember' }]), sentSince(sent))
  sent = sendRequests().length

  await freshField()
  await type('/pausar x')
  await settled()
  await sendAndWait('pedido com comando desabilitado até o fim')
  check('[falha] "/pausar x" digitado inteiro (desabilitado) segue como texto normal', sameJson(sentSince(sent), [{ text: '/pausar x', to: 'ember' }]), sentSince(sent))
  return {}
}

async function arroba() {
  resetFake()
  await goPage('Conversas')

  await freshField()
  await type('peça a @')
  let snap = await waitFor((s) => menuOfKind(s, 'mention') !== null, 'menu de @ abre')
  const geo = await geometry([snap.value.length - 1])
  check('[7] regressão @: "peça a @" abre só o menu de menções com Ember e Vexa', onlyMenu(snap, 'mention') && hasOption(menuOfKind(snap, 'mention'), 'Ember') && hasOption(menuOfKind(snap, 'mention'), 'Vexa'), snap.menus)
  check('[7] regressão @: menu acima da pílula, com a borda esquerda sobre o @ (±4 px)', geo.menu !== null && geo.menu.bottom <= geo.pill.top + 1 && Math.abs(geo.menu.left - geo.points[0].mirror) <= MENU_ANCHOR_TOLERANCE_PX, { menuLeft: geo.menu?.left, menuBottom: geo.menu?.bottom, atX: geo.points[0].mirror, pillTop: geo.pill.top })
  check('[7] regressão @: menu de menções com 260 px de largura', geo.menu !== null && Math.abs(geo.menu.right - geo.menu.left - MENU_WIDTH_PX.mention) <= MENU_WIDTH_TOLERANCE_PX, geo.menu && geo.menu.right - geo.menu.left)
  snap = await chooseWith('Enter')
  check('[7] regressão @: Enter insere "peça a @Ember " com "@Ember" azul', snap.value === 'peça a @Ember ' && sameJson(snap.blue, ['@Ember']), { value: snap.value, blue: snap.blue })
  // Com a barra expandida (campo em foco) o botão Decisões aparece mesmo sem pendência (showDecisionsButton, ActionBar.vue:177).
  check('[7] regressão @: sem chip e com o botão Decisões da barra expandida', snap.chips === 0 && snap.decisions === true, { chips: snap.chips, decisions: snap.decisions })

  await freshField()
  await type('/')
  snap = await waitFor((s) => s.menus.length > 0, 'lista abre')
  check('[7] "/" abre só a lista de comandos', onlyMenu(snap, 'command'), snap.menus.map((menu) => menu.kind))
  await press('Backspace')
  await type('@')
  snap = await waitFor((s) => s.menus.length > 0, 'menu de @ abre')
  check('[7] "@" no campo vazio abre só o menu de menções', onlyMenu(snap, 'mention'), snap.menus.map((menu) => menu.kind))
  await press('Backspace')
  await type('/ @')
  snap = await waitFor((s) => s.menus.length > 0, 'menu abre com "/ @"')
  check('[7][falha] "/ @": menus de @ e / nunca abertos juntos (só o de menções)', onlyMenu(snap, 'mention'), snap.menus.map((menu) => menu.kind))

  await freshField()
  await type('oi @')
  await waitFor((s) => menuOfKind(s, 'mention') !== null, 'menu de @ abre')
  await chooseWith('Enter')
  await press('Backspace')
  await press('Backspace')
  snap = await settled()
  check('[7] regressão @: apagar uma letra de "@Ember" confirmado deixa de ser azul', snap.value === 'oi @Iar' && snap.blue.length === 0, { value: snap.value, blue: snap.blue })

  await freshField()
  await clickElement(MENTION_CARD_JS('Vexa'))
  snap = await settled()
  check('[7] regressão @: clique no agente da lista insere "@Vexa " azul com foco', snap.value === '@Vexa ' && sameJson(snap.blue, ['@Vexa']) && snap.focused === true, { value: snap.value, blue: snap.blue, focused: snap.focused })
  return {}
}

async function destaque() {
  resetFake()
  await goPage('Conversas')

  await freshField()
  await type('@')
  await waitFor((s) => menuOfKind(s, 'mention') !== null, 'menu de @ abre')
  await press('ArrowDown')
  let snap = await settled()
  check('[falha] pré-condição: no menu de @ o segundo agente (Vexa) está destacado', selectedIndex(menuOfKind(snap, 'mention')) === 1, selectedIndex(menuOfKind(snap, 'mention')))
  await selectAll()
  await type('/')
  snap = await waitFor((s) => menuOfKind(s, 'command') !== null, 'lista de comandos abre no lugar do menu de @')
  check('[falha] trocar de @ para / zera o destaque: /plano (primeiro) destacado, não /revisar', onlyMenu(snap, 'command') && selectedIndex(menuOfKind(snap, 'command')) === 0, { menus: snap.menus.map((menu) => menu.kind), selected: selectedIndex(menuOfKind(snap, 'command')) })

  await press('ArrowDown')
  snap = await settled()
  check('[falha] pré-condição: na lista de comandos o segundo (/revisar) está destacado', selectedIndex(menuOfKind(snap, 'command')) === 1, selectedIndex(menuOfKind(snap, 'command')))
  await selectAll()
  await type('@')
  snap = await waitFor((s) => menuOfKind(s, 'mention') !== null, 'menu de @ abre no lugar da lista')
  check('[falha] trocar de / para @ zera o destaque: Ember (primeiro) destacada', onlyMenu(snap, 'mention') && selectedIndex(menuOfKind(snap, 'mention')) === 0, { menus: snap.menus.map((menu) => menu.kind), selected: selectedIndex(menuOfKind(snap, 'mention')) })
  return {}
}

const runners = { lista, gatilho, teclado, expansao, arroba, destaque }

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
    '# Resultado · Etapa 14 · Comandos com / (008)',
    '',
    'Gerado por `e2e/comandos.cdp.mjs` a partir de `e2e/evidencias-comandos/inline/*-run*.json`. App Tauri real (`tauri dev`, devUrl `http://localhost:1441`, CDP do WebView2 na porta 9243) com o CLI falso de `e2e/fake-claude/`. Roteiro: `e2e/comandos-rodar.sh`. Os números entre colchetes são os critérios de aceite da nota da etapa; `[falha]` marca as formas de falha.',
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
    check('execução concluída sem erro de roteiro', false, String(error.message))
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

