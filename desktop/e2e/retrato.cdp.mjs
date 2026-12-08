import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { TEAM_AGENTS, TEAM_LISTING_JS, TEAM_NAMES } from './time-fixture.mjs'

const CDP_PORT = process.env.RETRATO_CDP_PORT ?? '9222'
const APP_URL = process.env.RETRATO_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-retrato'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-retrato.md'
// Os cenários de menção (critério 5) descrevem o campo antigo (chip de destinatário); a AV-2 não os toca.
const SKIP_MENTION_SCENARIOS = process.env.RETRATO_SEM_MENCOES === '1'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const MOUNT_ID = 'retrato-e2e'
const READY_ATTEMPTS = 100
const READY_POLL_MS = 200
const RENDER_WAIT_MS = 120
const WAIT_TIMEOUT_MS = 5000
const POLL_MS = 50
const CAPTURE_PADDING_PX = 16
const MENU_SCALE = 2
const INPUT_SELECTOR = 'form input[role="combobox"]'
const CHIP_SELECTOR = 'form span.bg-accent-soft'
const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const CHIP_REMOVE_EL = `document.querySelector('form button[aria-label^="Remover destinatário"]')`
const OPTION_VEXA_EL = `[...document.querySelectorAll('[role="option"]')].find((option) => option.textContent.includes('Vexa'))`
const CARD_VEXA_EL = `[...document.querySelectorAll('aside button')].find((button) => button.textContent.includes('Vexa'))`
const DEFAULT_PLACEHOLDER = 'Peça algo ao time'
const CTRL_MODIFIER = 2
const KEY_MAP = {
  Enter: { key: 'Enter', code: 'Enter', vk: 13, text: '\r' },
  Escape: { key: 'Escape', code: 'Escape', vk: 27 },
  ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', vk: 40 },
  ArrowUp: { key: 'ArrowUp', code: 'ArrowUp', vk: 38 },
  Backspace: { key: 'Backspace', code: 'Backspace', vk: 8, commands: ['deleteBackward'] },
}
const PORTRAIT_SIZES_SPEC = [96, 72, 40, 32, 30, 28, 24, 22]
const PORTRAIT_IDS_SPEC = ['ember', 'vexa', 'bia', 'kairo', 'leo', 'sentry', 'oracle']
const REGISTRY_IDS_SPEC = TEAM_AGENTS.map((agent) => agent.id)
const REGISTRY_AVATARS_SPEC = Object.fromEntries(TEAM_AGENTS.map((agent) => [agent.id, agent.avatar]))
const REGISTRY_NAME_BY_ID = Object.fromEntries(TEAM_AGENTS.map((agent) => [agent.id, agent.name]))
const TEAM_NAMES_SPEC = TEAM_NAMES.join(',')
const TEAM_PORTRAIT_LABELS_SPEC = TEAM_NAMES.map((name) => `Avatar de ${name}`)
const DEFAULT_PORTRAIT_SIZE_SPEC = 96
const CONTRAST_MIN = 3
const HOVER_SETTLE_MS = 400
const PILL_EL = `document.querySelector('form:has(input[role="combobox"])')`
const THEMES = [
  { id: 'light', nome: 'claro' },
  { id: 'dark', nome: 'escuro' },
]
const CRITERIOS = {
  1: 'who="kairo" sem size ocupa 96 × 96 e tem aria-label "Avatar de Kairo"',
  2: 'who="xyz" mostra um perfil de avatar válido e estável',
  3: 'size=72 ocupa 72 × 72',
  4: 'AgentList e MentionMenu mostram os retratos dos cinco agentes do registro, distintos entre si',
  5: 'Lista de menções mantém altura de item, filtro, setas e Enter (cenários 1 a 8 de RESULTADO-mencoes.md)',
}
const EVIDENCIA = {
  1: 'inspecao-claro.json, inspecao-escuro.json, retratos-claro.png, retratos-escuro.png',
  2: 'inspecao-claro.json, inspecao-escuro.json',
  3: 'inspecao-claro.json, inspecao-escuro.json, retratos-claro.png',
  4: 'lista-claro.json, menu-claro.png, menu-escuro.png',
  5: 'cenarios-mencao.json, menu-claro.png, menu-escuro.png',
}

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
      if (cmd === 'list_projects') return Promise.resolve([{ id: 1, name: 'retrato-e2e', path: 'C:/retrato-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }])
      if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
      if (cmd.startsWith('plugin:event|listen')) return Promise.resolve(nextId++)
      return Promise.resolve(null)
    },
  }
})()`

const results = []
const observations = []
const notVerified = [
  'Resposta real do agente: "Vexa pensando", resposta do Vexa no feed e "Ember pensando" (dependem do backend CLI).',
  'Legenda "Para Vexa" e bolha do usuário no feed (chegam por eventos do backend; o IPC simulado não os emite).',
  'Delegação Ember → Vexa com chip ausente (depende da resposta da Ember).',
  'Rede real desligada: a queda foi simulada com os eventos offline/online do navegador, não com a rede.',
  'Escolher Ember pelo chip (decisão 5 do plano de menções).',
  'Temas e não regressão do PLAN Arquitetura: fora do roteiro deste reteste.',
]
let send

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function check(criterio, nome, esperado, obtido) {
  const passed = JSON.stringify(esperado) === JSON.stringify(obtido)
  results.push({ criterio, nome, passed, esperado, obtido })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${criterio} | ${nome} | esperado ${JSON.stringify(esperado)} | obtido ${JSON.stringify(obtido)}`)
}

function luminance(rgb) {
  const [r, g, b] = rgb.match(/\d+/g).map((channel) => {
    const value = Number(channel) / 255
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a, b) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (light + 0.05) / (dark + 0.05)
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
  await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })
  await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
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

const pointOf = (elementJs) =>
  evaluate(`(() => {
    const el = ${elementJs}
    if (!el) return null
    el.scrollIntoView({ block: 'center' })
    const box = el.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)

// O campo compacto fica fora da pílula (sr-only): o mouse entra pela pílula, ela cresce, e só então o campo é medido e clicado.
async function clickElement(elementJs) {
  if (elementJs === INPUT_EL) {
    const pill = await pointOf(PILL_EL)
    await send('Input.dispatchMouseEvent', { x: pill.x, y: pill.y, type: 'mouseMoved' })
    await wait(HOVER_SETTLE_MS)
  }
  const point = await pointOf(elementJs)
  if (point === null) throw new Error(`elemento não encontrado: ${elementJs}`)
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(RENDER_WAIT_MS)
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

const snapshot = () => call(readComposer, INPUT_SELECTOR, CHIP_SELECTOR)
const ipcCalls = (cmd) => evaluate(`window.__IPC_LOG__.filter((call) => call.cmd === ${JSON.stringify(cmd)}).map((call) => call.args)`)

async function sendText(typed) {
  const before = (await ipcCalls('send_request')).length
  await clickElement(INPUT_EL)
  await type(typed)
  await press('Enter')
  await waitFor(`window.__IPC_LOG__.filter((call) => call.cmd === 'send_request').length > ${before}`, 'envio ao IPC')
  const request = (await ipcCalls('send_request')).at(-1)
  return { to: request?.to, text: request?.text }
}

function readComposer(inputSelector, chipSelector) {
  const input = document.querySelector(inputSelector)
  const chip = document.querySelector(chipSelector)
  const portraitOf = (el) => el.querySelector('svg[role="img"]')?.getAttribute('aria-label') ?? null
  return {
    online: input !== null,
    value: input?.value ?? null,
    placeholder: input?.placeholder ?? null,
    expanded: input?.getAttribute('aria-expanded') ?? null,
    inputFocused: document.activeElement === input,
    options: [...document.querySelectorAll('[role="listbox"] [role="option"]')].map((option) => ({
      name: option.querySelector('b.font-medium')?.textContent.trim(),
      selected: option.getAttribute('aria-selected'),
      height: option.getBoundingClientRect().height,
      portrait: portraitOf(option),
    })),
    emptyMenu: document.querySelector('[role="listbox"]') === null && document.body.innerText.includes('Nenhum agente'),
    chip: chip ? chip.childNodes[0].textContent.trim() : null,
    status: document.querySelector('form span.w-32')?.textContent.trim() ?? null,
    pressedCards: [...document.querySelectorAll('aside button[aria-pressed="true"]')].map((button) => button.textContent),
    userBubbles: document.querySelectorAll('div.justify-end p').length,
    offlineBar: document.body.innerText.includes('Sem conexão'),
    cards: [...document.querySelectorAll('aside button')]
      .filter((button) => button.querySelector('svg[role="img"]'))
      .map((button) => ({ text: button.textContent.trim(), portrait: portraitOf(button), svg: button.querySelector('svg').outerHTML })),
  }
}

function readMenuItems(listboxSelector) {
  return [...document.querySelectorAll(`${listboxSelector} [role="option"]`)].map((option) => ({
    name: option.querySelector('b.font-medium')?.textContent.trim(),
    portrait: option.querySelector('svg[role="img"]')?.getAttribute('aria-label') ?? null,
    svg: option.querySelector('svg[role="img"]')?.outerHTML ?? null,
    ariaHiddenWrapper: option.querySelector('svg[role="img"]')?.closest('[aria-hidden="true"]') !== null,
    height: option.getBoundingClientRect().height,
  }))
}

function regionOf(selector, padding) {
  const el = document.querySelector(selector)
  const box = el.getBoundingClientRect()
  return {
    x: box.left - padding + window.scrollX,
    y: box.top - padding + window.scrollY,
    width: box.width + padding * 2,
    height: box.height + padding * 2,
  }
}

async function capture(outDir, file, region, scale) {
  const { data } = await send('Page.captureScreenshot', {
    format: 'png',
    captureBeyondViewport: true,
    clip: { ...region, scale },
  })
  writeFileSync(join(outDir, file), Buffer.from(data, 'base64'))
  return file
}

async function mentionScenarios(theme) {
  const v = (criterio, nome, esperado, obtido) => check(criterio, `${theme.nome} · ${nome}`, esperado, obtido)
  const names = (state) => state.options.map((option) => option.name).join(',')
  const selectedName = (state) => state.options.find((option) => option.selected === 'true')?.name
  const scenarios = []
  const log = (id, title) => scenarios.push({ id, title })

  log('3', '@ no meio do texto é texto comum')
  await clickElement(INPUT_EL)
  await type('oi @d')
  let state = await snapshot()
  v('5', 'cenário 3: lista não abre para @ no meio', { expanded: 'false', options: 0 }, { expanded: state.expanded, options: state.options.length })
  v('5', 'cenário 3: texto fica como digitado', 'oi @d', state.value)
  await clearInput()

  log('1', 'lista de menção: abrir, setas, Esc, filtro e mouse')
  await clickElement(INPUT_EL)
  await type('@')
  state = await snapshot()
  v('5', 'cenário 1: @ no início abre lista com os cinco agentes', TEAM_NAMES_SPEC, names(state))
  v('4', 'cenário 1: itens do menu mostram retrato dos cinco agentes', TEAM_PORTRAIT_LABELS_SPEC, state.options.map((option) => option.portrait))
  v('5', 'cenário 1: primeiro agente destacado', 'Ember', selectedName(state))
  await press('ArrowDown')
  v('5', 'cenário 1: seta para baixo destaca Vexa', 'Vexa', selectedName(await snapshot()))
  await press('ArrowUp')
  v('5', 'cenário 1: seta para cima volta a Ember', 'Ember', selectedName(await snapshot()))
  await press('Escape')
  state = await snapshot()
  v('5', 'cenário 1: Esc fecha a lista e mantém o @', { expanded: 'false', value: '@' }, { expanded: state.expanded, value: state.value })
  await clearInput()
  await type('@d')
  v('5', 'cenário 1: @d mostra só Vexa (prefixo)', 'Vexa', names(await snapshot()))
  await clearInput()
  await type('@DA')
  v('5', 'cenário 1: @DA mostra Vexa (sem diferenciar maiúsculas)', 'Vexa', names(await snapshot()))
  await clearInput()
  await type('@x')
  state = await snapshot()
  v('5', 'cenário 1: sem resultado mostra "Nenhum agente"', { emptyMenu: true, options: 0 }, { emptyMenu: state.emptyMenu, options: state.options.length })
  await clearInput()
  await type('@')
  await clickElement(OPTION_VEXA_EL)
  state = await snapshot()
  v('5', 'cenário 1: clique no agente cria chip e limpa o @', { chip: 'Vexa', value: '', placeholder: 'Mensagem para Vexa' }, { chip: state.chip, value: state.value, placeholder: state.placeholder })
  await clickElement(CHIP_REMOVE_EL)
  v('5', 'cenário 1: × remove o chip', null, (await snapshot()).chip)

  log('2', 'Enter com lista aberta não envia')
  const sendsBefore = (await ipcCalls('send_request')).length
  await clickElement(INPUT_EL)
  await type('@x')
  await press('Enter')
  state = await snapshot()
  v('5', 'cenário 2: Enter com "Nenhum agente" não envia', { sends: sendsBefore, value: '@x' }, { sends: (await ipcCalls('send_request')).length, value: state.value })
  await clearInput()
  await type('@d')
  await press('Enter')
  state = await snapshot()
  v('5', 'cenário 2: Enter com Vexa destacado escolhe e não envia', { chip: 'Vexa', value: '', sends: sendsBefore }, { chip: state.chip, value: state.value, sends: (await ipcCalls('send_request')).length })
  await clickElement(CHIP_REMOVE_EL)

  log('4', 'escolher Vexa cria chip e envia só ao Vexa')
  await clickElement(INPUT_EL)
  await type('@d')
  await press('Enter')
  state = await snapshot()
  v('5', 'cenário 4: chip "Vexa" e placeholder "Mensagem para Vexa"', { chip: 'Vexa', placeholder: 'Mensagem para Vexa' }, { chip: state.chip, placeholder: state.placeholder })
  const text4 = 'Teste retrato menções 1 para Vexa'
  const sent4 = await sendText(text4)
  v('5', 'cenário 4: pedido vai ao Vexa com texto sem menção', { to: 'vexa', text: text4 }, sent4)
  v('5', 'cenário 4: chip persiste após envio', 'Vexa', (await snapshot()).chip)

  log('4b', 'chip persiste no segundo envio')
  const text4b = 'Teste retrato menções 2 para Vexa'
  const sent4b = await sendText(text4b)
  v('5', 'cenário 4b: segundo pedido vai ao Vexa', { to: 'vexa', text: text4b }, sent4b)
  v('5', 'cenário 4b: chip continua Vexa', 'Vexa', (await snapshot()).chip)

  log('7', 'Backspace remove o chip só com campo vazio')
  await clickElement(INPUT_EL)
  await type('xy')
  await press('Backspace')
  state = await snapshot()
  v('5', 'cenário 7: Backspace com texto apaga um caractere', 'x', state.value)
  v('5', 'cenário 7: Backspace com texto não remove o chip', 'Vexa', state.chip)
  await press('Backspace')
  await press('Backspace')
  state = await snapshot()
  v('5', 'cenário 7: Backspace com campo vazio remove o chip', { chip: null, placeholder: DEFAULT_PLACEHOLDER }, { chip: state.chip, placeholder: state.placeholder })

  log('1c', '"@Vexa texto" + Enter envia ao Vexa e cria o chip')
  const body1c = 'Teste retrato menções 3 (mensagem completa)'
  const sent1c = await sendText(`@Vexa ${body1c}`)
  v('5', 'cenário 1c: pedido vai ao Vexa sem "@Vexa"', { to: 'vexa', text: body1c }, sent1c)
  v('5', 'cenário 1c: chip Vexa criado e persiste', 'Vexa', (await snapshot()).chip)
  await clickElement(CHIP_REMOVE_EL)

  log('6', 'clicar no cartão do Vexa escolhe o destinatário')
  await clickElement(CARD_VEXA_EL)
  await wait(RENDER_WAIT_MS)
  state = await snapshot()
  v('5', 'cenário 6: cartão Vexa vira chip e fica destacado', { chip: 'Vexa', pressed: true }, { chip: state.chip, pressed: state.pressedCards.some((card) => card.includes('Vexa')) })
  v('5', 'cenário 6: placeholder "Mensagem para Vexa" e foco no campo', { placeholder: 'Mensagem para Vexa', focused: true }, { placeholder: state.placeholder, focused: state.inputFocused })

  log('8', 'rede desligada (simulada com evento offline)')
  await evaluate(`window.dispatchEvent(new Event('offline'))`)
  await waitFor(`!document.querySelector('${INPUT_SELECTOR}')`, 'barra sai com offline')
  state = await snapshot()
  v('5', 'cenário 8 (simulado): offline mostra Sem conexão e some o campo', true, state.offlineBar && !state.online)
  await evaluate(`window.dispatchEvent(new Event('online'))`)
  await waitFor(`!!document.querySelector('${INPUT_SELECTOR}')`, 'barra volta online')
  v('5', 'cenário 8 (simulado): ao voltar online, chip Vexa intacto', 'Vexa', (await snapshot()).chip)

  log('5', 'sem chip, envio vai à Ember')
  await clickElement(CHIP_REMOVE_EL)
  const text5 = 'Teste retrato menções 4 (sem chip, Ember)'
  const sent5 = await sendText(text5)
  v('5', 'cenário 5: pedido vai à Ember (to=ember)', { to: 'ember', text: text5 }, sent5)
  v('5', 'cenário 5: chip continua ausente', null, (await snapshot()).chip)

  return scenarios
}

async function menuPortraits(theme) {
  const v = (criterio, nome, esperado, obtido) => check(criterio, `${theme.nome} · ${nome}`, esperado, obtido)
  await clickElement(INPUT_EL)
  await type('@')
  const items = await call(readMenuItems, '[role="listbox"]')
  const cards = await call(readComposer, INPUT_SELECTOR, CHIP_SELECTOR)
  v(4, 'menu: retratos dos cinco agentes com aria-label do contrato', TEAM_PORTRAIT_LABELS_SPEC, items.map((item) => item.portrait))
  v(4, 'menu: retratos dos cinco agentes distintos entre si', TEAM_AGENTS.length, new Set(items.map((item) => item.svg)).size)
  v(5, 'menu: todos os itens com a mesma altura', 1, new Set(items.map((item) => Math.round(item.height))).size)
  observations.push(`${theme.nome}, menu: altura do item ${items[0].height.toFixed(2)} px`)
  observations.push(`${theme.nome}, retratos no menu dentro de wrapper aria-hidden: ${items.every((item) => item.ariaHiddenWrapper)}`)
  const asideCards = TEAM_NAMES.map((name) => cards.cards.find((card) => card.text.includes(name)))
  v(4, 'lista (aside): retratos dos cinco agentes com aria-label do contrato', TEAM_PORTRAIT_LABELS_SPEC, asideCards.map((card) => card?.portrait))
  v(4, 'lista (aside): retratos dos cinco agentes distintos entre si', TEAM_AGENTS.length, new Set(asideCards.map((card) => card?.svg)).size)
  await capture(OUT_DIR, `menu-${theme.nome}.png`, await call(regionOf, '[role="listbox"]', CAPTURE_PADDING_PX), MENU_SCALE)
  writeFileSync(join(OUT_DIR, `lista-${theme.nome}.json`), JSON.stringify({ menu: items, aside: cards.cards.map(({ svg, ...rest }) => rest) }, null, 2))
  await press('Escape')
  await clearInput()
}

function mountPortraits(mountId, cases) {
  const vueUrl = performance
    .getEntriesByType('resource')
    .map((entry) => entry.name)
    .find((name) => /\/node_modules\/\.vite\/deps\/vue\.js/.test(name))
  if (!vueUrl) throw new Error('módulo vue pré-empacotado pelo Vite não encontrado')
  return import(vueUrl).then(async ({ createApp, h }) => {
    const { default: AgentPortrait } = await import('/src/features/team/AgentPortrait.vue')
    document.querySelector('#app').style.display = 'none'
    const host = document.createElement('main')
    host.id = mountId
    document.body.append(host)
    createApp({
      render: () =>
        h(
          'div',
          { style: 'display:flex;flex-wrap:wrap;gap:16px;padding:24px;background:var(--color-bg);width:1000px;align-items:flex-end' },
          cases.map((item) =>
            h('figure', { 'data-case': item.id, style: 'margin:0;display:flex;flex-direction:column;align-items:center;gap:6px' }, [
              h(AgentPortrait, { who: item.who, size: item.size }),
              h('figcaption', { style: 'font-size:11px;color:var(--color-muted)' }, item.id),
            ]),
          ),
        ),
    }).mount(host)
    return host.querySelectorAll('figure').length
  })
}

async function readContract() {
  const portrait = await import('/src/features/team/portraitArt.ts')
  const roster = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('roster')
  return {
    ids: roster.agents.map((agent) => agent.id),
    defaultSize: portrait.DEFAULT_PORTRAIT_SIZE,
    sizes: portrait.PORTRAIT_SIZES,
    avatars: Object.fromEntries(roster.agents.map((agent) => [agent.id, roster.avatarOf(agent.id)])),
  }
}

function readPortraits(mountId) {
  const grid = document.querySelector(`#${mountId}`).firstElementChild
  const gridBackground = getComputedStyle(grid).backgroundColor
  const figures = [...grid.querySelectorAll('figure[data-case]')].map((figure) => {
    const svg = figure.querySelector('svg')
    const box = svg.getBoundingClientRect()
    return {
      id: figure.dataset.case,
      width: box.width,
      height: box.height,
      role: svg.getAttribute('role'),
      label: svg.getAttribute('aria-label'),
      art: svg.querySelector('g')?.innerHTML ?? '',
      bodyFill: getComputedStyle(svg.querySelector('path, polygon')).fill,
      hasDefs: svg.querySelector('defs') !== null || svg.querySelector('[id]') !== null,
    }
  })
  return { figures, gridBackground }
}

function expectedLabel(who) {
  return `Avatar de ${REGISTRY_NAME_BY_ID[who] ?? `${who.charAt(0).toUpperCase()}${who.slice(1)}`}`
}

async function portraitChecks(theme, contract) {
  const v = (criterio, nome, esperado, obtido) => check(criterio, `${theme.nome} · ${nome}`, esperado, obtido)
  const cases = [
    ...PORTRAIT_SIZES_SPEC.flatMap((size) => PORTRAIT_IDS_SPEC.map((id) => ({ id: `${id}-${size}`, who: id, size }))),
    { id: 'kairo-default', who: 'kairo' },
    { id: 'xyz', who: 'xyz', size: 96 },
    { id: 'xyz-repetido', who: 'xyz', size: 96 },
    { id: 'vexa-maiusculo', who: 'Vexa', size: 40 },
    { id: 'vexa-caixa-alta', who: 'VEXA', size: 40 },
    { id: 'vazio', who: '', size: 40 },
  ]
  await evaluate(`(() => { if (window.__avatarConsole) return; window.__avatarConsole = { warns: [], errors: [] }; const warn = console.warn.bind(console); console.warn = (...args) => { window.__avatarConsole.warns.push(args.join(' ')); warn(...args) }; const error = console.error.bind(console); console.error = (...args) => { window.__avatarConsole.errors.push(args.join(' ')); error(...args) } })()`)
  const count = await call(mountPortraits, MOUNT_ID, cases)
  const { figures, gridBackground } = await call(readPortraits, MOUNT_ID)
  const byId = Object.fromEntries(figures.map((figure) => [figure.id, figure]))
  const expectedSize = (item) => item.size ?? DEFAULT_PORTRAIT_SIZE_SPEC
  const mismatches = cases.filter((item) => {
    const figure = byId[item.id]
    return figure.width !== expectedSize(item) || figure.height !== expectedSize(item) || figure.label !== expectedLabel(item.who) || figure.role !== 'img'
  })
  v(4, 'contrato: o registro liga os 5 ids de agente aos avatares do perfil (ember→quarzo, vexa→lume, kairo→vesper, sentry→selene, oracle→ambar-ouro) e o tamanho padrão é 96', [REGISTRY_AVATARS_SPEC, DEFAULT_PORTRAIT_SIZE_SPEC], [contract.avatars, contract.defaultSize])
  v(4, 'contrato: tamanhos badge/list/chat/stack/mention = 72/40/28/24/22', { badge: 72, list: 40, chat: 28, stack: 24, mention: 22 }, contract.sizes)
  v(1, 'kairo sem size: 96 × 96', { width: 96, height: 96 }, { width: byId['kairo-default'].width, height: byId['kairo-default'].height })
  v(1, 'kairo sem size: aria-label "Avatar de Kairo"', 'Avatar de Kairo', byId['kairo-default'].label)
  v(2, 'who="xyz" mostra um avatar válido (label "Avatar de Xyz" e arte não vazia)', { label: 'Avatar de Xyz', hasArt: true }, { label: byId.xyz.label, hasArt: byId.xyz.art.length > 0 })
  v(2, 'who="xyz" é estável: duas ocorrências têm a mesma arte', byId.xyz.art, byId['xyz-repetido'].art)
  v(3, 'size=72 ocupa 72 × 72 (todos os ids)', [], PORTRAIT_IDS_SPEC.filter((id) => byId[`${id}-72`].width !== 72 || byId[`${id}-72`].height !== 72))
  v('formas', "'Vexa' (maiúscula) tem o mesmo avatar de 'vexa' (mesma arte) e label 'Avatar de Vexa'", ['Avatar de Vexa', byId['vexa-40'].art], [byId['vexa-maiusculo'].label, byId['vexa-maiusculo'].art])
  v('formas', "'VEXA' (caixa alta) tem o mesmo avatar de 'vexa' (mesma arte)", byId['vexa-40'].art, byId['vexa-caixa-alta'].art)
  v('formas', 'vazio mostra um avatar válido (arte não vazia) sem erro', true, byId.vazio.art.length > 0)
  v(4, `todos os ${PORTRAIT_SIZES_SPEC.length * PORTRAIT_IDS_SPEC.length} retratos (${PORTRAIT_IDS_SPEC.length} ids × ${PORTRAIT_SIZES_SPEC.length} tamanhos) com tamanho e label certos`, [], mismatches.map((item) => item.id))
  v(4, 'cases montados', cases.length, count)
  const consoleLog = await evaluate('window.__avatarConsole')
  const warnsOf = (key) => consoleLog.warns.filter((message) => message === `Perfil de avatar inválido ou ausente: ${key}`).length
  v(3, 'console: um aviso só por id sem perfil (xyz e vazio, mesmo com várias ocorrências e nos dois temas) e nenhum console.error', { xyz: 1, vazio: 1, errors: 0 }, { xyz: warnsOf('xyz'), vazio: warnsOf(''), errors: consoleLog.errors.length })
  v('formas', 'svg com role="img", sem <defs> nem id interno (a arte vem do registro)', true, figures.every((figure) => figure.role === 'img' && !figure.hasDefs))
  const edgeContrasts = PORTRAIT_IDS_SPEC.map((id) => contrast(byId[`${id}-40`].bodyFill, gridBackground))
  observations.push(`${theme.nome}, retratos contra o fundo da grade: contraste mínimo ${Math.min(...edgeContrasts).toFixed(2)}:1`)
  if (theme.id === 'dark') {
    v('formas', 'tema escuro: contorno dos retratos contra o fundo escuro ≥ 3:1', true, edgeContrasts.every((ratio) => ratio >= CONTRAST_MIN))
  }
  await capture(OUT_DIR, `retratos-${theme.nome}.png`, await call(regionOf, `#${MOUNT_ID}`, CAPTURE_PADDING_PX), 1)
  writeFileSync(join(OUT_DIR, `inspecao-${theme.nome}.json`), JSON.stringify(figures, null, 2))
  await evaluate(`document.querySelector('#${MOUNT_ID}').remove(); document.querySelector('#app').style.display = ''`)
}

function renderResult(startedAt, browserVersion, failed, scenarios) {
  const lines = [
    '# Resultado · Etapa 6 · Retrato de agente (027)',
    '',
    `Gerado por \`e2e/retrato.cdp.mjs\` em ${startedAt}. Ambiente: Vite dev em \`${APP_URL}\` e ${browserVersion} via CDP, viewport ${VIEWPORT.width}x${VIEWPORT.height}. Tauri IPC simulado no navegador (stub grava \`send_request\`). Temas: \`data-theme\` claro e escuro.`,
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
  lines.push('', '## Cenários de menção repetidos (RESULTADO-mencoes.md)', '')
  for (const scenario of scenarios) lines.push(`- ${scenario.id}. ${scenario.title}`)
  lines.push('', '## Formas de falha (Tester)', '')
  for (const row of results.filter((result) => result.criterio === 'formas')) lines.push(`- ${row.passed ? 'PASSOU' : 'FALHOU'} · ${row.nome} · esperado ${JSON.stringify(row.esperado)} · obtido ${JSON.stringify(row.obtido)}`)
  lines.push('', '## Não verificado', '')
  for (const item of notVerified) lines.push(`- ${item}`)
  lines.push('', '## Observações (não entram no veredito)', '')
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
  const scenarios = []
  try {
    await openApp()
    const contract = await call(readContract)
    check(4, 'contrato: os 5 ids de agente vêm do registro (list_agents), na ordem do backend', REGISTRY_IDS_SPEC, contract.ids)
    check(1, 'contrato: tamanho padrão = 96', DEFAULT_PORTRAIT_SIZE_SPEC, contract.defaultSize)
    for (const theme of THEMES) {
      await evaluate(`document.documentElement.dataset.theme = ${JSON.stringify(theme.id)}`)
      await wait(RENDER_WAIT_MS)
      if (theme.id === 'light' && !SKIP_MENTION_SCENARIOS) {
        scenarios.push(...(await mentionScenarios(theme)))
      }
      await menuPortraits(theme)
    }
    await evaluate(`document.documentElement.dataset.theme = 'light'`)
    for (const theme of THEMES) {
      await evaluate(`document.documentElement.dataset.theme = ${JSON.stringify(theme.id)}`)
      await wait(RENDER_WAIT_MS)
      await portraitChecks(theme, contract)
    }
  } finally {
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'cenarios-mencao.json'), JSON.stringify(scenarios, null, 2))
  const failed = results.filter((result) => !result.passed)
  writeFileSync(RESULT_PATH, renderResult(startedAt, browserVersion, failed, scenarios))
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
