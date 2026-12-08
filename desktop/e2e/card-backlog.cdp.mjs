import { spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const DEBUG_LIST_URL = `http://127.0.0.1:${process.env.CARD_CDP_PORT ?? '9337'}/json/list`
const APP_URL = process.env.CARD_APP_URL ?? 'http://localhost:4185/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-card-backlog'
const TYPE_FIXTURE_CONFIG = 'e2e/tsconfig.card-backlog.json'
const COMPONENT_URL = '/src/features/backlog/BacklogCard.vue'
const VIEWPORT_WIDTH = 1440
const VIEWPORT_HEIGHT = 900
const HOST_WIDTH = 1100
const THEMES = ['light', 'dark']
const DENSITIES = ['normal', 'compacta']
const SURFACE_RGB = { light: 'rgb(255, 255, 255)', dark: 'rgb(26, 26, 30)' }
const TEXT_RATIO = 4.5
const NON_TEXT_RATIO = 3
const SETTLE_MS = 250
const RESIZE_SETTLE_MS = 300
const RELOAD_SETTLE_MS = 800
const READY_TIMEOUT_MS = 15000
const READY_POLL_MS = 200
const COMPACT_BORDER_PX = '4px'
const NORMAL_BORDER_PX = '1px'
const TOKEN_NAMES = [
  'surface', 'surface-2', 'ink', 'muted', 'accent', 'ok', 'warn', 'danger', 'client',
  'feature-blue', 'feature-green', 'feature-orange', 'feature-purple',
]
const FEATURE_TOKEN = {
  'Pagamento via Pix': 'feature-blue',
  'Painel administrativo': 'feature-green',
  Checkout: 'feature-orange',
  'Cartão parcelado': 'feature-purple',
}
const TAG_ALL = ['bug', 'urgente', 'ui', 'backend', 'ideia', 'divida', 'cliente']
const TAG_ALL_LABELS = ['bug', 'urgente', 'interface', 'backend', 'ideia', 'dívida técnica', 'pedido de cliente']

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
const observations = []
const runtimeProblems = []
let send

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
}

function observe(scenario, name, value) {
  observations.push({ scenario, name, value })
}

// Cada cartão é um item com um critério (ou um controle negativo). Os keys são lidos pelas checagens abaixo.
const NORMAL_CARDS = [
  { key: 'vazio', item: { id: 'BKL-101', title: 'Item ainda não triado', type: 'task', state: 'vazio', description: 'Descrição do item vazio', plan: 'Plano oculto no vazio', tags: ['bug', 'ui'], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'proposto', item: { id: 'BKL-102', title: 'Item com proposta', type: 'task', state: 'proposto', plan: 'Plano da proposta', tags: [], who: 'Ember', origin: 'agente', by: 'Ember · ontem' } },
  { key: 'feature', item: { id: 'BKL-103', title: 'Item de feature filho', type: 'feature', state: 'gerando', parent: 'Pagamento via Pix', feature: 'Pagamento via Pix', tags: ['backend'], who: 'Ember', origin: 'agente', by: 'Ember · hoje' } },
  { key: 'progresso', item: { id: 'BKL-104', title: 'Item com micro-tarefas', type: 'task', state: 'gerando', children: { total: 5, done: 2 }, tags: [], who: 'Oracle', origin: 'agente', by: 'Oracle · hoje' } },
  { key: 'triagem', item: { id: 'BKL-105', title: 'Item em triagem', type: 'task', state: 'triagem', triageStep: 2, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'feito', item: { id: 'BKL-106', title: 'Item feito', type: 'task', state: 'vinculado', stage: 'done', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'revisao', item: { id: 'BKL-107', title: 'Item em revisão', type: 'task', state: 'proposto', stage: 'review', tags: [], who: 'Ember', origin: 'agente', by: 'Ember · hoje' } },
  { key: 'zero', item: { id: 'BKL-108', title: 'Item com zero micro-tarefas', type: 'task', state: 'gerando', children: { total: 0, done: 0 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'feito-zero', item: { id: 'BKL-109', title: 'Item feito sem micro-tarefas', type: 'task', state: 'vinculado', stage: 'done', children: { total: 0, done: 0 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'feito-divergente', item: { id: 'BKL-110', title: 'Item feito com 2 de 5', type: 'task', state: 'vinculado', stage: 'done', children: { total: 5, done: 2 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'etiquetas', item: { id: 'BKL-111', title: 'Item com todas as etiquetas', type: 'task', state: 'gerando', tags: TAG_ALL, who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'etiqueta-desconhecida', item: { id: 'BKL-112', title: 'Item com etiqueta desconhecida', type: 'task', state: 'gerando', tags: ['xyz'], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'acima-do-total', item: { id: 'BKL-113', title: 'Item com feitas acima do total', type: 'task', state: 'gerando', children: { total: 5, done: 7 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
].map((card) => ({ ...card, density: 'normal', width: 420 }))

const COMPACT_CARDS = [
  { key: 'compacta-pix', width: 280, item: { id: 'BKL-201', title: 'Item compacto Pix', type: 'feature', state: 'gerando', parent: 'Pagamento via Pix', feature: 'Pagamento via Pix', description: 'Descrição que não deve aparecer', children: { total: 4, done: 1 }, tags: ['bug', 'ideia'], who: 'Ember', origin: 'agente', by: 'Ember · hoje' } },
  { key: 'compacta-painel', width: 280, item: { id: 'BKL-202', title: 'Item compacto painel', type: 'task', state: 'gerando', feature: 'Painel administrativo', tags: ['backend'], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-checkout', width: 280, item: { id: 'BKL-203', title: 'Item compacto checkout', type: 'task', state: 'triagem', triageStep: 1, feature: 'Checkout', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-cartao', width: 280, item: { id: 'BKL-204', title: 'Item compacto cartão', type: 'task', state: 'proposto', feature: 'Cartão parcelado', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-outra', width: 280, item: { id: 'BKL-205', title: 'Item com feature fora das quatro', type: 'task', state: 'gerando', feature: 'Outra feature', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-sem-feature', width: 280, item: { id: 'BKL-206', title: 'Item sem feature', type: 'task', state: 'gerando', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-longo', width: 240, item: { id: 'BKL-207', title: 'Título longo que não cabe na coluna compacta do backlog e precisa ser cortado com reticências', type: 'task', state: 'gerando', feature: 'Checkout', children: { total: 3, done: 1 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-curto', width: 240, item: { id: 'BKL-208', title: 'Título curto', type: 'task', state: 'gerando', feature: 'Checkout', children: { total: 3, done: 1 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-zero', width: 280, item: { id: 'BKL-209', title: 'Compacto com zero micro-tarefas', type: 'task', state: 'gerando', feature: 'Checkout', children: { total: 0, done: 0 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-vazio', width: 280, item: { id: 'BKL-210', title: 'Compacto não triado', type: 'task', state: 'vazio', plan: 'Plano oculto', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-etiquetas', width: 280, item: { id: 'BKL-211', title: 'Compacto com etiquetas', type: 'task', state: 'gerando', tags: TAG_ALL, who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-feito', width: 280, item: { id: 'BKL-212', title: 'Compacto feito', type: 'task', state: 'vinculado', stage: 'done', tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-feito-zero', width: 280, item: { id: 'BKL-213', title: 'Compacto feito sem micro-tarefas', type: 'task', state: 'vinculado', stage: 'done', children: { total: 0, done: 0 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
  { key: 'compacta-acima', width: 280, item: { id: 'BKL-214', title: 'Compacto com feitas acima do total', type: 'task', state: 'gerando', feature: 'Checkout', children: { total: 5, done: 7 }, tags: [], who: 'voce', origin: 'usuario', by: 'Kayke · hoje' } },
].map((card) => ({ ...card, density: 'compacta' }))

const CARDS_BY_DENSITY = { normal: NORMAL_CARDS, compacta: COMPACT_CARDS }

function runTypeFixture() {
  const run = spawnSync(process.execPath, ['node_modules/typescript/bin/tsc', '-p', TYPE_FIXTURE_CONFIG], { encoding: 'utf8' })
  const output = `${run.stdout ?? ''}${run.stderr ?? ''}`.trim()
  check('Tipos (fixture)', 'tsc aceita o item válido e a etiqueta livre (texto) e rejeita estado fora do contrato (@ts-expect-error usado)', run.status === 0, output.split('\n').slice(0, 10).join('\n'))
}

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page')
  if (!target) {
    throw new Error('nenhuma página no CDP (suba o Edge com --remote-debugging-port)')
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
    if (message.method === 'Runtime.exceptionThrown') {
      runtimeProblems.push(`exceção: ${message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text}`)
      return
    }
    if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
      runtimeProblems.push(`console.error: ${message.params.args.map((arg) => arg.value ?? arg.description).join(' ')}`)
      return
    }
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

// Cada função de página é serializada e roda dentro do navegador: não pode usar constantes do Node.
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

function centerOf(rect) {
  return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 }
}

async function screenshot(name) {
  const bounds = await pageRun(() => {
    const rect = window.__e2e.host.getBoundingClientRect()
    return { right: rect.right, bottom: rect.bottom }
  })
  const clip = { x: 0, y: 0, width: Math.ceil(bounds.right) + 24, height: Math.ceil(bounds.bottom) + 24, scale: 1 }
  const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function setViewport() {
  await send('Emulation.setDeviceMetricsOverride', { width: VIEWPORT_WIDTH, height: VIEWPORT_HEIGHT, deviceScaleFactor: 1, mobile: false })
  await wait(RESIZE_SETTLE_MS)
}

async function reloadApp() {
  await send('Page.navigate', { url: APP_URL })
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

// Monta os cartões num único app Vue, com a mesma instância de Vue do app (o Vite versiona /vue.js com ?v=...).
async function pageMount(cards, hostWidth, componentUrl) {
  const vueUrl = performance.getEntriesByType('resource').map((entry) => entry.name).find((name) => name.includes('/node_modules/.vite/deps/vue.js'))
  const vue = await import(vueUrl)
  const { default: BacklogCard } = await import(componentUrl)
  const events = []
  // O pai passa estado, coluna e a linha do plano (BacklogPage); o roteiro faz o mesmo a partir do item.
  const stageColumns = { done: 'Done', review: 'In review', ready: 'Ready', 'in-progress': 'In progress' }
  const host = document.createElement('div')
  host.style.cssText = `position:fixed;left:24px;top:24px;z-index:9999;width:${hostWidth}px;padding:16px;background:var(--color-bg);color:var(--color-ink)`
  document.body.append(host)
  const app = vue.createApp({
    render: () =>
      vue.h(
        'div',
        { style: 'display:flex;flex-wrap:wrap;gap:16px;align-items:flex-start' },
        cards.map((card, index) =>
          vue.h('div', { style: `width:${card.width}px` }, [
            vue.h(BacklogCard, {
              item: card.item,
              state: card.item.state,
              column: card.column ?? stageColumns[card.item.stage] ?? 'Backlog',
              planLine: card.item.state === 'vazio' ? undefined : card.item.plan,
              density: card.density,
              onOpen: () => events.push({ index, type: 'open' }),
              onAction: (action) => events.push({ index, type: 'action', value: action }),
            }),
          ]),
        ),
      ),
  })
  app.mount(host)
  window.__e2e = { app, host, events }
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  return cards.length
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

function pageEvents() {
  return window.__e2e.events.map((event) => ({ ...event }))
}

function pageClearEvents() {
  window.__e2e.events.length = 0
}

// Tudo que depende de cor é medido aqui, no navegador: cores com transparência (color-mix) são compostas num canvas
// sobre a superfície do cartão, então o contraste usa a cor que o olho vê, não o valor declarado.
function pageInspect(index, tokenNames) {
  const { host } = window.__e2e
  const article = host.querySelectorAll('article')[index]
  const rectOf = (el) => {
    const rect = el.getBoundingClientRect()
    return { left: rect.left, top: rect.top, width: rect.width, height: rect.height, bottom: rect.bottom }
  }
  const textOf = (el) => el.textContent.replace(/\s+/g, ' ').trim()
  const tokens = {}
  for (const name of tokenNames) {
    const probe = document.createElement('span')
    probe.style.backgroundColor = `var(--color-${name})`
    host.append(probe)
    tokens[name] = getComputedStyle(probe).backgroundColor
    probe.remove()
  }
  const canvas = document.createElement('canvas')
  canvas.width = 1
  canvas.height = 1
  const ctx = canvas.getContext('2d', { willReadFrequently: true })
  const composite = (colors) => {
    ctx.clearRect(0, 0, 1, 1)
    for (const color of colors) {
      ctx.fillStyle = color
      ctx.fillRect(0, 0, 1, 1)
    }
    const [red, green, blue] = ctx.getImageData(0, 0, 1, 1).data
    return [red, green, blue]
  }
  const luminance = ([red, green, blue]) => {
    const linear = (channel) => {
      const value = channel / 255
      return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
    }
    return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
  }
  const ratio = (first, second) => {
    const [lighter, darker] = [luminance(first), luminance(second)].sort((a, b) => b - a)
    return (lighter + 0.05) / (darker + 0.05)
  }
  // Camadas de fundo do cartão até o elemento, na ordem de pintura (o cartão primeiro).
  const layersOf = (el) => {
    const path = []
    for (let node = el; node && node !== article.parentElement; node = node.parentElement) {
      path.unshift(node)
    }
    return path.map((node) => getComputedStyle(node).backgroundColor)
  }
  const surfaceColors = layersOf(article)
  const surface = composite(surfaceColors)
  const headerEl = article.firstElementChild
  const selos = [...headerEl.children].slice(1)
  const kindOf = (el) => {
    if (el.closest('ul')) return 'etiqueta'
    if (selos.some((selo) => selo.contains(el))) return 'selo'
    return 'outro'
  }
  const textAudit = [...article.querySelectorAll('*')]
    .filter((el) => [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim()))
    .map((el) => {
      const layers = layersOf(el)
      const background = composite(layers)
      const foreground = composite([...layers, getComputedStyle(el).color])
      return { text: textOf(el).slice(0, 40), ratio: Math.round(ratio(foreground, background) * 100) / 100, kind: kindOf(el) }
    })
  const pillOf = (el) => {
    const style = getComputedStyle(el)
    return { text: textOf(el), color: style.color, background: style.backgroundColor, title: el.title }
  }
  const header = [...headerEl.children].map((el) => {
    const rect = rectOf(el)
    return { text: textOf(el), top: rect.top, center: rect.top + rect.height / 2 }
  })
  // O chip do estado fica no rodapé (normal) ou ao lado dos pontos de etiqueta, no cabeçalho (compacta).
  const chipEl = article.querySelector('footer span.h-6.rounded-chip') ?? headerEl.querySelector(':scope > div > span.h-6')
  const titleEl = article.querySelector('h3')
  const titleStyle = getComputedStyle(titleEl)
  const paragraphs = [...article.querySelectorAll('p')].map((el) => ({
    text: textOf(el),
    rect: rectOf(el),
    plan: el.classList.contains('whitespace-pre-wrap'),
    spans: [...el.querySelectorAll('span')].map((span) => textOf(span)),
  }))
  const segments = [...article.querySelectorAll('span.h-1\\.5')]
  const trackWidth = segments.length ? rectOf(segments[0].parentElement).width : 0
  const footerEl = article.querySelector('footer')
  const articleStyle = getComputedStyle(article)
  const tokenSurfaceRatio = (color) => Math.round(ratio(composite([...surfaceColors, color]), surface) * 100) / 100
  return {
    tokens,
    surface,
    article: {
      rect: rectOf(article),
      background: articleStyle.backgroundColor,
      borderLeftWidth: articleStyle.borderLeftWidth,
      borderLeftColor: articleStyle.borderLeftColor,
      text: textOf(article),
    },
    header,
    chip: pillOf(chipEl),
    title: {
      text: textOf(titleEl),
      rect: rectOf(titleEl),
      overflow: titleStyle.overflow,
      textOverflow: titleStyle.textOverflow,
      whiteSpace: titleStyle.whiteSpace,
      scrollWidth: titleEl.scrollWidth,
      clientWidth: titleEl.clientWidth,
    },
    paragraphs,
    tags: [...article.querySelectorAll('ul li')].filter((el) => textOf(el)).map(pillOf),
    listItems: [...article.querySelectorAll('ul li')].map((el) => ({ text: textOf(el), background: getComputedStyle(el).backgroundColor })),
    dots: [...article.querySelectorAll('ul li')].filter((el) => !textOf(el)).map((el) => ({ title: el.title, background: getComputedStyle(el).backgroundColor, ratioVsSurface: tokenSurfaceRatio(getComputedStyle(el).backgroundColor) })),
    segments: segments.map((el) => ({ width: rectOf(el).width, background: getComputedStyle(el).backgroundColor })),
    trackWidth,
    barRatios: segments.length
      ? {
          fillVsSurface: tokenSurfaceRatio(getComputedStyle(segments[0]).backgroundColor),
          fillVsTrack: Math.round(ratio(composite([...surfaceColors, getComputedStyle(segments[0]).backgroundColor]), composite([...surfaceColors, getComputedStyle(segments[segments.length - 1]).backgroundColor])) * 100) / 100,
        }
      : null,
    buttons: [...article.querySelectorAll('button')].map((el) => ({ text: textOf(el), rect: rectOf(el) })),
    footer: footerEl ? { text: textOf(footerEl), author: textOf(footerEl.firstElementChild) } : null,
    textAudit,
  }
}

function pageButtonRect(index, text) {
  const article = window.__e2e.host.querySelectorAll('article')[index]
  const button = [...article.querySelectorAll('button')].find((el) => el.textContent.trim() === text)
  const rect = button.getBoundingClientRect()
  return { left: rect.left, top: rect.top, width: rect.width, height: rect.height }
}

function pageTitleRect(index) {
  const rect = window.__e2e.host.querySelectorAll('h3')[index].getBoundingClientRect()
  return { left: rect.left, top: rect.top, width: rect.width, height: rect.height }
}

const unmount = () => pageRun(pageUnmount)

// Decisão do Maestro: contraste de selo claro e de etiqueta escura é pendência de design (Etapa 2), não critério.
function isPendenciaDeDesign(theme, entry) {
  return (theme === 'light' && entry.kind === 'selo') || (theme === 'dark' && entry.kind === 'etiqueta')
}

function checkTextContrast(scenario, inspection, theme) {
  const below = inspection.textAudit.filter((entry) => entry.ratio < TEXT_RATIO)
  const pendentes = below.filter((entry) => isPendenciaDeDesign(theme, entry))
  const failing = below.filter((entry) => !isPendenciaDeDesign(theme, entry))
  const minimum = Math.min(...inspection.textAudit.map((entry) => entry.ratio))
  check(scenario, `textos com contraste ≥ ${TEXT_RATIO}:1 (mínimo ${minimum})`, failing.length === 0, failing.slice(0, 8))
  if (pendentes.length > 0) {
    observe(scenario, `pendência de design (Etapa 2, não é critério): contraste abaixo de ${TEXT_RATIO}:1`, pendentes)
  }
}

function checkBars(scenario, inspection) {
  if (inspection.barRatios === null) {
    return
  }
  const { fillVsSurface, fillVsTrack } = inspection.barRatios
  check(scenario, `barra: preenchido contra o cartão ≥ ${NON_TEXT_RATIO}:1 (${fillVsSurface})`, fillVsSurface >= NON_TEXT_RATIO, { fillVsSurface })
  if (inspection.segments.some((segment) => segment.background !== inspection.segments[0].background)) {
    check(scenario, `barra: preenchido contra o trilho ≥ ${NON_TEXT_RATIO}:1 (${fillVsTrack})`, fillVsTrack >= NON_TEXT_RATIO, { fillVsTrack })
  }
}

function checkNormalCards(scenario, cards) {
  const get = (key) => cards[key]
  const v = get('vazio')
  check(scenario, "C1 vazio: chip 'não triado'", v.chip.text === 'não triado', v.chip.text)
  check(scenario, "C1 vazio: ação 'Triar' e o ícone de elo ('Vincular plano', sem texto: o título é o rótulo), nenhum outro botão", JSON.stringify(v.buttons.map((b) => b.text)) === '["Triar",""]' && v.buttons.length === 2, v.buttons.map((b) => b.text))
  check(scenario, 'C1 vazio: sem texto do plano', !v.paragraphs.some((p) => p.plan), v.paragraphs.map((p) => p.text))
  check(scenario, 'C7 controle (normal): descrição aparece', v.paragraphs.some((p) => p.text === 'Descrição do item vazio'))
  check(scenario, 'C7 controle (normal): borda esquerda de 1px', v.article.borderLeftWidth === NORMAL_BORDER_PX, v.article.borderLeftWidth)

  const p = get('proposto')
  check(scenario, 'C1 controle: plano aparece quando não é vazio', p.paragraphs.some((x) => x.plan && x.text === 'Plano da proposta'), p.paragraphs.map((x) => x.text))
  check(scenario, "controle: chip 'proposta' e ação 'Revisar'", p.chip.text === 'proposta' && JSON.stringify(p.buttons.map((b) => b.text)) === '["Revisar"]', { chip: p.chip.text, buttons: p.buttons.map((b) => b.text) })
  check(scenario, "controle C2/C3: task sem selo 'feature' e sem '↳'", !p.header.some((h) => h.text === 'feature') && !p.paragraphs.some((x) => x.text.startsWith('↳')))

  const f = get('feature')
  const badge = f.header.find((h) => h.text === 'feature')
  check(scenario, "C2 feature: selo 'feature' na mesma linha do id (centros verticais iguais)", f.header[0].text === 'BKL-103' && badge !== undefined && Math.abs(badge.center - f.header[0].center) < 1, { header: f.header })
  const parent = f.paragraphs.find((x) => x.text === '↳ Pagamento via Pix')
  check(scenario, "C3 pai: '↳ Pagamento via Pix' acima do título", parent !== undefined && parent.rect.bottom <= f.title.rect.top + 0.5, { parent: parent?.rect, title: f.title.rect })

  const pr = get('progresso')
  const progressText = pr.paragraphs.find((x) => x.text.includes('micro-tarefas'))
  check(scenario, "C4 progresso: '5 micro-tarefas · 2 feitas' e '40%'", JSON.stringify(progressText?.spans) === '["5 micro-tarefas · 2 feitas","40%"]', progressText?.spans)
  check(scenario, 'C4 progresso: 5 segmentos, 2 em verde (ok) e 3 vazios', pr.segments.length === 5 && pr.segments.slice(0, 2).every((s) => s.background === pr.tokens.ok) && pr.segments.slice(2).every((s) => s.background === pr.tokens['surface-2']), pr.segments.map((s) => s.background))

  const tr = get('triagem')
  check(scenario, 'C5 triagem (passo 2): 3 barras, 2 preenchidas e 1 vazia', tr.segments.length === 3 && tr.segments.slice(0, 2).every((s) => s.background === tr.tokens.accent) && tr.segments[2].background === tr.tokens['surface-2'], tr.segments.map((s) => s.background))

  const fe = get('feito')
  check(scenario, "C6 feito: chip 'feito' e barra de 100% (um segmento cheio)", fe.chip.text === 'feito' && fe.segments.length === 1 && Math.abs(fe.segments[0].width - fe.trackWidth) < 0.5 && fe.segments[0].background === fe.tokens.ok, { chip: fe.chip.text, width: fe.segments[0]?.width, track: fe.trackWidth })

  const rv = get('revisao')
  check(scenario, "revisão (coluna In review): sem ação no cartão (a ação só existe em Backlog)", rv.buttons.length === 0, rv.buttons.map((b) => b.text))

  const z = get('zero')
  check(scenario, 'divisão por zero: 0 micro-tarefas, 0%, sem segmentos e sem NaN', JSON.stringify(z.paragraphs.find((x) => x.text.includes('micro-tarefas'))?.spans) === '["0 micro-tarefas · 0 feitas","0%"]' && z.segments.length === 0 && !z.article.text.includes('NaN'), z.article.text)

  const fz = get('feito-zero')
  check(scenario, 'barra de done com children 0/0: um segmento cheio em verde (100%) e sem texto de micro-tarefas', fz.segments.length === 1 && Math.abs(fz.segments[0].width - fz.trackWidth) < 0.5 && fz.segments[0].background === fz.tokens.ok && !fz.paragraphs.some((p) => p.text.includes('micro-tarefas')), { segmentos: fz.segments.length, width: fz.segments[0]?.width, track: fz.trackWidth, paragrafos: fz.paragraphs.map((p) => p.text) })

  const fd = get('feito-divergente')
  const divergentSpans = fd.paragraphs.find((x) => x.text.includes('micro-tarefas'))?.spans ?? []
  const [, divergentTotal, divergentDone] = (divergentSpans[0] ?? '').match(/(\d+) micro-tarefas · (\d+) feitas/) ?? []
  check(scenario, 'feito com children 5/2: feitas não passa do total', Number(divergentDone) <= Number(divergentTotal), divergentSpans)
  observe(scenario, "feito com children 5/2: texto mostrado (Passo 2 diz 'N feitas' com done; a nota não fixa o caso)", { spans: divergentSpans, segmentos: fd.segments.length })

  const acima = get('acima-do-total')
  check(scenario, "feitas acima do total (5/7): '5 micro-tarefas · 5 feitas', '100%' e 5 segmentos todos em verde", JSON.stringify(acima.paragraphs.find((x) => x.text.includes('micro-tarefas'))?.spans) === '["5 micro-tarefas · 5 feitas","100%"]' && acima.segments.length === 5 && acima.segments.every((s) => s.background === acima.tokens.ok), { spans: acima.paragraphs.find((x) => x.text.includes('micro-tarefas'))?.spans, segments: acima.segments.map((s) => s.background) })

  const et = get('etiquetas')
  check(scenario, 'etiquetas: 7 pílulas com rótulos do contrato na ordem', JSON.stringify(et.tags.map((t) => t.text)) === JSON.stringify(TAG_ALL_LABELS), et.tags.map((t) => t.text))

  const ed = get('etiqueta-desconhecida')
  check(scenario, 'etiqueta desconhecida em runtime: cartão renderiza título e chip sem exceção', ed.title.text === 'Item com etiqueta desconhecida' && ed.chip.text === 'escrevendo', { title: ed.title.text, chip: ed.chip.text })
  observe(scenario, 'etiqueta desconhecida (xyz): itens da lista de etiquetas (texto e cor de fundo)', ed.listItems)
}

function checkCompactCards(scenario, cards) {
  const get = (key) => cards[key]
  const pix = get('compacta-pix')
  check(scenario, 'C7 compacta: borda esquerda de 4px na cor da feature (Pix = feature-blue)', pix.article.borderLeftWidth === COMPACT_BORDER_PX && pix.article.borderLeftColor === pix.tokens['feature-blue'], { width: pix.article.borderLeftWidth, color: pix.article.borderLeftColor, expected: pix.tokens['feature-blue'] })
  check(scenario, 'C7 compacta: sem descrição', !pix.paragraphs.some((p) => p.text === 'Descrição que não deve aparecer'), pix.paragraphs.map((p) => p.text))

  const featureCases = [
    ['compacta-painel', 'feature-green'],
    ['compacta-checkout', 'feature-orange'],
    ['compacta-cartao', 'feature-purple'],
    ['compacta-outra', 'accent'],
    ['compacta-sem-feature', 'accent'],
  ]
  for (const [key, token] of featureCases) {
    const card = get(key)
    check(scenario, `C7 compacta: borda na cor da feature (${key} → ${token})`, card.article.borderLeftWidth === COMPACT_BORDER_PX && card.article.borderLeftColor === card.tokens[token], { width: card.article.borderLeftWidth, color: card.article.borderLeftColor, expected: card.tokens[token] })
  }

  const longo = get('compacta-longo')
  const curto = get('compacta-curto')
  check(scenario, 'título longo na compacta: corta com reticências (nowrap + ellipsis, overflow)', longo.title.overflow === 'hidden' && longo.title.textOverflow === 'ellipsis' && longo.title.whiteSpace === 'nowrap' && longo.title.scrollWidth > longo.title.clientWidth, { overflow: longo.title.overflow, textOverflow: longo.title.textOverflow, whiteSpace: longo.title.whiteSpace, scroll: longo.title.scrollWidth, client: longo.title.clientWidth })
  check(scenario, 'título longo não altera a altura do cartão compacto', Math.abs(longo.article.rect.height - curto.article.rect.height) < 0.5, { longo: longo.article.rect.height, curto: curto.article.rect.height })

  const zero = get('compacta-zero')
  check(scenario, 'divisão por zero (compacta): 0 micro-tarefas, sem NaN e sem segmentos', zero.paragraphs.some((p) => JSON.stringify(p.spans) === '["0 micro-tarefas · 0 feitas","0%"]') && zero.segments.length === 0 && !zero.article.text.includes('NaN'), zero.article.text)

  const vazio = get('compacta-vazio')
  check(scenario, "C1 compacta: chip 'não triado', sem plano e sem ação", vazio.chip.text === 'não triado' && vazio.buttons.length === 0 && !vazio.paragraphs.some((p) => p.plan), { chip: vazio.chip.text, buttons: vazio.buttons.length })

  const et = get('compacta-etiquetas')
  check(scenario, 'compacta: 7 pontos de etiqueta com o título de cada uma', et.dots.map((d) => d.title).join('|') === TAG_ALL_LABELS.join('|'), et.dots.map((d) => d.title))
  observe(scenario, 'pontos de etiqueta: contraste contra o cartão (não é critério; só informação)', et.dots.map((d) => ({ title: d.title, ratio: d.ratioVsSurface })))

  const tr = get('compacta-checkout')
  check(scenario, 'compacta triagem (passo 1): 3 barras com 1 preenchida', tr.segments.length === 3 && tr.segments[0].background === tr.tokens.accent && tr.segments[1].background === tr.tokens['surface-2'], tr.segments.map((s) => s.background))

  const fe = get('compacta-feito')
  check(scenario, "compacta feito: chip 'feito' e barra de 100%", fe.chip.text === 'feito' && fe.segments.length === 1 && Math.abs(fe.segments[0].width - fe.trackWidth) < 0.5, { chip: fe.chip.text })

  const fz = get('compacta-feito-zero')
  check(scenario, 'barra de done com children 0/0 (compacta): um segmento cheio em verde (100%)', fz.segments.length === 1 && Math.abs(fz.segments[0].width - fz.trackWidth) < 0.5 && fz.segments[0].background === fz.tokens.ok, { segmentos: fz.segments.length, width: fz.segments[0]?.width, track: fz.trackWidth })

  const acima = get('compacta-acima')
  check(scenario, "feitas acima do total na compacta (5/7): '5 micro-tarefas · 5 feitas' e 5 segmentos", JSON.stringify(acima.paragraphs.find((p) => p.text.includes('micro-tarefas'))?.spans) === '["5 micro-tarefas · 5 feitas","100%"]' && acima.segments.length === 5, acima.paragraphs.find((p) => p.text.includes('micro-tarefas'))?.spans)
}

async function scenarioSet(theme, density) {
  const scenario = `Cartão [${theme}] [${density}]`
  const cards = CARDS_BY_DENSITY[density]
  await pageRun(pageSetTheme, theme)
  await pageRun(pageMount, cards, HOST_WIDTH, COMPONENT_URL)
  const inspections = {}
  for (const [index, card] of cards.entries()) {
    inspections[card.key] = await pageRun(pageInspect, index, TOKEN_NAMES)
  }
  const expectedSurface = SURFACE_RGB[theme]
  const surfaceOk = Object.values(inspections).every((i) => i.article.background === expectedSurface)
  check(scenario, `tema ${theme} aplicado: fundo do cartão é ${expectedSurface}`, surfaceOk, Object.values(inspections)[0].article.background)
  for (const card of cards) {
    const inspection = inspections[card.key]
    const cardScenario = `${scenario} · ${card.key}`
    check(cardScenario, 'nenhum texto com undefined ou NaN', !/undefined|NaN/.test(inspection.article.text), inspection.article.text)
    checkTextContrast(cardScenario, inspection, theme)
    checkBars(cardScenario, inspection)
  }
  if (density === 'normal') {
    checkNormalCards(scenario, inspections)
  } else {
    checkCompactCards(scenario, inspections)
  }
  await screenshot(`${theme}-${density}`)
  if (theme === 'light' && density === 'normal') {
    await scenarioActions(scenario)
  }
  await unmount()
}

async function clickButton(index, text) {
  const rect = await pageRun(pageButtonRect, index, text)
  await clickAt(centerOf(rect).x, centerOf(rect).y)
}

async function scenarioActions(scenario) {
  const cardIndex = (key) => NORMAL_CARDS.findIndex((card) => card.key === key)
  const actionScenario = `${scenario} · ações`
  const eventsAfter = async (step) => {
    await pageRun(pageClearEvents)
    await step()
    return pageRun(pageEvents)
  }
  const triar = await eventsAfter(() => clickButton(cardIndex('vazio'), 'Triar'))
  check(actionScenario, "clique em 'Triar': emite action 'triar' uma vez e não abre o cartão", JSON.stringify(triar) === JSON.stringify([{ index: cardIndex('vazio'), type: 'action', value: 'triar' }]), triar)
  const abrir = await eventsAfter(async () => {
    const rect = await pageRun(pageTitleRect, cardIndex('vazio'))
    await clickAt(centerOf(rect).x, centerOf(rect).y)
  })
  check(actionScenario, 'clique no título: emite open uma vez e nenhuma action', JSON.stringify(abrir) === JSON.stringify([{ index: cardIndex('vazio'), type: 'open' }]), abrir)
  const revisar = await eventsAfter(() => clickButton(cardIndex('proposto'), 'Revisar'))
  check(actionScenario, "clique em 'Revisar': emite action 'revisar' e não abre", JSON.stringify(revisar) === JSON.stringify([{ index: cardIndex('proposto'), type: 'action', value: 'revisar' }]), revisar)
}

async function runScenario(scenario, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, 'cenário roda até o fim', false, error.message)
    await pageRun(pageUnmount).catch(() => {})
  }
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  runTypeFixture()
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Runtime.enable')
    await send('Page.enable')
    await send('Page.bringToFront')
    await reloadApp()
    await setViewport()
    for (const theme of THEMES) {
      for (const density of DENSITIES) {
        await runScenario(`Cartão [${theme}] [${density}]`, () => scenarioSet(theme, density))
      }
    }
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    socket.close()
  }
  check('Console', 'sem exceções nem console.error durante o roteiro', runtimeProblems.length === 0, runtimeProblems)
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify({ checks: results, observacoes: observations }, null, 2))
  const failed = results.filter((r) => !r.passed)
  console.log(`${results.length - failed.length} de ${results.length} checks passaram`)
  for (const r of failed) {
    console.log(`FALHOU [${r.scenario}] ${r.name}`)
    console.log(JSON.stringify(r.detail).slice(0, 600))
  }
  for (const o of observations) {
    console.log(`OBS [${o.scenario}] ${o.name}: ${JSON.stringify(o.value).slice(0, 300)}`)
  }
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
