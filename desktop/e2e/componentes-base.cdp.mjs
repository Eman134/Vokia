import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-componentes-base'
const VIEWPORT = { width: 1440, height: 900 }
const SETTLE_MS = 200
const RELOAD_SETTLE_MS = 800
const READY_TIMEOUT_MS = 15000
const READY_POLL_MS = 200
const THEMES = ['light', 'dark']
const WCAG_AA_TEXT_RATIO = 4.5
const TRANSPARENT = 'rgba(0, 0, 0, 0)'
const TOKEN_NAMES = ['ink', 'bg', 'surface', 'surface-2', 'line', 'muted', 'faint', 'accent', 'accent-soft', 'accent-ink', 'ok', 'ok-soft', 'warn', 'warn-soft', 'danger', 'sticky']
const DEFAULT_HOST_STYLE = 'position:fixed;left:120px;top:24px;z-index:9999;width:360px;padding:16px;background:var(--color-bg);color:var(--color-ink)'
const DEFAULT_WRAPPER_STYLE = 'display:flex;flex-direction:column;gap:16px;align-items:stretch'
const NARROW_HOST_WIDTH_PX = 240
const BADGE_CASES = [
  { status: 'trabalhando', text: 'ok', surface: 'bg-ok-soft' },
  { status: 'precisa de você', text: 'warn', surface: 'bg-warn-soft' },
  { status: 'livre', text: 'faint', surface: 'bg-surface-2' },
  { status: 'erro', text: 'danger', surface: 'bg-danger/10' },
  { status: 'backlog', text: 'muted', surface: 'bg-surface-2' },
  { status: 'lote', label: 'lote 2/3', text: 'accent', surface: 'bg-accent-soft' },
]
const DANGER_SOFT_CLASS = 'bg-danger/10'
const OK_SOFT_CLASS = 'bg-ok-soft'
const BUTTON = '/src/ui/UiButton.vue'
const FIELD = '/src/ui/UiField.vue'
const BADGE = '/src/ui/UiBadge.vue'
const CHIP = '/src/ui/UiChip.vue'
const TIP = '/src/ui/UiTip.vue'
const EMPTY = '/src/ui/UiEmpty.vue'
const NOTICE = '/src/ui/UiNotice.vue'
const MEMORY = '/src/ui/UiMemoryCard.vue'
const PROPOSAL = '/src/ui/UiProposalCard.vue'
const DIFF = '/src/ui/UiDiffBlock.vue'
const COMMAND = '/src/ui/UiCommandBlock.vue'

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
const observations = []
let send

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
}

function observe(name, value) {
  observations.push({ name, value })
}

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page' && item.url.startsWith(APP_URL_PREFIX))
  if (!target) {
    throw new Error('página da Vokia não encontrada no CDP (suba com WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS)')
  }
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

// Cada função de página é serializada e roda dentro do WebView com os argumentos em JSON.
function pageRun(fn, ...args) {
  return evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)
}

async function clickAt(x, y) {
  const mouse = { x, y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

async function clickItem(index, selector = null) {
  const [target] = await inspect(index, selector)
  await clickAt(target.rect.centerX, target.rect.centerY)
  return target
}

async function pressTab() {
  const key = { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 }
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...key })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...key })
  await wait(SETTLE_MS)
}

async function typeText(text) {
  await send('Input.insertText', { text })
  await wait(SETTLE_MS)
}

async function screenshot(name) {
  const bottom = await pageRun(() => window.__e2e.host.getBoundingClientRect().bottom)
  const clip = { x: 0, y: 0, width: VIEWPORT.width, height: Math.ceil(bottom) + 24, scale: 1 }
  const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function reloadApp() {
  await send('Page.reload', { ignoreCache: true })
  await wait(RELOAD_SETTLE_MS)
  const deadline = Date.now() + READY_TIMEOUT_MS
  while (!(await pageRun(pageAppReady))) {
    if (Date.now() > deadline) {
      throw new Error('app não ficou pronto após recarregar a página')
    }
    await wait(READY_POLL_MS)
  }
}

function pageSetTheme(theme) {
  document.documentElement.dataset.theme = theme
}

function pageAppReady() {
  return Boolean(document.querySelector('#app')?.__vue_app__)
}

// Monta os componentes num único app Vue. Eventos viram { index, name, payload } em window.__e2e.events.
async function pageMount({ theme, items, hostStyle, wrapperStyle }) {
  const vue = await import('/node_modules/.vite/deps/vue.js')
  document.documentElement.dataset.theme = theme
  const modules = await Promise.all(items.map((item) => import(item.file)))
  const events = []
  const host = document.createElement('div')
  host.style.cssText = hostStyle
  document.body.append(host)
  const app = vue.createApp({
    render: () =>
      vue.h(
        'div',
        { style: wrapperStyle },
        items.map((item, index) => {
          const listeners = {}
          for (const name of item.on ?? []) {
            listeners[`on${name[0].toUpperCase()}${name.slice(1)}`] = (...payload) => events.push({ index, name, payload })
          }
          const slots = {}
          if (item.text !== undefined) {
            slots.default = () => item.text
          }
          if (item.mascot !== undefined) {
            slots.mascot = () => vue.h('i', { 'data-mascot': '' }, item.mascot)
          }
          return vue.h(modules[index].default, { ...item.props, ...listeners }, slots)
        }),
      ),
  })
  app.mount(host)
  const findAll = (index, selector) => {
    const root = host.firstElementChild.children[index]
    return selector === null ? [root] : [root, ...root.querySelectorAll('*')].filter((el) => el.matches(selector))
  }
  window.__e2e = { app, host, events, findAll }
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  return items.length
}

function pageUnmount() {
  if (window.__e2e === undefined) {
    return
  }
  const { app, host } = window.__e2e
  app.unmount()
  host.remove()
  delete window.__e2e
}

function pageInspect(index, selector) {
  return window.__e2e.findAll(index, selector).map((el) => {
    const box = el.getBoundingClientRect()
    const parentBox = el.parentElement.getBoundingClientRect()
    const style = getComputedStyle(el)
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
    return {
      tag: el.tagName.toLowerCase(),
      text: el.textContent.trim(),
      raw: el.textContent,
      rect: {
        left: box.left,
        top: box.top,
        right: box.right,
        bottom: box.bottom,
        width: box.width,
        height: box.height,
        centerX: box.left + box.width / 2,
        centerY: box.top + box.height / 2,
      },
      parentRight: parentBox.right,
      hitIsTarget: el.contains(hit),
      color: style.color,
      backgroundColor: style.backgroundColor,
      opacity: style.opacity,
      fontFamily: style.fontFamily,
      textAlign: style.textAlign,
      borderStyle: style.borderStyle,
      outlineStyle: style.outlineStyle,
      outlineWidth: style.outlineWidth,
      outlineColor: style.outlineColor,
      scrollWidth: el.scrollWidth,
      clientWidth: el.clientWidth,
      role: el.getAttribute('role'),
      ariaInvalid: el.getAttribute('aria-invalid'),
      ariaPressed: el.getAttribute('aria-pressed'),
      disabled: 'disabled' in el ? el.disabled : null,
    }
  })
}

function pageProbes(probes) {
  return probes.map((probe) => {
    const el = document.createElement('div')
    if (probe.className) {
      el.className = probe.className
    }
    if (probe.css) {
      el.style.cssText = probe.css
    }
    document.body.append(el)
    const style = getComputedStyle(el)
    const result = { color: style.color, backgroundColor: style.backgroundColor }
    el.remove()
    return result
  })
}

function pageFocus(index, selector) {
  window.__e2e.findAll(index, selector)[0].focus()
}

function pageDispatchClick(index) {
  window.__e2e.findAll(index, null)[0].dispatchEvent(new MouseEvent('click', { bubbles: true }))
}

function pageEvents() {
  return window.__e2e.events
}

function pageActiveText() {
  return document.activeElement?.textContent.trim() ?? null
}

async function pageHighlightOnce(key) {
  const { useHighlightOnce } = await import('/src/ui/useHighlightOnce.ts')
  return useHighlightOnce(key)
}

const inspect = (index, selector = null) => pageRun(pageInspect, index, selector)
const recordedEvents = () => pageRun(pageEvents)
const summarizeEvents = (list) => list.map((event) => `${event.index}:${event.name}`)

function parseRgb(value) {
  const [red, green, blue] = value.match(/[\d.]+/g).slice(0, 3).map(Number)
  return { red, green, blue }
}

function luminance(value) {
  const { red, green, blue } = parseRgb(value)
  const [r, g, b] = [red, green, blue].map((channel) => {
    const normalized = channel / 255
    return normalized <= 0.03928 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrastRatio(first, second) {
  const [lighter, darker] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (lighter + 0.05) / (darker + 0.05)
}

async function readTokens() {
  const probes = await pageRun(pageProbes, TOKEN_NAMES.map((name) => ({ css: `color: var(--color-${name})` })))
  return Object.fromEntries(TOKEN_NAMES.map((name, index) => [name, probes[index].color]))
}

async function readClassSurface(className) {
  const [probe] = await pageRun(pageProbes, [{ className }])
  return probe.backgroundColor
}

async function mount(theme, items, { hostStyle = DEFAULT_HOST_STYLE, wrapperStyle = DEFAULT_WRAPPER_STYLE } = {}) {
  await pageRun(pageMount, { theme, items, hostStyle, wrapperStyle })
}

const unmount = () => pageRun(pageUnmount)

async function scenarioHighlight(theme, tokens) {
  const scenario = '3'
  const first = await pageRun(pageHighlightOnce, 'x')
  const second = await pageRun(pageHighlightOnce, 'x')
  check(scenario, `[${theme}] useHighlightOnce('x'): 1ª chamada true, 2ª false`, first === true && second === false, { first, second })

  await mount(theme, [
    { file: BADGE, props: { status: 'trabalhando', highlight: true } },
    { file: BADGE, props: { status: 'erro', highlight: true } },
    { file: BADGE, props: { status: 'livre' } },
  ])
  const [firstBadge] = await inspect(0)
  const [secondBadge] = await inspect(1)
  const [thirdBadge] = await inspect(2)
  check(scenario, `[${theme}] 1º selo marcado fica com fundo sticky`, firstBadge.backgroundColor === tokens.sticky, { bg: firstBadge.backgroundColor, sticky: tokens.sticky })
  check(scenario, `[${theme}] 2º selo marcado não fica destacado (mantém fundo de erro)`, secondBadge.backgroundColor !== tokens.sticky && secondBadge.backgroundColor === await readClassSurface(DANGER_SOFT_CLASS), { bg: secondBadge.backgroundColor })
  check(scenario, `[${theme}] selo sem highlight não fica sticky`, thirdBadge.backgroundColor !== tokens.sticky, { bg: thirdBadge.backgroundColor })
  await unmount()

  await mount(theme, [{ file: BADGE, props: { status: 'precisa de você', highlight: true } }])
  const [laterBadge] = await inspect(0)
  check(scenario, `[${theme}] novo selo marcado na mesma sessão não fica sticky`, laterBadge.backgroundColor !== tokens.sticky, { bg: laterBadge.backgroundColor })
  await unmount()
}

async function scenarioField(theme, tokens) {
  const scenario = '1'
  await mount(theme, [
    { file: FIELD, props: { label: 'Quantidade', modelValue: '', error: 'Use um número positivo.', hint: '⌘K' }, on: ['update:modelValue'] },
    { file: FIELD, props: { label: 'Nome', modelValue: '' } },
  ])
  const alerts = await inspect(0, '[role="alert"]')
  check(scenario, `[${theme}] UiField com error: role="alert" com a mensagem exata`, alerts.length === 1 && alerts[0].text === 'Use um número positivo.', { count: alerts.length, text: alerts[0]?.text })

  const [input] = await inspect(0, 'input')
  check(scenario, `[${theme}] input com error: aria-invalid="true"`, input.ariaInvalid === 'true', { ariaInvalid: input.ariaInvalid })

  const [alert] = alerts
  const gap = alert ? alert.rect.top - input.rect.bottom : null
  check(scenario, `[${theme}] mensagem logo abaixo do campo (0 a 12 px)`, gap !== null && gap >= 0 && gap <= 12, { gap })
  check(scenario, `[${theme}] mensagem com cor text-danger`, alert?.color === tokens.danger, { color: alert?.color, danger: tokens.danger })

  const ratio = alert ? contrastRatio(alert.color, tokens.bg) : 0
  if (theme === 'dark') {
    check(scenario, `[${theme}] mensagem de erro legível no tema escuro (contraste ≥ ${WCAG_AA_TEXT_RATIO}:1)`, ratio >= WCAG_AA_TEXT_RATIO, { ratio: ratio.toFixed(2) })
  } else {
    observe(`[${theme}] contraste da mensagem de erro sobre o fundo`, `${ratio.toFixed(2)}:1 (referência AA texto: ${WCAG_AA_TEXT_RATIO}:1)`)
  }

  const [kbd] = await inspect(0, 'kbd')
  check(scenario, `[${theme}] dica "⌘K" à direita do rótulo`, kbd.text === '⌘K' && Math.abs(kbd.rect.right - kbd.parentRight) <= 1, { text: kbd.text, right: kbd.rect.right, parentRight: kbd.parentRight })

  const [label] = await inspect(0, 'span')
  check(scenario, `[${theme}] rótulo "Quantidade" visível`, label.text.includes('Quantidade'), { text: label.text })

  await clickItem(0, 'input')
  const [focused] = await inspect(0, 'input')
  check(scenario, `[${theme}] foco do input: outline sólida 2 px na cor accent (P4)`, focused.outlineStyle === 'solid' && focused.outlineWidth === '2px' && focused.outlineColor === tokens.accent, { style: focused.outlineStyle, width: focused.outlineWidth, color: focused.outlineColor })

  await typeText('5')
  const typed = (await recordedEvents()).filter((event) => event.index === 0 && event.name === 'update:modelValue')
  check(scenario, `[${theme}] digitar "5" emite update:modelValue com "5" exatamente uma vez`, typed.length === 1 && typed[0].payload[0] === '5', typed)

  const [plainAlerts, plainInput] = [await inspect(1, '[role="alert"]'), (await inspect(1, 'input'))[0]]
  check(scenario, `[${theme}] UiField sem error: sem role="alert" e aria-invalid="false"`, plainAlerts.length === 0 && plainInput.ariaInvalid === 'false', { alerts: plainAlerts.length, ariaInvalid: plainInput.ariaInvalid })
  await unmount()
}

async function scenarioButtons(theme, tokens) {
  const scenario = '2'
  const pressable = { on: ['press'] }
  await mount(theme, [
    { file: BUTTON, props: { variant: 'primary', size: 'lg' }, text: 'Salvar', ...pressable },
    { file: BUTTON, props: { variant: 'approve', size: 'lg' }, text: 'Aprovar', ...pressable },
    { file: BUTTON, props: { variant: 'quiet', size: 'sm' }, text: 'Cancelar', ...pressable },
    { file: BUTTON, props: { variant: 'danger', size: 'sm' }, text: 'Excluir', ...pressable },
  ])
  const buttons = await Promise.all([0, 1, 2, 3].map((index) => inspect(index)))
  const inkButtons = buttons.filter(([button]) => button.backgroundColor === tokens.ink)
  check(scenario, `[${theme}] só o primary tem fundo ink (único botão com ink)`, inkButtons.length === 1 && inkButtons[0][0].text === 'Salvar', { count: inkButtons.length })

  const [primary] = buttons[0]
  const [approve] = buttons[1]
  const [quiet] = buttons[2]
  const [danger] = buttons[3]
  check(scenario, `[${theme}] primary: fundo ink e texto bg`, primary.backgroundColor === tokens.ink && primary.color === tokens.bg, { bg: primary.backgroundColor, color: primary.color })
  check(scenario, `[${theme}] approve: fundo accent e texto accent-ink`, approve.backgroundColor === tokens.accent && approve.color === tokens['accent-ink'], { bg: approve.backgroundColor, color: approve.color })
  check(scenario, `[${theme}] quiet: sem fundo e texto muted`, quiet.backgroundColor === TRANSPARENT && quiet.color === tokens.muted, { bg: quiet.backgroundColor, color: quiet.color })
  check(scenario, `[${theme}] danger: fundo danger/10 e texto danger`, danger.backgroundColor === await readClassSurface(DANGER_SOFT_CLASS) && danger.color === tokens.danger, { bg: danger.backgroundColor, color: danger.color })

  await pageRun(pageFocus, 0, null)
  const visited = []
  for (let step = 0; step < 3; step += 1) {
    await pressTab()
    visited.push(await pageRun(pageActiveText))
  }
  check(scenario, `[${theme}] Tab percorre os botões em ordem: Aprovar, Cancelar, Excluir`, JSON.stringify(visited) === JSON.stringify(['Aprovar', 'Cancelar', 'Excluir']), { visited })
  await pageRun(pageFocus, 1, null)
  const [approveFocus] = await inspect(1)
  check(scenario, `[${theme}] foco do botão: outline sólida 2 px na cor accent (P4)`, approveFocus.outlineStyle === 'solid' && approveFocus.outlineWidth === '2px' && approveFocus.outlineColor === tokens.accent, { style: approveFocus.outlineStyle, width: approveFocus.outlineWidth, color: approveFocus.outlineColor })

  for (const index of [0, 1, 2, 3]) {
    await clickItem(index)
  }
  const pressed = summarizeEvents(await recordedEvents())
  check(scenario, `[${theme}] cada clique emite press uma vez, no botão certo`, JSON.stringify(pressed) === JSON.stringify(['0:press', '1:press', '2:press', '3:press']), { pressed })
  await unmount()
}

async function scenarioDisabled(theme) {
  const scenario = '2 (desabilitado)'
  await mount(theme, [
    { file: BUTTON, props: { variant: 'quiet', size: 'sm' }, text: 'Antes', on: ['press'] },
    { file: BUTTON, props: { variant: 'primary', size: 'lg', disabled: true }, text: 'Enviar', on: ['press'] },
    { file: BUTTON, props: { variant: 'quiet', size: 'sm' }, text: 'Depois', on: ['press'] },
  ])
  const [disabled] = await inspect(1)
  check(scenario, `[${theme}] botão desabilitado: atributo disabled e opacidade 0.4`, disabled.disabled === true && disabled.opacity === '0.4', { disabled: disabled.disabled, opacity: disabled.opacity })

  await pageRun(pageFocus, 0, null)
  await pressTab()
  const afterTab = await pageRun(pageActiveText)
  check(scenario, `[${theme}] Tab pula o botão desabilitado`, afterTab === 'Depois', { afterTab })

  const [hit] = await inspect(1)
  await clickAt(hit.rect.centerX, hit.rect.centerY)
  const afterClick = summarizeEvents(await recordedEvents())
  check(scenario, `[${theme}] clique real no botão desabilitado não emite press`, hit.hitIsTarget && !afterClick.includes('1:press'), { hitIsTarget: hit.hitIsTarget, events: afterClick })

  await pageRun(pageDispatchClick, 1)
  const afterSynthetic = summarizeEvents(await recordedEvents())
  check(scenario, `[${theme}] click disparado por código no desabilitado não emite press`, !afterSynthetic.includes('1:press'), { events: afterSynthetic })

  await clickItem(0)
  const control = summarizeEvents(await recordedEvents())
  check(scenario, `[${theme}] controle: botão habilitado emite press`, JSON.stringify(control) === JSON.stringify(['0:press']), { events: control })
  await unmount()
}

async function scenarioMemoryAndProposal(theme) {
  const scenario = '4 e 5'
  await mount(theme, [
    { file: MEMORY, props: { fact: 'Usa Vite 8 no desktop', author: 'Ember', usage: 'usada em 3 tarefas' }, on: ['forget'] },
    { file: PROPOSAL, props: { title: 'Criar tela de login' }, on: ['create', 'adjust'] },
  ])
  const [kicker] = await inspect(0, 'p')
  check(scenario, `[${theme}] cartão de memória mostra "Memória · fato com autor e uso"`, kicker.text === 'Memória · fato com autor e uso', { text: kicker.text })
  const [meta] = await inspect(0, 'footer span')
  check(scenario, `[${theme}] cartão de memória mostra autor e uso`, meta.text === 'Ember · usada em 3 tarefas', { text: meta.text })
  const [forgetButton] = await inspect(0, 'footer button')
  check(scenario, `[${theme}] cartão de memória mostra "Esquecer"`, forgetButton.text === 'Esquecer', { text: forgetButton.text })

  const proposalTexts = await inspect(1, 'p')
  check(scenario, `[${theme}] proposta mostra kicker e título`, proposalTexts[0].text === 'Proposta para o kanban' && proposalTexts[1].text === 'Criar tela de login', { texts: proposalTexts.map((p) => p.text) })
  const proposalButtons = (await inspect(1, 'button')).map((button) => button.text)
  check(scenario, `[${theme}] proposta mostra "Ajustar" e "Criar no kanban"`, JSON.stringify(proposalButtons) === JSON.stringify(['Ajustar', 'Criar no kanban']), { buttons: proposalButtons })

  await clickItem(0, 'footer button')
  check(scenario, `[${theme}] "Esquecer" emite forget uma vez`, JSON.stringify(summarizeEvents(await recordedEvents())) === JSON.stringify(['0:forget']), { events: summarizeEvents(await recordedEvents()) })

  await clickItem(1, 'footer button:nth-of-type(1)')
  check(scenario, `[${theme}] "Ajustar" emite só adjust`, JSON.stringify(summarizeEvents(await recordedEvents())) === JSON.stringify(['0:forget', '1:adjust']), { events: summarizeEvents(await recordedEvents()) })

  await clickItem(1, 'footer button:nth-of-type(2)')
  check(scenario, `[${theme}] "Criar no kanban" emite só create`, JSON.stringify(summarizeEvents(await recordedEvents())) === JSON.stringify(['0:forget', '1:adjust', '1:create']), { events: summarizeEvents(await recordedEvents()) })
  await unmount()
}

async function scenarioSimpleComponents(theme, tokens) {
  const scenario = 'componentes simples'
  await mount(theme, [
    { file: CHIP, props: { label: 'Vexa', selected: true }, on: ['press'] },
    { file: CHIP, props: { label: 'Ember' }, on: ['press'] },
    { file: CHIP, props: { label: 'Adicionar', kind: 'add' }, on: ['press'] },
    { file: TIP, props: { text: 'Dica: peça a primeira feature na barra.' } },
    { file: EMPTY, props: { title: 'Nenhuma feature ainda', text: 'Peça a primeira na barra de ação.' }, mascot: 'M' },
    { file: EMPTY, props: { title: 'Vazio', text: 'Sem itens' } },
  ])
  const [selectedChip] = await inspect(0)
  check(scenario, `[${theme}] chip selecionado: aria-pressed="true", fundo accent-soft, texto accent`, selectedChip.ariaPressed === 'true' && selectedChip.backgroundColor === tokens['accent-soft'] && selectedChip.color === tokens.accent, { pressed: selectedChip.ariaPressed, bg: selectedChip.backgroundColor, color: selectedChip.color })
  const [idleChip] = await inspect(1)
  check(scenario, `[${theme}] chip não selecionado: aria-pressed="false", fundo surface-2, texto muted`, idleChip.ariaPressed === 'false' && idleChip.backgroundColor === tokens['surface-2'] && idleChip.color === tokens.muted, { pressed: idleChip.ariaPressed, bg: idleChip.backgroundColor, color: idleChip.color })
  const [addChip] = await inspect(2)
  check(scenario, `[${theme}] chip "adicionar": borda tracejada e sem aria-pressed`, addChip.borderStyle === 'dashed' && addChip.ariaPressed === null, { border: addChip.borderStyle, pressed: addChip.ariaPressed })

  await pageRun(pageFocus, 1, null)
  const [chipFocus] = await inspect(1)
  check(scenario, `[${theme}] foco do chip: outline sólida 2 px na cor accent (P4)`, chipFocus.outlineStyle === 'solid' && chipFocus.outlineWidth === '2px' && chipFocus.outlineColor === tokens.accent, { style: chipFocus.outlineStyle, width: chipFocus.outlineWidth, color: chipFocus.outlineColor })

  await clickItem(1)
  check(scenario, `[${theme}] clique no chip emite press uma vez`, JSON.stringify(summarizeEvents(await recordedEvents())) === JSON.stringify(['1:press']), { events: summarizeEvents(await recordedEvents()) })

  const [tip] = await inspect(3)
  check(scenario, `[${theme}] aviso Dica: texto exato, texto accent sobre accent-soft`, tip.text === 'Dica: peça a primeira feature na barra.' && tip.color === tokens.accent && tip.backgroundColor === tokens['accent-soft'], { text: tip.text, color: tip.color, bg: tip.backgroundColor })

  const emptyTexts = await inspect(4, 'p')
  check(scenario, `[${theme}] estado Vazio mostra título e texto`, emptyTexts[0]?.text === 'Nenhuma feature ainda' && emptyTexts[1]?.text === 'Peça a primeira na barra de ação.', { texts: emptyTexts.map((p) => p.text) })
  const [mascot] = await inspect(4, '[data-mascot]')
  check(scenario, `[${theme}] mascote do Vazio fica acima do título`, mascot !== undefined && mascot.rect.bottom <= emptyTexts[0].rect.top + 0.5, { mascotBottom: mascot?.rect.bottom, titleTop: emptyTexts[0].rect.top })
  const [emptyRoot] = await inspect(4)
  check(scenario, `[${theme}] Vazio centralizado (texto center e título no eixo do contêiner)`, emptyTexts[0].textAlign === 'center' && Math.abs(emptyTexts[0].rect.centerX - emptyRoot.rect.centerX) <= 1, { align: emptyTexts[0].textAlign, titleX: emptyTexts[0].rect.centerX, rootX: emptyRoot.rect.centerX })
  const plainEmptyMascots = await inspect(5, '[data-mascot]')
  const plainEmptySvgs = await inspect(5, 'svg')
  check(scenario, `[${theme}] Vazio sem slot mascot não traz mascote embutido`, plainEmptyMascots.length === 0 && plainEmptySvgs.length === 0, { mascots: plainEmptyMascots.length, svgs: plainEmptySvgs.length })
  await unmount()
}

async function scenarioNotice(theme) {
  const scenario = '7'
  await mount(theme, [
    { file: NOTICE, props: { text: '4 cards criados no kanban', undoable: true }, on: ['undo', 'close'] },
    { file: NOTICE, props: { text: 'Sincronizado' }, on: ['undo', 'close'] },
  ])
  const [noticeText] = await inspect(0, 'p')
  check(scenario, `[${theme}] aviso mostra o texto exato`, noticeText.text === '4 cards criados no kanban', { text: noticeText.text })
  const undoButtons = (await inspect(0, 'button')).map((button) => button.text)
  check(scenario, `[${theme}] aviso undoable mostra "Desfazer"`, undoButtons[0] === 'Desfazer', { buttons: undoButtons })
  const plainButtons = (await inspect(1, 'button')).map((button) => button.text)
  check(scenario, `[${theme}] aviso sem undoable não mostra "Desfazer"`, !plainButtons.includes('Desfazer'), { buttons: plainButtons })

  await clickItem(0, 'button')
  const afterUndo = summarizeEvents(await recordedEvents())
  check(scenario, `[${theme}] "Desfazer" emite undo uma vez`, JSON.stringify(afterUndo) === JSON.stringify(['0:undo']), { events: afterUndo })
  check(scenario, `[${theme}] aviso continua visível depois de Desfazer (P3: só evento)`, (await inspect(0, 'p')).length === 1, {})

  await clickItem(0, '[aria-label="Fechar"]')
  const afterClose = summarizeEvents(await recordedEvents())
  check(scenario, `[${theme}] "Fechar" emite close uma vez`, JSON.stringify(afterClose) === JSON.stringify(['0:undo', '0:close']), { events: afterClose })
  await unmount()
}

async function scenarioNarrowContent(theme, tokens) {
  const scenario = 'falha: linha longa'
  const narrowHost = `position:fixed;left:120px;top:24px;z-index:9999;width:${NARROW_HOST_WIDTH_PX}px;background:var(--color-bg);color:var(--color-ink)`
  const longLine = 'const resultado = calcularTudo(' + 'parametroMuitoLongo, '.repeat(14) + 'fim)'
  await mount(theme, [
    {
      file: DIFF,
      props: {
        file: 'desktop/src/ui/UiButton.vue',
        lines: [
          { kind: 'ctx', text: 'const x = 1' },
          { kind: 'del', text: longLine },
          { kind: 'add', text: 'const resultado = 2' },
        ],
      },
    },
    { file: COMMAND, props: { command: 'npm run build -- --mode production --target desktop --sourcemap false --report-compressed-size' } },
  ], { hostStyle: narrowHost, wrapperStyle: 'display:flex;flex-direction:column;gap:16px;align-items:stretch' })

  const [diffRoot] = await inspect(0)
  check(scenario, `[${theme}] bloco de diff cabe no contêiner de ${NARROW_HOST_WIDTH_PX} px`, diffRoot.rect.width <= NARROW_HOST_WIDTH_PX + 0.5, { width: diffRoot.rect.width })
  const [diffScroller] = await inspect(0, 'div.overflow-x-auto')
  check(scenario, `[${theme}] diff: linha longa rola dentro do bloco (scrollWidth > clientWidth)`, diffScroller.scrollWidth > diffScroller.clientWidth, { scrollWidth: diffScroller.scrollWidth, clientWidth: diffScroller.clientWidth })
  const [header] = await inspect(0, 'p')
  check(scenario, `[${theme}] diff mostra o nome do arquivo`, header.text === 'desktop/src/ui/UiButton.vue', { text: header.text })

  const lines = await inspect(0, 'div.whitespace-pre')
  check(scenario, `[${theme}] diff: 3 linhas; ctx com espaço, del com "−" (U+2212) e add com "+"`, lines.length === 3 && lines[0].raw.startsWith(' ') && lines[1].raw.startsWith('−') && lines[2].raw.startsWith('+'), { prefixes: lines.map((line) => line.raw.charAt(0)) })
  check(scenario, `[${theme}] diff: del com fundo danger/10 e add com fundo ok-soft`, lines[1].backgroundColor === await readClassSurface(DANGER_SOFT_CLASS) && lines[2].backgroundColor === await readClassSurface(OK_SOFT_CLASS), { del: lines[1].backgroundColor, add: lines[2].backgroundColor })
  check(scenario, `[${theme}] diff em fonte mono`, /mono/i.test(lines[1].fontFamily), { fontFamily: lines[1].fontFamily })

  const [command] = await inspect(1, 'pre')
  check(scenario, `[${theme}] comando cabe no contêiner e rola internamente`, command.rect.width <= NARROW_HOST_WIDTH_PX + 0.5 && command.scrollWidth > command.clientWidth, { width: command.rect.width, scrollWidth: command.scrollWidth, clientWidth: command.clientWidth })
  check(scenario, `[${theme}] comando em fonte mono com fundo surface-2 e texto exato`, /mono/i.test(command.fontFamily) && command.backgroundColor === tokens['surface-2'] && command.text.startsWith('npm run build'), { fontFamily: command.fontFamily, bg: command.backgroundColor })
  await unmount()
}

async function scenarioBadges(theme, tokens) {
  const scenario = '1 (selo: texto e cor)'
  await mount(theme, BADGE_CASES.map(({ status, label }) => ({ file: BADGE, props: label === undefined ? { status } : { status, label } })))
  for (const [index, badgeCase] of BADGE_CASES.entries()) {
    const [badge] = await inspect(index)
    const expectedText = badgeCase.label ?? badgeCase.status
    const surface = await readClassSurface(badgeCase.surface)
    check(scenario, `[${theme}] selo "${expectedText}": texto presente e cor ${badgeCase.text}`, badge.text === expectedText && badge.color === tokens[badgeCase.text], { text: badge.text, color: badge.color, expected: tokens[badgeCase.text] })
    check(scenario, `[${theme}] selo "${expectedText}": fundo ${badgeCase.surface}`, badge.backgroundColor === surface && surface !== TRANSPARENT, { bg: badge.backgroundColor, expected: surface })
    if (!/^rgb\(\d+, \d+, \d+\)$/.test(surface)) {
      observe(`[${theme}] contraste do selo "${expectedText}"`, 'n/a (fundo com transparência)')
    } else {
      observe(`[${theme}] contraste do selo "${expectedText}"`, `${contrastRatio(badge.color, surface).toFixed(2)}:1`)
    }
  }
  await unmount()
}

async function screenshotGallery(theme) {
  await mount(theme, [
    { file: BUTTON, props: { variant: 'primary', size: 'lg' }, text: 'Salvar', on: ['press'] },
    { file: BUTTON, props: { variant: 'approve', size: 'lg' }, text: 'Aprovar', on: ['press'] },
    { file: BUTTON, props: { variant: 'quiet', size: 'sm' }, text: 'Cancelar', on: ['press'] },
    { file: BUTTON, props: { variant: 'danger', size: 'sm' }, text: 'Excluir', on: ['press'] },
    { file: BUTTON, props: { variant: 'primary', size: 'lg', disabled: true }, text: 'Enviar', on: ['press'] },
    { file: FIELD, props: { label: 'Quantidade', modelValue: '', error: 'Use um número positivo.', hint: '⌘K' }, on: ['update:modelValue'] },
    { file: CHIP, props: { label: 'Vexa', selected: true }, on: ['press'] },
    { file: CHIP, props: { label: 'Ember' }, on: ['press'] },
    { file: CHIP, props: { label: 'Adicionar', kind: 'add' }, on: ['press'] },
    ...BADGE_CASES.map(({ status, label }) => ({ file: BADGE, props: label === undefined ? { status } : { status, label } })),
    { file: MEMORY, props: { fact: 'Usa Vite 8 no desktop', author: 'Ember', usage: 'usada em 3 tarefas' }, on: ['forget'] },
    { file: PROPOSAL, props: { title: 'Criar tela de login' }, on: ['create', 'adjust'] },
    { file: DIFF, props: { file: 'desktop/src/ui/UiButton.vue', lines: [{ kind: 'ctx', text: 'const x = 1' }, { kind: 'del', text: 'const y = 1' }, { kind: 'add', text: 'const y = 2' }] } },
    { file: COMMAND, props: { command: 'npm run typecheck && npm run build' } },
    { file: NOTICE, props: { text: '4 cards criados no kanban', undoable: true }, on: ['undo', 'close'] },
    { file: TIP, props: { text: 'Dica: peça a primeira feature na barra.' } },
    { file: EMPTY, props: { title: 'Nenhuma feature ainda', text: 'Peça a primeira na barra de ação.' }, mascot: 'M' },
  ], { hostStyle: 'position:fixed;left:120px;top:24px;z-index:9999;width:420px;padding:16px;background:var(--color-bg);color:var(--color-ink)', wrapperStyle: 'display:flex;flex-direction:column;gap:14px;align-items:flex-start' })
  await screenshot(`galeria-${theme === 'light' ? 'claro' : 'escuro'}`)
  await unmount()
}

// Um cenário que quebra vira FALHOU com a mensagem, e os demais cenários continuam.
async function runScenario(scenario, theme, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, `[${theme}] cenário roda até o fim`, false, error.message)
    await pageRun(pageUnmount).catch(() => {})
  }
}

async function runTheme(theme) {
  await reloadApp()
  await pageRun(pageSetTheme, theme)
  const tokens = await readTokens()
  await runScenario('3', theme, () => scenarioHighlight(theme, tokens))
  await runScenario('1', theme, () => scenarioField(theme, tokens))
  await runScenario('2', theme, () => scenarioButtons(theme, tokens))
  await runScenario('2 (desabilitado)', theme, () => scenarioDisabled(theme))
  await runScenario('4 e 5', theme, () => scenarioMemoryAndProposal(theme))
  await runScenario('componentes simples', theme, () => scenarioSimpleComponents(theme, tokens))
  await runScenario('7', theme, () => scenarioNotice(theme))
  await runScenario('falha: linha longa', theme, () => scenarioNarrowContent(theme, tokens))
  await runScenario('1 (selo: texto e cor)', theme, () => scenarioBadges(theme, tokens))
  await runScenario('galeria', theme, () => screenshotGallery(theme))
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })
    for (const theme of THEMES) {
      await runTheme(theme)
    }
  } finally {
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify({ checks: results, observacoes: observations }, null, 2))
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
