import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = process.env.COMPONENTES_APP_URL ?? 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-componentes-dados'
const VIEWPORT_HEIGHT = 900
const COMPONENT_WIDTH = 1440
const HEADER_WIDTHS = [1440, 1200, 900]
const OBSERVED_NARROW_WIDTH = 800
const SETTLE_MS = 200
const RESIZE_SETTLE_MS = 300
const RELOAD_SETTLE_MS = 800
const READY_TIMEOUT_MS = 15000
const READY_POLL_MS = 200
const THEMES = ['light', 'dark']
const WCAG_AA_TEXT_RATIO = 4.5
const NON_TEXT_RATIO = 3
const GEOMETRY_TOLERANCE_PX = 0.5
const RING_RADIUS = 20.5
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS
const TOKEN_NAMES = ['ink', 'muted', 'surface', 'surface-2', 'line', 'bg', 'accent', 'accent-ink', 'ok', 'warn', 'danger']
const TRANSPARENT = 'rgba(0, 0, 0, 0)'
const HOST_STYLE =
  'position:fixed;left:24px;top:24px;z-index:9999;width:420px;padding:16px;background:var(--color-bg);color:var(--color-ink)'
const NARROW_HOST_STYLE = HOST_STYLE.replace('width:420px', 'width:240px')
const TABLE_HOST_STYLE = HOST_STYLE.replace('width:420px', 'width:300px')
const WRAPPER_STYLE = 'display:flex;flex-direction:column;gap:16px;align-items:stretch'
const UI = {
  SEGMENTED: '/src/ui/UiSegmented.vue',
  SWITCH: '/src/ui/UiSwitch.vue',
  SELECT: '/src/ui/UiSelect.vue',
  PROGRESS: '/src/ui/UiProgress.vue',
  STAT: '/src/ui/UiStat.vue',
  TABLE: '/src/ui/UiTable.vue',
}
const THEME_OPTIONS = [
  { label: 'Claro', value: 'light' },
  { label: 'Escuro', value: 'dark' },
  { label: 'Sistema', value: 'system' },
]
const MODEL_OPTIONS = [
  { label: 'Opus', value: 'opus' },
  { label: 'Sonnet', value: 'sonnet' },
  { label: 'Haiku', value: 'haiku' },
]
const KEYS = {
  Tab: { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 },
  Space: { key: ' ', code: 'Space', windowsVirtualKeyCode: 32, nativeVirtualKeyCode: 32, text: ' ' },
  Enter: { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, text: '\r' },
  ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40, nativeVirtualKeyCode: 40 },
}
const STYLE_NAMES = [
  'color', 'background-color', 'opacity', 'outline-style', 'outline-width', 'outline-color', 'font-weight',
  'font-size', 'font-variant-numeric', 'text-align', 'white-space', 'cursor', 'border-top-left-radius',
  'border-top-color', 'border-bottom-style', 'padding-top', 'padding-left', 'overflow-x', 'flex-wrap',
  'stroke', 'min-width', 'width', 'height', 'column-gap', 'row-gap', 'box-shadow',
]
const ATTR_NAMES = [
  'role', 'aria-pressed', 'aria-checked', 'aria-valuenow', 'aria-valuemax', 'aria-valuemin', 'aria-hidden',
  'aria-disabled', 'aria-label', 'stroke-dasharray', 'data-slot', 'scope',
]
const PROGRESS_CASES = [
  { value: 0 },
  { value: 100 },
  { value: 150 },
  { value: -10 },
  { value: 'abc' },
  { value: 74, faixa: true },
  { value: 75, faixa: true },
  { value: 89, faixa: true },
  { value: 90, faixa: true },
  { value: 100, faixa: true },
  { value: 95, faixa: true, tone: 'ok' },
  { value: 95 },
]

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

// Cada função de página é serializada e roda dentro do WebView: não pode usar constantes do Node.
function pageRun(fn, ...args) {
  return evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)
}

async function pressKey(name) {
  const definition = KEYS[name]
  const { text, ...keyUp } = definition
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...definition })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...keyUp })
  await wait(SETTLE_MS)
}

async function clickAt(x, y) {
  const mouse = { x, y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

async function clickNth(index, selector, nth) {
  const [target] = (await inspect(index, selector)).slice(nth, nth + 1)
  await clickAt(target.rect.left + target.rect.width / 2, target.rect.top + target.rect.height / 2)
}

async function setViewport(width) {
  await send('Emulation.setDeviceMetricsOverride', { width, height: VIEWPORT_HEIGHT, deviceScaleFactor: 1, mobile: false })
  await wait(RESIZE_SETTLE_MS)
}

async function screenshot(name) {
  const bottom = await pageRun(() => window.__e2e.host.getBoundingClientRect().bottom)
  const clip = { x: 0, y: 0, width: COMPONENT_WIDTH, height: Math.ceil(bottom) + 24, scale: 1 }
  const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function screenshotViewport(name, height) {
  const clip = { x: 0, y: 0, width: await pageRun(() => window.innerWidth), height, scale: 1 }
  const { data } = await send('Page.captureScreenshot', { format: 'png', clip })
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

function pageAppReady() {
  return Boolean(document.querySelector('#app')?.__vue_app__)
}

function pageSetTheme(theme) {
  document.documentElement.dataset.theme = theme
}

// Monta os componentes num único app Vue. `model` vira v-model com estado reativo (o pai atualiza o valor),
// para que o componente mostre o valor novo depois de um clique, como faria na tela real.
async function pageMount({ items, hostStyle, wrapperStyle }) {
  // Vue precisa ser a mesma instância do app: o Vite versiona o módulo (?v=...), e importar sem a query cria uma segunda cópia.
  const vueUrl = performance.getEntriesByType('resource').map((entry) => entry.name).find((name) => name.includes('/node_modules/.vite/deps/vue.js'))
  const vue = await import(vueUrl)
  const modules = await Promise.all(items.map((item) => import(item.file)))
  const events = []
  const host = document.createElement('div')
  host.style.cssText = hostStyle
  document.body.append(host)
  const models = items.map((item) => vue.reactive({ value: item.model ?? null }))
  const app = vue.createApp({
    render: () =>
      vue.h(
        'div',
        { style: wrapperStyle },
        items.map((item, index) => {
          const props = { ...item.props }
          if ('model' in item) {
            props.modelValue = models[index].value
            props['onUpdate:modelValue'] = (value) => {
              models[index].value = value
              events.push({ index, name: 'update:modelValue', payload: value })
            }
          }
          const slots = {}
          for (const slotName of item.slotNames ?? []) {
            slots[slotName] = (scope) => vue.h('strong', { 'data-slot': slotName }, `custom:${scope.value}`)
          }
          return vue.h(modules[index].default, props, slots)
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

function pageInspect(index, selector, styleNames, attrNames) {
  return window.__e2e.findAll(index, selector).map((el) => {
    const box = el.getBoundingClientRect()
    const style = getComputedStyle(el)
    return {
      tag: el.tagName.toLowerCase(),
      text: el.textContent.trim(),
      rect: { left: box.left, top: box.top, right: box.right, bottom: box.bottom, width: box.width, height: box.height },
      style: Object.fromEntries(styleNames.map((name) => [name, style.getPropertyValue(name)])),
      attrs: Object.fromEntries(attrNames.map((name) => [name, el.getAttribute(name)])),
      scrollWidth: el.scrollWidth,
      clientWidth: el.clientWidth,
      disabled: 'disabled' in el ? el.disabled : null,
      value: 'value' in el ? el.value : null,
      selectedText: el instanceof HTMLSelectElement ? (el.selectedOptions[0]?.textContent.trim() ?? null) : null,
    }
  })
}

function pageFocusNth(index, selector, nth) {
  window.__e2e.findAll(index, selector)[nth].focus()
}

function pageActive() {
  const roots = [...window.__e2e.host.firstElementChild.children]
  const active = document.activeElement
  return {
    item: roots.findIndex((root) => root.contains(active)),
    text: active?.textContent.trim() ?? null,
    tag: active?.tagName.toLowerCase() ?? null,
  }
}

function pageEvents() {
  return window.__e2e.events
}

function pageTokenColors(names) {
  return Object.fromEntries(
    names.map((name) => {
      const el = document.createElement('div')
      el.style.color = `var(--color-${name})`
      document.body.append(el)
      const color = getComputedStyle(el).color
      el.remove()
      return [name, color]
    }),
  )
}

function pageThemeGroup() {
  const group = document.querySelector('[role="group"][aria-label="Tema"]')
  if (group === null) {
    return null
  }
  const box = (el) => {
    const rect = el.getBoundingClientRect()
    return { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom, width: rect.width, height: rect.height }
  }
  return {
    group: { ...box(group), scrollWidth: group.scrollWidth, clientWidth: group.clientWidth, overflowX: getComputedStyle(group).overflowX },
    options: [...group.querySelectorAll('button')].map((button) => ({
      text: button.textContent.trim(),
      pressed: button.getAttribute('aria-pressed'),
      ...box(button),
    })),
    dataTheme: document.documentElement.getAttribute('data-theme'),
  }
}

// Compara a cápsula migrada com o markup original de ThemeSwitch.vue (git HEAD) renderizado lado a lado.
function pageCompareLegacyThemeSwitch(styleNames) {
  const live = document.querySelector('[role="group"][aria-label="Tema"]')
  const pick = (el) => {
    const style = getComputedStyle(el)
    return Object.fromEntries(styleNames.map((name) => [name, style.getPropertyValue(name)]))
  }
  const liveGroup = pick(live)
  const liveOptions = [...live.querySelectorAll('button')].map(pick)
  const legacyOption = (label, active) =>
    `<button type="button" class="cursor-pointer whitespace-nowrap rounded-control-sm px-3 py-1.25 text-caption${
      active ? ' bg-surface font-medium text-ink shadow-seg' : ' text-muted'
    }" aria-pressed="${active}">${label}</button>`
  const wrap = document.createElement('div')
  wrap.style.cssText = 'position:fixed;left:24px;top:420px;z-index:9999;background:var(--color-bg)'
  wrap.innerHTML = `<div class="flex gap-0.5 rounded-control bg-surface-2 p-0.75" role="group" aria-label="Tema">${legacyOption('Claro', false)}${legacyOption('Escuro', false)}${legacyOption('Sistema', true)}</div>`
  document.body.append(wrap)
  const legacy = wrap.firstElementChild
  const legacyGroup = pick(legacy)
  const legacyOptions = [...legacy.querySelectorAll('button')].map(pick)
  wrap.remove()
  return { liveGroup, liveOptions, legacyGroup, legacyOptions }
}

const inspect = (index, selector = null) => pageRun(pageInspect, index, selector, STYLE_NAMES, ATTR_NAMES)
const active = () => pageRun(pageActive)
const recordedEvents = () => pageRun(pageEvents)
const readTokens = () => pageRun(pageTokenColors, TOKEN_NAMES)
const focusNth = (index, selector, nth) => pageRun(pageFocusNth, index, selector, nth)
const blurActive = () => pageRun(() => document.activeElement?.blur())

async function mount(items, hostStyle = HOST_STYLE) {
  await pageRun(pageMount, { items, hostStyle, wrapperStyle: WRAPPER_STYLE })
}

const unmount = () => pageRun(pageUnmount)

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

function tokenNameOf(color, tokens) {
  return Object.keys(tokens).find((name) => tokens[name] === color) ?? `fora dos tokens (${color})`
}

function checkFocusRing(scenario, name, info, tokens) {
  check(
    scenario,
    `${name}: foco visível (contorno sólido, 2px, accent)`,
    info.style['outline-style'] === 'solid' && info.style['outline-width'] === '2px' && info.style['outline-color'] === tokens.accent,
    { style: info.style },
  )
}

async function scenarioSegmented(theme) {
  const scenario = `UiSegmented [${theme}]`
  await mount([
    { file: UI.SEGMENTED, props: { options: THEME_OPTIONS, label: 'Abas de teste' }, model: 'dark' },
    { file: UI.SEGMENTED, props: { options: THEME_OPTIONS, label: 'Abas bloqueadas', disabled: true }, model: 'light' },
  ])
  const tokens = await readTokens()
  const buttons = await inspect(0, 'button')
  const pressed = buttons.map((button) => button.attrs['aria-pressed'])
  check(scenario, 'destaca só a opção selecionada (aria-pressed)', JSON.stringify(pressed) === '["false","true","false"]', { pressed })
  const [claro, escuro] = buttons
  check(
    scenario,
    'opção ativa: texto ink, fundo surface, peso 500 e sombra seg; inativa: texto muted',
    escuro.style.color === tokens.ink &&
      escuro.style['background-color'] === tokens.surface &&
      escuro.style['font-weight'] === '500' &&
      escuro.style['box-shadow'] !== 'none' &&
      claro.style.color === tokens.muted,
    { active: escuro.style, inactive: claro.style, tokens },
  )
  const activeRatio = contrastRatio(tokens.ink, tokens.surface)
  const inactiveRatio = contrastRatio(tokens.muted, tokens['surface-2'])
  check(scenario, `contraste do texto ativo ≥ ${WCAG_AA_TEXT_RATIO}:1`, activeRatio >= WCAG_AA_TEXT_RATIO, { ratio: activeRatio.toFixed(2) })
  check(scenario, `contraste do texto inativo ≥ ${WCAG_AA_TEXT_RATIO}:1`, inactiveRatio >= WCAG_AA_TEXT_RATIO, { ratio: inactiveRatio.toFixed(2) })
  await focusNth(0, 'button', 1)
  checkFocusRing(scenario, 'opção', (await inspect(0, 'button'))[1], tokens)

  const before = (await recordedEvents()).length
  await clickNth(0, 'button', 0)
  const afterClick = await recordedEvents()
  check(
    scenario,
    'clique em Claro emite update:modelValue com "light" e troca o destaque',
    afterClick.length === before + 1 && afterClick.at(-1).payload === 'light' && afterClick.at(-1).index === 0,
    { events: afterClick.slice(before) },
  )
  check(
    scenario,
    'após o clique, só Claro fica marcado',
    JSON.stringify((await inspect(0, 'button')).map((b) => b.attrs['aria-pressed'])) === '["true","false","false"]',
  )

  await focusNth(0, 'button', 1)
  await pressKey('Space')
  const afterSpace = await recordedEvents()
  check(scenario, 'Espaço sobre Escuro emite "dark"', afterSpace.at(-1).payload === 'dark', { last: afterSpace.at(-1) })

  await focusNth(0, 'button', 2)
  await pressKey('Enter')
  const afterEnter = await recordedEvents()
  check(scenario, 'Enter sobre Sistema emite "system"', afterEnter.at(-1).payload === 'system', { last: afterEnter.at(-1) })

  await focusNth(0, 'button', 0)
  await pressKey('Tab')
  const tabbed = await active()
  check(scenario, 'Tab a partir de Claro foca Escuro (navegação por teclado)', tabbed.text === 'Escuro' && tabbed.item === 0, { tabbed })

  await blurActive()
  const disabledBefore = (await recordedEvents()).length
  const [disabledGroup] = await inspect(1, null)
  const disabledButtons = await inspect(1, 'button')
  check(scenario, 'grupo desabilitado: aria-disabled="true" e opacity 0.4', disabledGroup.attrs['aria-disabled'] === 'true' && disabledGroup.style.opacity === '0.4', {
    ariaDisabled: disabledGroup.attrs['aria-disabled'],
    opacity: disabledGroup.style.opacity,
  })
  await clickNth(1, 'button', 1)
  await focusNth(1, 'button', 1)
  const afterDisabledFocus = await active()
  await pressKey('Tab')
  await pressKey('Space')
  const afterDisabled = await recordedEvents()
  check(
    scenario,
    'grupo desabilitado não emite evento por clique, foco ou teclado',
    afterDisabled.length === disabledBefore && afterDisabledFocus.item !== 1 && disabledButtons.every((b) => b.disabled === true),
    { disabledBefore, after: afterDisabled.length, focused: afterDisabledFocus },
  )
  check(scenario, 'grupo desabilitado mantém a marcação original (Claro)', JSON.stringify((await inspect(1, 'button')).map((b) => b.attrs['aria-pressed'])) === '["true","false","false"]')
  await screenshot(`segmented-${theme}`)
  await unmount()
}

async function scenarioSegmentedLayout(theme) {
  const scenario = `UiSegmented largura [${theme}]`
  const LONG_OPTIONS = [
    { label: 'Visão geral dos projetos', value: 'geral' },
    { label: 'Conversas com os agentes', value: 'conversas' },
    { label: 'Configurações avançadas', value: 'config' },
  ]
  await mount(
    [
      { file: UI.SEGMENTED, props: { options: LONG_OPTIONS, label: 'Quebra' , wrap: true }, model: 'geral' },
      { file: UI.SEGMENTED, props: { options: LONG_OPTIONS, label: 'Rolagem' }, model: 'geral' },
    ],
    NARROW_HOST_STYLE,
  )
  const [wrapRoot] = await inspect(0, null)
  const wrapTops = new Set((await inspect(0, 'button')).map((b) => Math.round(b.rect.top)))
  check(scenario, 'wrap: opções quebram em mais de uma linha dentro de 240 px', wrapRoot.style['flex-wrap'] === 'wrap' && wrapTops.size > 1, {
    flexWrap: wrapRoot.style['flex-wrap'],
    rows: wrapTops.size,
  })
  check(scenario, 'wrap: nenhuma opção estoura o grupo', wrapRoot.scrollWidth <= wrapRoot.clientWidth + GEOMETRY_TOLERANCE_PX, {
    scrollWidth: wrapRoot.scrollWidth,
    clientWidth: wrapRoot.clientWidth,
  })

  const [scrollRoot] = await inspect(1, null)
  const scrollTops = new Set((await inspect(1, 'button')).map((b) => Math.round(b.rect.top)))
  const whiteSpace = (await inspect(1, 'button')).map((b) => b.style['white-space'])
  check(
    scenario,
    'sem wrap: opções em uma linha só, com rolagem horizontal dentro do grupo',
    scrollRoot.style['overflow-x'] === 'auto' && scrollTops.size === 1 && scrollRoot.scrollWidth > scrollRoot.clientWidth && whiteSpace.every((ws) => ws === 'nowrap'),
    { overflowX: scrollRoot.style['overflow-x'], rows: scrollTops.size, scrollWidth: scrollRoot.scrollWidth, clientWidth: scrollRoot.clientWidth },
  )
  await unmount()
}

async function scenarioSwitch(theme) {
  const scenario = `UiSwitch [${theme}]`
  await mount([
    { file: UI.SWITCH, props: { label: 'Notificações' }, model: false },
    { file: UI.SWITCH, props: { label: 'Bloqueado', disabled: true }, model: false },
  ])
  const tokens = await readTokens()
  const [track] = await inspect(0, null)
  const knob = (await inspect(0, 'span'))[0]
  check(
    scenario,
    'role switch com aria-checked="false" e rótulo acessível',
    track.attrs.role === 'switch' && track.attrs['aria-checked'] === 'false' && track.attrs['aria-label'] === 'Notificações',
    { attrs: track.attrs },
  )
  check(
    scenario,
    'trilho 36 × 20 px e bolinha 16 px',
    Math.round(track.rect.width) === 36 && Math.round(track.rect.height) === 20 && Math.round(knob.rect.width) === 16,
    { track: track.rect, knob: knob.rect },
  )
  check(scenario, 'desligado: trilho line, bolinha ink', track.style['background-color'] === tokens.line && knob.style['background-color'] === tokens.ink, {
    track: track.style['background-color'],
    knob: knob.style['background-color'],
  })
  const offKnobLeft = knob.rect.left
  const offRatio = contrastRatio(tokens.line, tokens.bg)
  observe(`UiSwitch [${theme}]: contraste do trilho desligado contra o fundo`, `${offRatio.toFixed(2)}:1 (limiar não textual ${NON_TEXT_RATIO}:1)`)

  await clickNth(0, null, 0)
  const onEvents = await recordedEvents()
  const [onTrack] = await inspect(0, null)
  const onKnob = (await inspect(0, 'span'))[0]
  check(scenario, 'clique liga: emite true e aria-checked="true"', onEvents.at(-1).payload === true && onTrack.attrs['aria-checked'] === 'true', {
    last: onEvents.at(-1),
    attr: onTrack.attrs['aria-checked'],
  })
  check(scenario, 'ligado: trilho accent, bolinha accent-ink e deslocada 16 px', onTrack.style['background-color'] === tokens.accent && onKnob.style['background-color'] === tokens['accent-ink'] && Math.abs(onKnob.rect.left - offKnobLeft - 16) <= GEOMETRY_TOLERANCE_PX, {
    track: onTrack.style['background-color'],
    knob: onKnob.style['background-color'],
    shift: onKnob.rect.left - offKnobLeft,
  })
  observe(`UiSwitch [${theme}]: contraste da bolinha ligada contra o trilho`, `${contrastRatio(tokens['accent-ink'], tokens.accent).toFixed(2)}:1`)

  await focusNth(0, null, 0)
  checkFocusRing(scenario, 'alternador', (await inspect(0, null))[0], tokens)
  await pressKey('Space')
  const offEvents = await recordedEvents()
  const [afterSpace] = await inspect(0, null)
  check(scenario, 'Espaço alterna de volta e emite false', offEvents.at(-1).payload === false && afterSpace.attrs['aria-checked'] === 'false', { last: offEvents.at(-1) })

  const before = offEvents.length
  await clickNth(1, null, 0)
  await focusNth(1, null, 0)
  await focusNth(0, null, 0)
  await pressKey('Tab')
  await pressKey('Space')
  const after = await recordedEvents()
  const [disabled] = await inspect(1, null)
  check(
    scenario,
    'desabilitado: clique, foco e Espaço não alternam nem emitem',
    after.length === before && disabled.attrs['aria-checked'] === 'false' && disabled.attrs['aria-disabled'] === 'true' && disabled.disabled === true && disabled.style.opacity === '0.4',
    { before, after: after.length, disabled: disabled.attrs },
  )
  await screenshot(`switch-${theme}`)
  await unmount()
}

async function scenarioSelect(theme) {
  const scenario = `UiSelect [${theme}]`
  await mount([
    { file: UI.SELECT, props: { label: 'Modelo', options: MODEL_OPTIONS }, model: 'sonnet' },
    { file: UI.SELECT, props: { label: 'Sem escolha', placeholder: 'Escolha um modelo', options: MODEL_OPTIONS }, model: null },
    { file: UI.SELECT, props: { label: 'Bloqueado', options: MODEL_OPTIONS, disabled: true }, model: 'opus' },
  ])
  const tokens = await readTokens()
  const [select] = await inspect(0, 'select')
  check(scenario, 'mostra a opção selecionada, não a primeira', select.value === 'sonnet' && select.selectedText === 'Sonnet', {
    value: select.value,
    text: select.selectedText,
  })
  check(
    scenario,
    'altura 36, raio control, borda line e fundo surface',
    select.style.height === '36px' && select.style['border-top-left-radius'] === '10px' && select.style['background-color'] === tokens.surface && select.style['border-top-color'] === tokens.line,
    { style: select.style },
  )
  await focusNth(0, 'select', 0)
  checkFocusRing(scenario, 'seletor', (await inspect(0, 'select'))[0], tokens)
  await pressKey('ArrowDown')
  const events = await recordedEvents()
  const [afterKey] = await inspect(0, 'select')
  check(scenario, 'seta para baixo troca para a opção seguinte e emite o valor', events.at(-1).payload === 'haiku' && afterKey.value === 'haiku', {
    last: events.at(-1),
    value: afterKey.value,
  })

  const [placeholder] = await inspect(1, 'select')
  const placeholderOption = (await inspect(1, 'option'))[0]
  check(
    scenario,
    'sem valor: mostra o placeholder, desabilitado como opção',
    placeholder.value === '' && placeholder.selectedText === 'Escolha um modelo' && placeholderOption.disabled === true,
    { value: placeholder.value, text: placeholder.selectedText, optionDisabled: placeholderOption.disabled },
  )

  const before = (await recordedEvents()).length
  await blurActive()
  await focusNth(2, 'select', 0)
  const focused = await active()
  await pressKey('ArrowDown')
  const [blocked] = await inspect(2, 'select')
  const after = await recordedEvents()
  check(
    scenario,
    'desabilitado: não recebe foco, não troca o valor e não emite',
    focused.item !== 2 && blocked.value === 'opus' && blocked.disabled === true && blocked.attrs['aria-disabled'] === 'true' && after.length === before,
    { focused, value: blocked.value, before, after: after.length },
  )
  await screenshot(`select-${theme}`)
  await unmount()
}

async function scenarioProgress(theme) {
  const scenario = `UiProgress [${theme}]`
  await mount(
    PROGRESS_CASES.map((props) => ({ file: UI.PROGRESS, props })),
  )
  const tokens = await readTokens()
  const expected = [0, 100, 100, 0, 0, 74, 75, 89, 90, 100, 95, 95]
  const expectedColor = [null, null, null, null, null, tokens.ink, tokens.warn, tokens.warn, tokens.danger, tokens.danger, tokens.ok, tokens.accent]
  const bars = []
  for (let index = 0; index < PROGRESS_CASES.length; index += 1) {
    const [bar] = await inspect(index, null)
    const [fill] = await inspect(index, 'span')
    bars.push({ bar, fill })
  }
  const label = (index) => `${JSON.stringify(PROGRESS_CASES[index].value)}${PROGRESS_CASES[index].faixa ? ' faixa' : ''}${PROGRESS_CASES[index].tone ? ` tone=${PROGRESS_CASES[index].tone}` : ''}`
  const rangeChecks = bars.slice(0, 5)
  check(
    scenario,
    'limites: 0→0, 100→100, 150→100, -10→0, texto não numérico→0 (aria-valuenow)',
    rangeChecks.map((item) => item.bar.attrs['aria-valuenow']).join(',') === '0,100,100,0,0' &&
      rangeChecks.every((item) => item.bar.attrs.role === 'progressbar' && item.bar.attrs['aria-valuemin'] === '0' && item.bar.attrs['aria-valuemax'] === '100'),
    rangeChecks.map((item) => item.bar.attrs['aria-valuenow']),
  )
  const widthRatios = bars.map((item) => item.fill.rect.width / item.bar.rect.width)
  const expectedRatios = expected.map((value) => value / 100)
  const widthOk = widthRatios.every((ratio, index) => Math.abs(ratio - expectedRatios[index]) <= 0.01)
  check(scenario, 'largura do preenchimento proporcional ao valor limitado', widthOk, {
    ratios: widthRatios.map((ratio) => ratio.toFixed(3)),
  })
  for (const index of [5, 6, 7, 8, 9, 10, 11]) {
    const color = bars[index].fill.style['background-color']
    check(scenario, `cor da faixa para ${label(index)} = ${tokenNameOf(expectedColor[index], tokens)}`, color === expectedColor[index], {
      color,
      expected: expectedColor[index],
    })
  }
  check(scenario, 'faixa 74 e 75 mudam de cor (limiar de aviso em 75)', bars[5].fill.style['background-color'] !== bars[6].fill.style['background-color'])
  check(scenario, 'faixa 89 e 90 mudam de cor (limiar de perigo em 90)', bars[7].fill.style['background-color'] !== bars[8].fill.style['background-color'])
  check(scenario, 'tom explícito vence a faixa (95 com tone ok fica ok)', bars[10].fill.style['background-color'] === tokens.ok)
  check(scenario, 'sem faixa e sem tom, 95 fica accent', bars[11].fill.style['background-color'] === tokens.accent)
  await screenshot(`progress-${theme}`)
  await unmount()
}

async function scenarioStat(theme) {
  const scenario = `UiStat [${theme}]`
  await mount([
    { file: UI.STAT, props: { label: 'Concluídas', value: '12', variant: 'progress', percent: 95, note: 'de 13 tarefas' } },
    { file: UI.STAT, props: { label: 'De primeira', value: '78%', variant: 'ring', percent: 78 } },
    { file: UI.STAT, props: { label: 'Tempo médio', value: '4,2 min', variant: 'trend', trend: { direction: 'down', text: '0,8 min a menos' } } },
    { file: UI.STAT, props: { label: 'Tempo médio', value: '4,2 min', variant: 'trend', trend: { direction: 'up', text: '+0,8 min' } } },
    { file: UI.STAT, props: { label: 'Anel zerado', value: '0%', variant: 'ring', percent: 0 } },
    { file: UI.STAT, props: { label: 'Anel cheio', value: '100%', variant: 'ring', percent: 100 } },
    { file: UI.STAT, props: { label: 'Anel com tom', value: '78%', variant: 'ring', percent: 78, tone: 'warn' } },
    { file: UI.STAT, props: { label: 'Progresso com tom', value: '10%', variant: 'progress', percent: 10, tone: 'danger' } },
  ])
  const tokens = await readTokens()
  const [progressCard] = await inspect(0, null)
  check(
    scenario,
    'variação progresso: rótulo, valor e nota presentes; cartão surface com borda line e padding 14',
    (await inspect(0, 'p')).map((p) => p.text).join('|') === 'Concluídas|12|de 13 tarefas' &&
      progressCard.style['background-color'] === tokens.surface &&
      progressCard.style['padding-top'] === '14px',
    { texts: (await inspect(0, 'p')).map((p) => p.text), style: progressCard.style },
  )
  const [progressFill] = await inspect(0, '[role="progressbar"] span')
  check(
    scenario,
    'progresso 95% sem tom: barra na cor accent (faixa de uso não é imposta a métrica)',
    progressFill.style['background-color'] === tokens.accent,
    { fill: tokenNameOf(progressFill.style['background-color'], tokens) },
  )
  const [toneFill] = await inspect(7, '[role="progressbar"] span')
  check(scenario, 'progresso com tom danger explícito: barra danger', toneFill.style['background-color'] === tokens.danger, {
    fill: tokenNameOf(toneFill.style['background-color'], tokens),
  })

  const ringCircles = await inspect(1, 'circle')
  const dash = ringCircles[1].attrs['stroke-dasharray'].split(' ').map(Number)
  check(scenario, 'anel 78%: dois traços, arco com comprimento de 78% da circunferência', ringCircles.length === 2 && Math.abs(dash[0] - RING_CIRCUMFERENCE * 0.78) <= 0.2, {
    dash,
    expected: (RING_CIRCUMFERENCE * 0.78).toFixed(1),
  })
  check(scenario, 'anel 78% sem tom usa accent (sem faixa imposta)', ringCircles[1].style.stroke === tokens.accent, { stroke: ringCircles[1].style.stroke })
  const toneRing = await inspect(6, 'circle')
  check(scenario, 'anel 78% com tom warn explícito usa warn', toneRing[1].style.stroke === tokens.warn, { stroke: toneRing[1].style.stroke })
  check(scenario, 'anel 78% mostra o percentual no centro', (await inspect(1, 'span')).some((s) => s.text === '78%'))

  const zeroCircles = await inspect(4, 'circle')
  check(scenario, 'anel 0%: sem arco (só o traço de fundo) e texto 0%', zeroCircles.length === 1 && (await inspect(4, 'span')).some((s) => s.text === '0%'), {
    circles: zeroCircles.length,
  })

  const fullCircles = await inspect(5, 'circle')
  const fullDash = fullCircles[1].attrs['stroke-dasharray'].split(' ').map(Number)
  const [fullSvg] = await inspect(5, 'svg')
  const arcInside = fullCircles[1].rect.left >= fullSvg.rect.left - 1 && fullCircles[1].rect.right <= fullSvg.rect.right + 1
  check(scenario, 'anel 100%: arco ocupa a circunferência inteira e fica dentro do svg de 44 px', fullCircles.length === 2 && Math.abs(fullDash[0] - RING_CIRCUMFERENCE) <= 0.2 && arcInside && Math.round(fullSvg.rect.width) === 44, {
    dash: fullDash,
    svgWidth: fullSvg.rect.width,
  })
  check(scenario, 'anel 100% sem tom usa accent (sem faixa imposta)', fullCircles[1].style.stroke === tokens.accent, { stroke: fullCircles[1].style.stroke })

  const [downTrend] = (await inspect(2, 'p')).filter((p) => p.text.includes('0,8 min'))
  const [arrowDown] = await inspect(2, 'span[aria-hidden="true"]')
  check(
    scenario,
    'tendência negativa: seta ↓ e texto em danger',
    downTrend.text.startsWith('↓') && downTrend.style.color === tokens.danger && arrowDown.text === '↓' && arrowDown.attrs['aria-hidden'] === 'true',
    { text: downTrend.text, color: downTrend.style.color },
  )
  const [upTrend] = (await inspect(3, 'p')).filter((p) => p.text.includes('+0,8 min'))
  check(scenario, 'tendência positiva: seta ↑, sinal "+" no texto e cor ok', upTrend.text.startsWith('↑ +0,8') && upTrend.style.color === tokens.ok, {
    text: upTrend.text,
    color: upTrend.style.color,
  })
  observe(`UiStat [${theme}]: tendência`, 'a seta é aria-hidden; o sinal textual vem da página, o componente só mostra o texto recebido')
  await screenshot(`stat-${theme}`)
  await unmount()
}

async function scenarioTable(theme) {
  const scenario = `UiTable [${theme}]`
  await mount([
    {
      file: UI.TABLE,
      props: {
        columns: [
          { key: 'name', title: 'Agente' },
          { key: 'total', title: 'Total', align: 'right' },
        ],
        rows: [{ name: 'Zeus', total: 1234 }, { name: 'Hera' }],
      },
    },
    { file: UI.TABLE, props: { columns: [{ key: 'name', title: 'Agente' }], rows: [] } },
    {
      file: UI.TABLE,
      props: { columns: [{ key: 'value', title: 'Valor', align: 'right' }], rows: [{ value: '1' }] },
      slotNames: ['cell-value'],
    },
  ])
  const tokens = await readTokens()
  const headers = await inspect(0, 'th')
  const cells = await inspect(0, 'tbody td')
  check(
    scenario,
    'cabeçalho com colunas na ordem e scope="col"',
    headers.map((h) => h.text).join('|') === 'Agente|Total' && headers.every((h) => h.attrs.scope === 'col'),
    headers.map((h) => h.text),
  )
  check(scenario, 'número alinhado à direita com tabular-nums', cells[1].text === '1234' && cells[1].style['text-align'] === 'right' && cells[1].style['font-variant-numeric'] === 'tabular-nums', {
    text: cells[1].text,
    align: cells[1].style['text-align'],
    numeric: cells[1].style['font-variant-numeric'],
  })
  check(scenario, 'linha sem a chave "total" mostra célula vazia, sem "undefined"', cells[2].text === 'Hera' && cells[3].text === '' && !cells.some((c) => c.text.includes('undefined')), {
    cells: cells.map((c) => c.text),
  })
  check(scenario, 'linhas separadas por borda line', (await inspect(0, 'tbody tr')).every((tr) => tr.style['border-bottom-style'] === 'solid'))
  check(scenario, 'cabeçalho em muted (texto secundário)', headers[0].style.color === tokens.muted)
  const emptyRows = await inspect(1, 'tbody tr')
  const emptyHeaders = await inspect(1, 'th')
  check(scenario, 'tabela vazia: cabeçalho presente e nenhuma linha', emptyRows.length === 0 && emptyHeaders.length === 1, { rows: emptyRows.length })
  const [slotted] = await inspect(2, '[data-slot="cell-value"]')
  check(scenario, 'slot cell-value substitui o conteúdo da célula', slotted?.text === 'custom:1', { text: slotted?.text })
  await screenshot(`table-${theme}`)
  await unmount()

  await mount(
    [
      {
        file: UI.TABLE,
        props: {
          columns: [
            { key: 'name', title: 'Agente' },
            { key: 'note', title: 'Nota' },
          ],
          rows: [{ name: 'Ares', note: 'x'.repeat(200) }],
          minWidth: 600,
        },
      },
    ],
    TABLE_HOST_STYLE,
  )
  const [wideRoot] = await inspect(0, null)
  const [wideTable] = await inspect(0, 'table')
  const [longCell] = await inspect(0, 'tbody td:nth-child(2)')
  check(scenario, 'largura mínima 600 px dentro de um contêiner de 300 px: rola na horizontal dentro do componente', wideRoot.style['overflow-x'] === 'auto' && wideRoot.scrollWidth > wideRoot.clientWidth && wideTable.style['min-width'] === '600px', {
    overflowX: wideRoot.style['overflow-x'],
    scrollWidth: wideRoot.scrollWidth,
    clientWidth: wideRoot.clientWidth,
    minWidth: wideTable.style['min-width'],
  })
  check(scenario, 'texto longo (200 caracteres sem espaço) é mantido inteiro, sem truncar', longCell.text.length === 200, { length: longCell.text.length })
  const pageOverflows = await pageRun(() => document.documentElement.scrollWidth > window.innerWidth + 1)
  check(scenario, 'a rolagem da tabela não estoura a página', !pageOverflows)
  await unmount()
}

async function scenarioHeader() {
  const scenario = 'ThemeSwitch no cabeçalho de Conversas'
  await reloadApp()
  await setViewport(COMPONENT_WIDTH)
  const initial = await pageRun(pageThemeGroup)
  if (initial === null) {
    check(scenario, 'grupo "Tema" aparece na tela de Conversas', false, 'não encontrado: app pode estar na tela de problema da CLI')
    return
  }
  check(scenario, 'três opções Claro, Escuro e Sistema, com Sistema marcado no início', JSON.stringify(initial.options.map((o) => o.text)) === '["Claro","Escuro","Sistema"]' && JSON.stringify(initial.options.map((o) => o.pressed)) === '["false","false","true"]', initial.options)

  const legacy = await pageRun(pageCompareLegacyThemeSwitch, STYLE_NAMES)
  const LAYOUT_MECHANISM_PROPS = ['overflow-x', 'min-width']
  const groupDiff = STYLE_NAMES.filter((name) => legacy.liveGroup[name] !== legacy.legacyGroup[name])
  const visualGroupDiff = groupDiff.filter((name) => !LAYOUT_MECHANISM_PROPS.includes(name))
  check(scenario, 'cápsula com a mesma aparência do markup original (tamanho, padding, gap, raio, fundo, sombra)', visualGroupDiff.length === 0, {
    diff: visualGroupDiff.map((name) => ({ name, live: legacy.liveGroup[name], legacy: legacy.legacyGroup[name] })),
  })
  observe(
    'ThemeSwitch: propriedades de layout que mudaram em relação ao markup original',
    groupDiff.filter((name) => LAYOUT_MECHANISM_PROPS.includes(name)).map((name) => `${name} ${legacy.legacyGroup[name]} → ${legacy.liveGroup[name]}`).join('; ') + ' (overflow-x auto faz o flex encolher a cápsula; é o mecanismo do item abaixo da janela mínima)',
  )
  const optionDiff = legacy.liveOptions.flatMap((option, index) =>
    STYLE_NAMES.filter((name) => option[name] !== legacy.legacyOptions[index][name]).map((name) => ({ index, name, live: option[name], legacy: legacy.legacyOptions[index][name] })),
  )
  check(scenario, 'opções com a mesma tipografia, cor, sombra e cursor do markup original', optionDiff.length === 0, { diff: optionDiff })

  const natural = initial.group.clientWidth
  for (const width of HEADER_WIDTHS) {
    await setViewport(width)
    const measured = await pageRun(pageThemeGroup)
    const inside = measured.options.every((o) => o.left >= measured.group.left - GEOMETRY_TOLERANCE_PX && o.right <= measured.group.right + GEOMETRY_TOLERANCE_PX)
    check(
      scenario,
      `largura ${width}px: cápsula não encolhe e as três opções ficam visíveis`,
      measured.group.clientWidth === natural && measured.group.scrollWidth <= measured.group.clientWidth + GEOMETRY_TOLERANCE_PX && inside,
      {
        groupWidth: measured.group.width,
        clientWidth: measured.group.clientWidth,
        scrollWidth: measured.group.scrollWidth,
        natural,
        overflowX: measured.group.overflowX,
        optionsVisible: measured.options.map((o) => ({ text: o.text, left: Math.round(o.left), right: Math.round(o.right), groupLeft: Math.round(measured.group.left), groupRight: Math.round(measured.group.right) })),
      },
    )
    await screenshotViewport(`header-${width}`, 140)
  }

  await setViewport(OBSERVED_NARROW_WIDTH)
  const narrow = await pageRun(pageThemeGroup)
  observe(`ThemeSwitch abaixo da janela mínima (${OBSERVED_NARROW_WIDTH}px)`, `cápsula ${narrow.group.width.toFixed(0)}px, scrollWidth ${narrow.group.scrollWidth}, clientWidth ${narrow.group.clientWidth}, opções visíveis: ${narrow.options.filter((o) => o.left >= narrow.group.left - 1 && o.right <= narrow.group.right + 1).map((o) => o.text).join(', ')}`)
  await screenshotViewport(`header-${OBSERVED_NARROW_WIDTH}`, 140)
  await setViewport(COMPONENT_WIDTH)

  const sequence = [
    { label: 'Claro', index: 0, theme: 'light' },
    { label: 'Escuro', index: 1, theme: 'dark' },
    { label: 'Sistema', index: 2, theme: null },
  ]
  for (const step of sequence) {
    const before = await pageRun(pageThemeGroup)
    await clickAt(before.options[step.index].left + before.options[step.index].width / 2, before.options[step.index].top + before.options[step.index].height / 2)
    const after = await pageRun(pageThemeGroup)
    const attribute = after.dataTheme
    check(
      scenario,
      `clique em ${step.label}: data-theme ${step.theme ?? 'removido'}, opção marcada e cápsula do mesmo tamanho`,
      attribute === step.theme &&
        after.options[step.index].pressed === 'true' &&
        after.options.filter((o) => o.pressed === 'true').length === 1 &&
        Math.round(after.group.width) === Math.round(before.group.width) &&
        Math.round(after.group.height) === Math.round(before.group.height),
      { dataTheme: attribute, pressed: after.options.map((o) => o.pressed), width: [before.group.width, after.group.width] },
    )
    if (step.theme !== null) {
      await screenshotViewport(`header-${step.theme}-${COMPONENT_WIDTH}`, 140)
    }
  }
}

async function runScenario(scenario, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, 'cenário roda até o fim', false, error.message)
    await pageRun(pageUnmount).catch(() => {})
  }
}

async function runTheme(theme) {
  await reloadApp()
  await setViewport(COMPONENT_WIDTH)
  await pageRun(pageSetTheme, theme)
  await runScenario(`UiSegmented [${theme}]`, () => scenarioSegmented(theme))
  await runScenario(`UiSegmented largura [${theme}]`, () => scenarioSegmentedLayout(theme))
  await runScenario(`UiSwitch [${theme}]`, () => scenarioSwitch(theme))
  await runScenario(`UiSelect [${theme}]`, () => scenarioSelect(theme))
  await runScenario(`UiProgress [${theme}]`, () => scenarioProgress(theme))
  await runScenario(`UiStat [${theme}]`, () => scenarioStat(theme))
  await runScenario(`UiTable [${theme}]`, () => scenarioTable(theme))
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  try {
    // :focus só casa com a página em foco do sistema; sem isso os testes de foco dependem da janela estar na frente.
    await send('Page.bringToFront')
    for (const theme of THEMES) {
      await runTheme(theme)
    }
    await runScenario('ThemeSwitch no cabeçalho de Conversas', scenarioHeader)
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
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
