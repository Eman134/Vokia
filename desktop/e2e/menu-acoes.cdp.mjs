import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const CDP_PORT = process.env.MENU_CDP_PORT ?? '9333'
const APP_URL = process.env.MENU_APP_URL ?? 'http://localhost:4181/'
// conversas: página do app (4181, vite.telas.config.ts). mapa: railNav com ACTIVE_PAGE = mapa (4182, vite.menu-acoes.config.ts).
const ACTIVE_PAGE_MODE = process.env.MENU_ACTIVE_PAGE ?? 'conversas'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-menu-acoes'
const VIEWPORT = { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false }
const SETTLE_MS = 200
const RELOAD_SETTLE_MS = 800
const READY_TIMEOUT_MS = 15000
const READY_POLL_MS = 200
const MOUSE_STEPS = 12
const ACTION_MENU = '/src/features/team/ActionMenu.vue'
const ACTION_BAR = '/src/features/team/ActionBar.vue'
const MENU_BUTTON_SELECTOR = 'button[aria-label="Ações da página"]'
const KEY_ESCAPE = { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 }
const ALT = 1
const KEY_BACKSPACE = { key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8, nativeVirtualKeyCode: 8 }
// Instrumentação antes de qualquer script da página: conta listeners de keydown na janela pelo nome da função,
// sem alterar o comportamento. Um listener igual registrado duas vezes conta uma só vez (é o que o navegador faz).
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
    throw new Error(`nenhuma página about:blank no CDP ${DEBUG_LIST_URL} (suba o Edge com --remote-debugging-port=${CDP_PORT})`)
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
  const { result, exceptionDetails } = await send('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
  })
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  }
  return result.value
}

// Cada função de página é serializada e roda dentro do WebView: não pode usar constantes do Node.
function pageRun(fn, ...args) {
  return evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)
}

async function pressKey(definition, { alt = false, text } = {}) {
  const base = { ...definition, modifiers: alt ? ALT : 0 }
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...base, ...(text === undefined ? {} : { text }) })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...base })
  await wait(SETTLE_MS)
}

// Tecla física com caractere do layout: `key` muda (ex.: ¡ com Option no Mac), `code` continua Digit1.
async function pressChord({ key, code, keyCode }) {
  await pressKey({ key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode }, { alt: true })
}

async function moveMouse(x, y) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y })
  await wait(SETTLE_MS)
}

async function glide(fromX, fromY, toX, toY) {
  for (let step = 1; step <= MOUSE_STEPS; step += 1) {
    const ratio = step / MOUSE_STEPS
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: fromX + (toX - fromX) * ratio, y: fromY + (toY - fromY) * ratio })
  }
  await wait(SETTLE_MS)
}

async function clickAt(x, y) {
  const mouse = { x, y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

async function typeText(text) {
  await send('Input.insertText', { text })
  await wait(SETTLE_MS)
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: VIEWPORT.width, height: VIEWPORT.height, scale: 1 } })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function reloadApp() {
  await send('Page.reload', { ignoreCache: true })
  await wait(RELOAD_SETTLE_MS)
  const deadline = Date.now() + READY_TIMEOUT_MS
  while (!(await pageRun(pageBarReady))) {
    if (Date.now() > deadline) {
      throw new Error('barra da conversa não apareceu após recarregar a página (team offline ou app preso)')
    }
    await wait(READY_POLL_MS)
  }
}

function pageBarReady() {
  return Boolean(document.querySelector('#app')?.__vue_app__) && document.querySelector('input[role="combobox"]') !== null
}

function pageBar() {
  const rect = (el) => {
    if (!el) return null
    const box = el.getBoundingClientRect()
    return {
      left: box.left,
      top: box.top,
      right: box.right,
      bottom: box.bottom,
      width: box.width,
      height: box.height,
      cx: box.left + box.width / 2,
      cy: box.top + box.height / 2,
    }
  }
  const input = document.querySelector('input[role="combobox"]')
  const form = input?.closest('form') ?? null
  const menuButton = document.querySelector('button[aria-label="Ações da página"]')
  const menu = document.querySelector('ul[role="menu"]')
  return {
    hasForm: form !== null,
    inputFocused: document.activeElement === input,
    inputExpanded: input?.getAttribute('aria-expanded') ?? null,
    mentionListbox: document.querySelector('[role="listbox"]') !== null,
    pill: rect(form),
    input: rect(input),
    menuButton: menuButton
      ? { ...rect(menuButton), expanded: menuButton.getAttribute('aria-expanded'), haspopup: menuButton.getAttribute('aria-haspopup') }
      : null,
    menu: menu
      ? {
          ...rect(menu),
          title: menu.previousElementSibling?.textContent.trim() ?? null,
          ariaLabel: menu.getAttribute('aria-label'),
          items: [...menu.querySelectorAll('[role="menuitem"]')].map((item) => ({
            label: item.querySelector('span > span:first-child')?.textContent.trim() ?? null,
            shortcut: item.querySelector('span > span:last-child')?.textContent.trim() ?? null,
            ...rect(item),
          })),
        }
      : null,
    activeText: document.activeElement?.textContent.trim() ?? null,
  }
}

function pageMountStandalone({ items, hostStyle }) {
  const { vue } = window.__vueForE2E
  const events = []
  const host = document.createElement('div')
  host.style.cssText = hostStyle
  document.body.append(host)
  const app = vue.createApp({
    render: () =>
      vue.h(
        'div',
        { style: 'display:flex;flex-direction:column;gap:16px' },
        items.map((item, index) => {
          const props = { ...item.props }
          for (const name of item.on ?? []) {
            props[`on${name[0].toUpperCase()}${name.slice(1)}`] = (...payload) => events.push({ index, name, payload })
          }
          return vue.h(window.__modules[index].default, props)
        }),
      ),
  })
  app.mount(host)
  window.__e2e = { app, host, events }
  return items.length
}

function pageUnmountStandalone() {
  if (window.__e2e === undefined) return
  window.__e2e.app.unmount()
  window.__e2e.host.remove()
  delete window.__e2e
}

function pageEvents() {
  return window.__e2e.events
}

function pageKeydownListeners(name) {
  return window.__keydownListeners(name)
}

async function loadModules(items) {
  await pageRun(pageLoadModules, items)
}

function pageLoadModules(items) {
  return Promise.all(items.map((file) => import(file))).then((modules) => {
    window.__modules = modules
    return modules.length
  })
}

// Vue vem do mesmo bundle do app (pré-otimizado pelo Vite), para não haver duas instâncias.
async function prepareVue() {
  await pageRun(pageExposeVue)
}

async function pageExposeVue() {
  window.__vueForE2E = { vue: await import('/node_modules/.vite/deps/vue.js') }
}

async function mountStandalone(items) {
  await prepareVue()
  await loadModules(items.map((item) => item.file))
  await pageRun(pageMountStandalone, { items, hostStyle: 'position:fixed;left:24px;top:420px;z-index:9999;width:300px;padding:16px;background:var(--color-bg);color:var(--color-ink)' })
}

const unmountStandalone = () => pageRun(pageUnmountStandalone)
const bar = () => pageRun(pageBar)
const events = () => pageRun(pageEvents)
const listenerCount = (name) => pageRun(pageKeydownListeners, name)

async function scenarioActionMenuStandalone() {
  const scenario = 'ActionMenu isolado'
  // Balloon, PanelShell e PinnedProject também registram um `onKeydown` na janela: a contagem é relativa à base antes de montar.
  const baselineListeners = await listenerCount('onKeydown')
  await mountStandalone([{ file: ACTION_MENU, props: { page: 'mapa' }, on: ['run', 'close'] }])
  const mountedListeners = await listenerCount('onKeydown')
  check(scenario, 'montado: o menu registra um ouvinte de Esc', mountedListeners === baselineListeners + 1, { baseline: baselineListeners, mounted: mountedListeners })
  const mapaMenu = await pageRun(pageStandaloneMenu)
  check(scenario, 'page mapa: título "Ações · Mapa do time"', mapaMenu.title === 'Ações · Mapa do time', { title: mapaMenu.title })
  check(
    scenario,
    'page mapa: itens "Pausar time ⌥1" e "Nova feature ⌥2", na ordem da tabela',
    JSON.stringify(mapaMenu.items.map((item) => [item.label, item.shortcut])) === '[["Pausar time","⌥1"],["Nova feature","⌥2"]]',
    mapaMenu.items,
  )
  check(scenario, 'menu com role="menu" e rótulo acessível', mapaMenu.ariaLabel === 'Ações · Mapa do time', { ariaLabel: mapaMenu.ariaLabel })
  await clickStandaloneItem(1)
  const afterRun = await events()
  check(
    scenario,
    'escolher "Nova feature" emite run com id nova-feature e size feature',
    afterRun.at(-1)?.name === 'run' && afterRun.at(-1).payload[0].id === 'nova-feature' && afterRun.at(-1).payload[0].size === 'feature',
    afterRun.at(-1),
  )

  const beforeEsc = afterRun.length
  await pressKey(KEY_ESCAPE)
  const afterEsc = await events()
  check(scenario, 'Esc emite close', afterEsc.slice(beforeEsc).some((event) => event.name === 'close'), afterEsc.slice(beforeEsc))

  const beforeBlocked = (await events()).length
  await pageRun(pageBlockEscapeInCapture)
  await pressKey(KEY_ESCAPE)
  await pageRun(pageUnblockEscape)
  const afterBlocked = await events()
  check(
    scenario,
    'Esc já cancelado (defaultPrevented) por outro ouvinte não fecha o menu (conflito com @ e Esc)',
    afterBlocked.length === beforeBlocked,
    { before: beforeBlocked, after: afterBlocked.length },
  )

  await unmountStandalone()
  const listenersAfterUnmount = await listenerCount('onKeydown')
  check(scenario, 'desmontado: o ouvinte de Esc é removido (volta à base)', listenersAfterUnmount === baselineListeners, { baseline: baselineListeners, listeners: listenersAfterUnmount })

  await mountStandalone([{ file: ACTION_MENU, props: { page: 'conversas' }, on: ['run', 'close'] }])
  const conversasMenu = await pageRun(pageStandaloneMenu)
  check(
    scenario,
    'page conversas: "Ações · Conversas" com "Nova conversa ⌥1" e "Pausar todos ⌥2"',
    conversasMenu.title === 'Ações · Conversas' &&
      JSON.stringify(conversasMenu.items.map((item) => [item.label, item.shortcut])) === '[["Nova conversa","⌥1"],["Pausar todos","⌥2"]]',
    { title: conversasMenu.title, items: conversasMenu.items },
  )
  await screenshot('action-menu-conversas')
  await unmountStandalone()
}

function pageStandaloneMenu() {
  const menu = document.querySelector('ul[role="menu"]')
  if (menu === null) return null
  return {
    title: menu.previousElementSibling?.textContent.trim() ?? null,
    ariaLabel: menu.getAttribute('aria-label'),
    items: [...menu.querySelectorAll('[role="menuitem"]')].map((item) => ({
      label: item.querySelector('span > span:first-child')?.textContent.trim() ?? null,
      shortcut: item.querySelector('span > span:last-child')?.textContent.trim() ?? null,
    })),
  }
}

function pageBlockEscapeInCapture() {
  window.__blockEscape = (event) => {
    if (event.key === 'Escape') event.preventDefault()
  }
  window.addEventListener('keydown', window.__blockEscape, true)
}

function pageUnblockEscape() {
  window.removeEventListener('keydown', window.__blockEscape, true)
}

async function clickStandaloneItem(index) {
  const rects = await pageRun(pageStandaloneItemRect, index)
  await clickAt(rects.cx, rects.cy)
}

function pageStandaloneItemRect(index) {
  const item = document.querySelectorAll('ul[role="menu"] [role="menuitem"]')[index]
  const box = item.getBoundingClientRect()
  return { cx: box.left + box.width / 2, cy: box.top + box.height / 2 }
}

async function scenarioBarExpanded() {
  const scenario = 'ActionBar (barra real, página conversas)'
  await reloadApp()
  const compact = await bar()
  check(scenario, 'barra com formulário presente (controle: sem isso, os testes de ausência seriam vazios)', compact.hasForm)
  check(scenario, 'barra compacta: ☰ não existe no DOM', compact.menuButton === null, { menuButton: compact.menuButton })

  await moveMouse(compact.pill.cx, compact.pill.cy)
  const hovered = await bar()
  check(
    scenario,
    'barra expandida (com o ponteiro sobre ela): ☰ existe, com aria-haspopup="menu" e aria-expanded="false"',
    hovered.menuButton !== null && hovered.menuButton.haspopup === 'menu' && hovered.menuButton.expanded === 'false',
    hovered.menuButton,
  )
  await clickAt(hovered.menuButton.cx, hovered.menuButton.cy)
  const opened = await bar()
  check(scenario, 'clicar ☰ abre o menu com título "Ações · Conversas" e aria-expanded="true"', opened.menu?.title === 'Ações · Conversas' && opened.menuButton.expanded === 'true', {
    title: opened.menu?.title,
    expanded: opened.menuButton?.expanded,
  })
  check(
    scenario,
    'o menu abre para cima: a base do menu fica acima do topo da barra',
    opened.menu !== null && opened.menu.bottom <= opened.pill.top + 1,
    { menuBottom: opened.menu?.bottom, pillTop: opened.pill.top },
  )
  check(
    scenario,
    'itens na ordem: "Nova conversa ⌥1", "Pausar todos ⌥2"',
    opened.menu !== null && JSON.stringify(opened.menu.items.map((item) => [item.label, item.shortcut])) === '[["Nova conversa","⌥1"],["Pausar todos","⌥2"]]',
    opened.menu?.items,
  )
  await screenshot('action-menu-bar-open')

  await pressKey(KEY_ESCAPE)
  const escClosed = await bar()
  check(scenario, 'Esc fecha o menu e ☰ volta a aria-expanded="false"', escClosed.menu === null && escClosed.menuButton?.expanded === 'false', {
    menu: escClosed.menu,
    expanded: escClosed.menuButton?.expanded,
  })
}

async function scenarioRunAndShortcuts() {
  const scenario = 'ActionBar: escolher ação e atalhos ⌥'
  await openMenuViaButton()
  const before = await bar()
  await clickAt(before.menu.items[1].cx, before.menu.items[1].cy)
  const afterItem = await bar()
  check(
    scenario,
    'escolher "Pausar todos" com o mouse fecha o menu (a barra recolhe quando o ponteiro sai dela)',
    afterItem.menu === null && (afterItem.menuButton === null || afterItem.menuButton.expanded === 'false'),
    { menu: afterItem.menu, menuButton: afterItem.menuButton },
  )

  await openMenuViaButton()
  await pressChord({ key: '1', code: 'Digit1', keyCode: 49 })
  const afterAlt1 = await bar()
  check(scenario, '⌥1 com o menu aberto executa a primeira ação e fecha o menu', afterAlt1.menu === null, { menu: afterAlt1.menu })

  await openMenuViaButton()
  await pressKey({ key: '1', code: 'Digit1', windowsVirtualKeyCode: 49, nativeVirtualKeyCode: 49 }, { text: '1' })
  const plainOne = await bar()
  check(scenario, 'controle: "1" sem Alt não dispara ação e o menu continua aberto', plainOne.menu !== null && plainOne.menu.items.length === 2, { menu: plainOne.menu !== null })
  await pressKey(KEY_ESCAPE)

  await openMenuViaButton()
  await pressChord({ key: '¡', code: 'Digit1', keyCode: 49 })
  const layoutKey = await bar()
  check(scenario, 'layout com Option (e.key="¡", e.code=Digit1): ⌥1 ainda fecha o menu, pois o atalho usa e.code', layoutKey.menu === null, { menu: layoutKey.menu })

  await openMenuViaButton()
  await pressChord({ key: '2', code: 'Digit2', keyCode: 50 })
  const alt2 = await bar()
  check(scenario, '⌥2 em conversas ("Pausar todos") fecha o menu sem efeito de composição', alt2.menu === null, { menu: alt2.menu })

  const errorsBeforeMissing = runtimeErrors.length
  await openMenuViaButton()
  await pressChord({ key: '3', code: 'Digit3', keyCode: 51 })
  const alt3 = await bar()
  check(
    scenario,
    '⌥3 (ação inexistente na página) não gera erro e não executa nada: o menu continua aberto',
    alt3.menu !== null && runtimeErrors.length === errorsBeforeMissing,
    { menu: alt3.menu !== null, newErrors: runtimeErrors.slice(errorsBeforeMissing) },
  )
  await pressKey(KEY_ESCAPE)
  await screenshot('action-bar-after-shortcuts')
}

async function openMenuViaButton() {
  const state = await bar()
  if (state.menuButton === null) {
    await moveMouse(state.pill.cx, state.pill.cy)
  }
  const current = await bar()
  if (current.menu === null) {
    await clickAt(current.menuButton.cx, current.menuButton.cy)
  }
  const opened = await bar()
  if (opened.menu === null) {
    throw new Error('pré-condição: o menu ☰ não abriu, então o teste seguinte não pode provar nada')
  }
}

async function scenarioPointerAndFocus() {
  const scenario = 'ActionBar: fechar por ponteiro e foco'
  await reloadApp()
  await moveMouse((await bar()).pill.cx, (await bar()).pill.cy)
  await openMenuViaButton()
  await moveMouse(5, 5)
  const leftWithoutFocus = await bar()
  check(scenario, 'campo sem foco: tirar o mouse da barra fecha o menu', leftWithoutFocus.menu === null && !leftWithoutFocus.inputFocused, { menu: leftWithoutFocus.menu, inputFocused: leftWithoutFocus.inputFocused })

  await moveMouse((await bar()).pill.cx, (await bar()).pill.cy)
  await openMenuViaButton()
  await clickAt((await bar()).input.cx, (await bar()).input.cy)
  const focusedInput = await bar()
  check(scenario, 'controle: clicar no campo tira o foco do botão ☰ e mantém o menu aberto', focusedInput.inputFocused && focusedInput.menu !== null, {
    inputFocused: focusedInput.inputFocused,
    menu: focusedInput.menu !== null,
  })
  await moveMouse(5, 5)
  const leftWithFocus = await bar()
  check(scenario, 'campo com foco: tirar o mouse da barra não fecha o menu', leftWithFocus.menu !== null, { menu: leftWithFocus.menu !== null })
  await pressKey(KEY_ESCAPE)
  check(scenario, 'Esc fecha o menu aberto com o campo em foco', (await bar()).menu === null)

  await moveMouse((await bar()).pill.cx, (await bar()).pill.cy)
  await openMenuViaButton()
  const trigger = await bar()
  const item = trigger.menu.items[1]
  await glide(trigger.menuButton.cx, trigger.menuButton.cy, item.cx, item.cy)
  const midway = await bar()
  check(scenario, 'ir do ☰ até um item do menu com o ponteiro não fecha o menu (sem pointerleave no caminho)', midway.menu !== null && midway.menu.items.length === 2, {
    menu: midway.menu !== null,
  })
  await pressKey(KEY_ESCAPE)
}

async function scenarioMentionConflict() {
  const scenario = 'ActionBar: menu de ações e menu de @ competindo'
  await reloadApp()
  // A barra lê `navigation.page` (ActionBar.vue, railPage); o stub antigo de railNav.ts (ACTIVE_PAGE) não existe mais em src/.
  await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').goTo('mapa')`)
  await wait(RELOAD_SETTLE_MS)
  const start = await bar()
  await moveMouse(start.pill.cx, start.pill.cy)
  await openMenuViaButton()
  const actionOpen = await bar()
  await clickAt(actionOpen.input.cx, actionOpen.input.cy)
  await typeText('@')
  const mentionAfterAt = await bar()
  check(
    scenario,
    'digitar "@" com o menu de ações aberto: o menu de @ abre e o menu de ações fecha',
    mentionAfterAt.mentionListbox && mentionAfterAt.menu === null,
    { mention: mentionAfterAt.mentionListbox, menu: mentionAfterAt.menu !== null },
  )
  await pressKey(KEY_BACKSPACE)
  await openMenuViaButton()
  const reopened = await bar()
  check(scenario, 'com "@" aberto, clicar ☰ fecha o menu de @ e abre o de ações (campo perde foco)', reopened.menu !== null && !reopened.mentionListbox, {
    menu: reopened.menu !== null,
    mention: reopened.mentionListbox,
  })
  await pressKey(KEY_ESCAPE)
  const escaped = await bar()
  check(scenario, 'Esc com o menu de ações aberto fecha só o menu de ações', escaped.menu === null && !escaped.mentionListbox, {
    menu: escaped.menu !== null,
  })
  await screenshot('action-bar-mention-cleared')
}

async function scenarioListenerLifecycle() {
  const scenario = 'ActionBar: atalho sem duplicar e sem continuar após desmontar'
  await reloadApp()
  const single = await listenerCount('onShortcut')
  check(scenario, 'uma barra montada registra um único ouvinte de atalho', single === 1, { listeners: single })

  await prepareVue()
  await loadModules([ACTION_BAR])
  await pageRun(pageMountSecondBarApp, ACTION_BAR)
  const doubled = await listenerCount('onShortcut')
  check(scenario, 'montar uma segunda barra registra mais um ouvinte, sem sobrescrever o primeiro', doubled === 2, { listeners: doubled })
  await pageRun(pageUnmountSecondBarApp)
  const afterUnmount = await listenerCount('onShortcut')
  check(scenario, 'desmontar a segunda barra remove o ouvinte dela (volta a 1)', afterUnmount === 1, { listeners: afterUnmount })

  await reloadApp()
  const afterRemount = await listenerCount('onShortcut')
  check(scenario, 'recarregar a página não acumula ouvintes (continua 1)', afterRemount === 1, { listeners: afterRemount })
}

async function pageMountSecondBarApp(file) {
  const { vue } = window.__vueForE2E
  const module = await import(file)
  const host = document.createElement('div')
  host.style.cssText = 'position:fixed;left:0;top:0;width:0;height:0;overflow:hidden'
  document.body.append(host)
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia
  window.__composeEvents = []
  const app = vue.createApp({
    render: () => vue.h(module.default, { onCompose: (size) => window.__composeEvents.push(size) }),
  })
  app.use(pinia)
  app.mount(host)
  window.__secondBar = { app, host }
}

function pageUnmountSecondBarApp() {
  window.__secondBar.app.unmount()
  window.__secondBar.host.remove()
  delete window.__secondBar
}

async function runScenario(scenario, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, 'cenário roda até o fim', false, error.message)
    await pageRun(pageUnmountStandalone).catch(() => {})
  }
}

function pageComposeEvents() {
  return window.__composeEvents
}

async function scenarioMapa() {
  const scenario = 'ActionBar em mapa (navigation.page = mapa)'
  await reloadApp()
  // A barra lê `navigation.page` (ActionBar.vue, railPage); o stub antigo de railNav.ts (ACTIVE_PAGE) não existe mais em src/.
  await evaluate("document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').goTo('mapa')")
  await wait(RELOAD_SETTLE_MS)
  const start = await bar()
  await moveMouse(start.pill.cx, start.pill.cy)
  await openMenuViaButton()
  const opened = await bar()
  check(
    scenario,
    'critério 3 na barra: título "Ações · Mapa do time", "Pausar time ⌥1" e "Nova feature ⌥2"',
    opened.menu?.title === 'Ações · Mapa do time' &&
      JSON.stringify(opened.menu.items.map((item) => [item.label, item.shortcut])) === '[["Pausar time","⌥1"],["Nova feature","⌥2"]]',
    { title: opened.menu?.title, items: opened.menu?.items.map((item) => [item.label, item.shortcut]) },
  )
  await pressKey(KEY_ESCAPE)
  check(scenario, 'Esc fecha o menu de mapa', (await bar()).menu === null)

  await prepareVue()
  await loadModules([ACTION_BAR])
  await pageRun(pageMountSecondBarApp, ACTION_BAR)
  await pressChord({ key: '1', code: 'Digit1', keyCode: 49 })
  const afterAlt1 = await pageRun(pageComposeEvents)
  check(scenario, '⌥1 em mapa ("Pausar time", sem tamanho) não emite compose', afterAlt1.length === 0, { compose: afterAlt1 })

  await pressChord({ key: '2', code: 'Digit2', keyCode: 50 })
  const afterAlt2 = await pageRun(pageComposeEvents)
  check(scenario, '⌥2 em mapa ("Nova feature", size feature) emite compose "feature" uma vez', JSON.stringify(afterAlt2) === '["feature"]', { compose: afterAlt2 })

  await openMenuViaButton()
  await pressChord({ key: '2', code: 'Digit2', keyCode: 50 })
  const menuClosedByAlt2 = await bar()
  const afterOpenAlt2 = await pageRun(pageComposeEvents)
  check(
    scenario,
    '⌥2 com o menu aberto: fecha o menu e emite compose uma só vez (sem duplicar com o menu aberto)',
    menuClosedByAlt2.menu === null && JSON.stringify(afterOpenAlt2) === '["feature","feature"]',
    { menu: menuClosedByAlt2.menu, compose: afterOpenAlt2 },
  )

  await pageRun(pageUnmountSecondBarApp)
  await pressChord({ key: '2', code: 'Digit2', keyCode: 50 })
  const afterUnmount = await pageRun(pageComposeEvents)
  check(scenario, 'barra desmontada: ⌥2 não emite mais compose', afterUnmount.length === 2, { compose: afterUnmount })
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Runtime.enable')
    await send('Emulation.setDeviceMetricsOverride', VIEWPORT)
    await send('Page.enable')
    await send('Page.addScriptToEvaluateOnNewDocument', { source: LISTENER_TRACKER })
    await send('Page.navigate', { url: APP_URL })
    await wait(RELOAD_SETTLE_MS)
    await reloadApp()
    if (ACTIVE_PAGE_MODE === 'mapa') {
      await runScenario('ActionBar em mapa (navigation.page = mapa)', scenarioMapa)
    } else {
      await runScenario('ActionMenu isolado', scenarioActionMenuStandalone)
      await runScenario('ActionBar (barra real, página conversas)', scenarioBarExpanded)
      await runScenario('ActionBar: escolher ação e atalhos ⌥', scenarioRunAndShortcuts)
      await runScenario('ActionBar: fechar por ponteiro e foco', scenarioPointerAndFocus)
      await runScenario('ActionBar: menu de ações e menu de @ competindo', scenarioMentionConflict)
      await runScenario('ActionBar: atalho sem duplicar e sem continuar após desmontar', scenarioListenerLifecycle)
    }
    check('erros de runtime', 'nenhuma exceção ou console.error durante todo o roteiro', runtimeErrors.length === 0, runtimeErrors.slice(0, 5))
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
