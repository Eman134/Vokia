import { readFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const APP_DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const PROTOTYPE_DEBUG_LIST_URL = 'http://127.0.0.1:9333/json/list'
const PROTOTYPE_PARAM = '--prototipo='
const OUT_DIR = process.argv.find((arg) => !arg.startsWith('--') && arg !== process.argv[0] && arg !== process.argv[1]) ?? 'e2e/evidencias-trilho'
const PROTOTYPE_FILE = process.argv.find((arg) => arg.startsWith(PROTOTYPE_PARAM))?.slice(PROTOTYPE_PARAM.length)
const COLLAPSED_WIDTH = 88
const EXPANDED_WIDTH = 232
const ITEM_COLLAPSED_PX = 38
const ITEM_EXPANDED_HEIGHT_PX = 38 // D-L (7D): o item expandido usa a mesma altura do recolhido
const LOGO_PX = 40
const LOGO_RADIUS = '12px'
const CARD_RADIUS = '14px'
const CARD_PADDING = '5px'
const CARD_GAP = '2px'
const ICON_PX = 17
const PROJECT_ICON_PX = 16
const PAGE_STROKE = '1.4px'
const PROJECT_NAME = 'loja-online'
const LABEL_FONT = '13px'
const ON_BG = 'rgb(238, 237, 251)'
const ON_COLOR = 'rgb(91, 87, 209)'
const OFF_COLOR = 'rgb(107, 107, 118)'
const TOGGLE_COLOR = 'rgb(28, 28, 33)'
const TOGGLE_BORDER = 'none' // D-M (7D): toggle sem borda
const TOGGLE_DARK_COLOR = 'rgb(236, 236, 240)'
const TOGGLE_DARK_BORDER = 'none' // D-M (7D): toggle sem borda
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const WORKSPACE_LABELS = ['Projetos', 'Agentes e camadas', 'Estatísticas', 'Skills']
const TOOL_LABELS = ['Mapa do time', 'Backlog e planos', 'Conversas', 'Plano', 'Artefatos', 'Diff e revisão', 'Memória e grafo']
const TOGGLE_COLLAPSED_LABEL = 'Expandir menu'
const TOGGLE_EXPANDED_LABEL = 'Recolher menu'
const USAGE_ITEM_PREFIX = 'Uso dos planos'
const ACCEPTED_LINK_LABEL = 'trocar de projeto'
const VIEWPORTS = [
  { width: 1200, height: 780 },
  { width: 1440, height: 900 },
  { width: 1920, height: 1080 },
]
const CRITERION_HIT_REGION = { left: 220, right: 232, top: 720, bottom: 760 }
const SETTLE_MS = 400
const PROTOTYPE_SETTLE_MS = 6000
const PIXEL_TOLERANCE = 8

const LIGHT_THEME_JS = "document.documentElement.dataset.theme = 'light'"
const results = []
let send

function check(name, expected, actual) {
  const passed = JSON.stringify(expected) === JSON.stringify(actual)
  results.push({ name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | esperado ${JSON.stringify(expected)} | obtido ${JSON.stringify(actual)}`)
}


function measureRail() {
  const workspace = document.querySelector('nav[aria-label="Workspace"]')
  const root = workspace.parentElement
  const box = (el) => el.getBoundingClientRect()
  const cs = (el) => getComputedStyle(el)
  const ownText = (el) => [...el.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent.trim()).join(' ').trim()
  const navs = [...root.querySelectorAll(':scope > nav')].map((nav) => ({
    label: nav.getAttribute('aria-label'),
    radius: cs(nav).borderTopLeftRadius,
    padding: cs(nav).paddingTop,
    gap: cs(nav).rowGap,
  }))
  const links = [...root.querySelectorAll('a, button')].map((el) => {
    const icon = el.querySelector('svg')
    const shape = el.querySelector('path, circle')
    const label = [...el.querySelectorAll('span, b')].find((node) => ownText(node) !== '')
    const rect = box(el)
    const rootRect = box(root)
    return {
      tag: el.tagName,
      label: el.getAttribute('aria-label'),
      title: el.getAttribute('title'),
      href: el.getAttribute('href'),
      current: el.getAttribute('aria-current'),
      expandedState: el.getAttribute('aria-expanded'),
      width: rect.width,
      height: rect.height,
      top: rect.top - rootRect.top,
      left: rect.left - rootRect.left,
      right: rect.right - rootRect.left,
      labelBox: null,
      bottom: rect.bottom - rootRect.top,
      color: cs(el).color,
      border: cs(el).borderTopWidth === '0px' ? 'none' : `${cs(el).borderTopWidth} ${cs(el).borderTopStyle} ${cs(el).borderTopColor}`,
      background: cs(el).backgroundColor,
      radius: cs(el).borderTopLeftRadius,
      iconWidth: icon ? box(icon).width : null,
      iconHeight: icon ? box(icon).height : null,
      strokeWidth: shape ? cs(shape).strokeWidth : null,
      fill: shape ? cs(shape).fill : null,
      shapeStroke: shape ? cs(shape).stroke : null,
      paths: [...el.querySelectorAll('path')].map((path) => path.getAttribute('d')),
      labelText: label ? ownText(label) : null,
      labelColor: label ? cs(label).color : null,
      labelFontSize: label ? cs(label).fontSize : null,
      labelBox: label ? { left: box(label).left - rootRect.left, right: box(label).right - rootRect.left, top: box(label).top - rootRect.top, bottom: box(label).bottom - rootRect.top } : null,
    }
  })
  const logo = links.find((link) => link.label === 'Vokia, início' || link.title === 'Vokia')
  const rootRect = box(root)
  return {
    rootWidth: rootRect.width,
    rootTop: rootRect.top + window.scrollY,
    rootLeft: rootRect.left + window.scrollX,
    rootHeight: rootRect.height,
    navs,
    links,
    logo: logo ? { width: logo.width, height: logo.height, radius: logo.radius } : null,
  }
}

function measureBar(rootSelector) {
  const form = document.querySelector('form[role], form')
  const rect = form.getBoundingClientRect()
  const root = document.querySelector('nav[aria-label="Workspace"]').parentElement
  return {
    form: { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom, width: rect.width, height: rect.height },
    rootRight: root.getBoundingClientRect().right,
    innerWidth,
    innerHeight,
  }
}

function sampleRailHits(region) {
  const root = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const hits = []
  for (let x = region.left; x < region.right; x += 1) {
    for (let y = region.top; y <= region.bottom; y += 10) {
      const el = document.elementFromPoint(x, y)
      hits.push({ x, y, inRail: el !== null && root.contains(el), tag: el?.tagName ?? null })
    }
  }
  return hits
}

async function connect(listUrl, urlMatches) {
  const targets = await (await fetch(listUrl)).json()
  const target = targets.find((item) => item.type === 'page' && urlMatches(item.url))
  if (!target) {
    throw new Error(`página não encontrada no CDP (${listUrl})`)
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

async function clickSelector(selector) {
  const point = await evaluate(`(() => {
    const element = document.querySelector('nav[aria-label="Workspace"]').parentElement.querySelector(${JSON.stringify(selector)})
    if (!element) return null
    element.scrollIntoView({ block: 'center' })
    const box = element.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)
  if (point === null) {
    throw new Error(`elemento não encontrado: ${selector}`)
  }
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
}

async function screenshotRail(name, metrics) {
  const { data } = await send('Page.captureScreenshot', {
    format: 'png',
    clip: { x: metrics.rootLeft, y: metrics.rootTop, width: metrics.rootWidth, height: metrics.rootHeight, scale: 1 },
    captureBeyondViewport: true,
  })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function measureBoth(prefix) {
  await evaluate(LIGHT_THEME_JS)
  const collapsed = await evaluate(`(${measureRail})()`)
  await screenshotRail(`${prefix}-recolhido`, collapsed)
  await clickSelector(`button[aria-label="${TOGGLE_COLLAPSED_LABEL}"]`)
  await wait(SETTLE_MS)
  const expanded = await evaluate(`(${measureRail})()`)
  await screenshotRail(`${prefix}-expandido`, expanded)
  await clickSelector(`button[aria-label="${TOGGLE_EXPANDED_LABEL}"]`)
  await wait(SETTLE_MS)
  return { collapsed, expanded }
}

function appChecks(metrics) {
  const { collapsed, expanded } = metrics
  const navLabels = collapsed.navs.map((nav) => nav.label)
  check('1. navs: Workspace e Projeto loja-online, sem Projetos', ['Workspace', 'Projeto loja-online'], navLabels)
  const workspaceLabels = collapsed.links.filter((link) => WORKSPACE_LABELS.includes(link.title)).map((link) => link.title)
  check('1. Workspace: 4 itens na ordem', WORKSPACE_LABELS, workspaceLabels)
  const toolLabels = collapsed.links.filter((link) => TOOL_LABELS.includes(link.title)).map((link) => link.title)
  check('1. ferramentas do projeto: 7 itens na ordem', TOOL_LABELS, toolLabels)
  check('3. largura recolhida 88px', COLLAPSED_WIDTH, collapsed.rootWidth)
  check('3. recolhido: sem rótulos de texto (o "K" do avatar de uso é a Etapa 8)', [], collapsed.links.filter((link) => link.labelText && !isUsageItem(link)).map((link) => link.labelText))
  check('3. recolhido: cada item de página com title igual ao nome', WORKSPACE_LABELS.length + TOOL_LABELS.length, collapsed.links.filter((link) => (WORKSPACE_LABELS.includes(link.title) || TOOL_LABELS.includes(link.title)) && link.title === link.label).length)
  check('4. largura expandida 232px', EXPANDED_WIDTH, expanded.rootWidth)
  check('4. expandido: rótulos das 11 páginas', [...WORKSPACE_LABELS, ...TOOL_LABELS].sort(), expanded.links.filter((link) => link.labelText && [...WORKSPACE_LABELS, ...TOOL_LABELS].includes(link.labelText)).map((link) => link.labelText).sort())
  const toggleBefore = collapsed.links.find((link) => link.tag === 'BUTTON')
  check('4. toggle recolhido: rótulo e aria-expanded', [TOGGLE_COLLAPSED_LABEL, 'false'], [toggleBefore.label, toggleBefore.expandedState])
  const toggleAfter = expanded.links.find((link) => link.tag === 'BUTTON')
  check('4. toggle expandido: rótulo e aria-expanded', [TOGGLE_EXPANDED_LABEL, 'true'], [toggleAfter.label, toggleAfter.expandedState])
  check('5. recolhido após voltar: largura 88px', COLLAPSED_WIDTH, collapsed.rootWidth)
  const conversasCollapsed = collapsed.links.find((link) => link.title === 'Conversas')
  check('6. Conversas ativo: fundo accent-soft e cor accent', [ON_BG, ON_COLOR], [conversasCollapsed.background, conversasCollapsed.color])
  const others = collapsed.links.filter((link) => (WORKSPACE_LABELS.includes(link.title) || TOOL_LABELS.includes(link.title)) && link.title !== 'Conversas')
  check('6. demais itens: cor muted', [], others.filter((link) => link.color !== OFF_COLOR).map((link) => `${link.title}: ${link.color}`))
  check('7. item recolhido 38×38', [ITEM_COLLAPSED_PX, ITEM_COLLAPSED_PX], [conversasCollapsed.width, conversasCollapsed.height])
  const conversasExpanded = expanded.links.find((link) => link.title === 'Conversas')
  check('7. item expandido 36px de altura', ITEM_EXPANDED_HEIGHT_PX, conversasExpanded.height)
  check('7. logo 40×40 com raio 12', { width: LOGO_PX, height: LOGO_PX, radius: LOGO_RADIUS }, collapsed.logo)
  const cards = collapsed.navs.filter((nav) => nav.label === 'Workspace' || nav.label.startsWith('Projeto'))
  check('7. cartões: raio 14, padding 5, gap 2', cards.map(() => ({ radius: CARD_RADIUS, padding: CARD_PADDING, gap: CARD_GAP })), cards.map((nav) => ({ radius: nav.radius, padding: nav.padding, gap: nav.gap })))
  const pageIcons = collapsed.links.filter((link) => WORKSPACE_LABELS.includes(link.title) || TOOL_LABELS.includes(link.title) || link.title === 'Configurações' || link.label === TOGGLE_COLLAPSED_LABEL)
  check('7. ícones de página 17×17', [], pageIcons.filter((link) => link.iconWidth !== ICON_PX || link.iconHeight !== ICON_PX).map((link) => link.title ?? link.label))
  check('7. ícones de página com traço 1.4', [], pageIcons.filter((link) => link.strokeWidth !== PAGE_STROKE).map((link) => link.title ?? link.label))
  const switchLink = expanded.links.find((link) => link.label === `Trocar de projeto: ${PROJECT_NAME}`)
  check('7. ícone de trocar projeto 16×16', [PROJECT_ICON_PX, PROJECT_ICON_PX], [switchLink.iconWidth, switchLink.iconHeight])
  check('7. ícones sem preenchimento (exceto logo)', [], collapsed.links.filter((link) => link.label !== 'Vokia, início' && link.fill !== null && link.fill !== 'none').map((link) => link.title ?? link.label))
  check('7. rótulo 13px (o "Kay" do avatar de uso não é rótulo de item)', [LABEL_FONT], [...new Set(expanded.links.filter((link) => link.labelText && !isUsageItem(link)).map((link) => link.labelFontSize))])
  check('2. nenhum <a> com href (P2)', [], [...collapsed.links, ...expanded.links].filter((link) => link.tag === 'A' && link.href !== null).map((link) => link.title ?? link.label))
  const toggleCollapsedBorder = collapsed.links.find((link) => link.tag === 'BUTTON')
  const toggleExpandedBorder = expanded.links.find((link) => link.tag === 'BUTTON')
  check('A. toggle recolhido (claro): cor e borda = token ink (P-3)', [TOGGLE_COLOR, TOGGLE_BORDER], [toggleCollapsedBorder.color, toggleCollapsedBorder.border])
  check('A. toggle expandido (claro): cor e borda = token ink (P-3)', [TOGGLE_COLOR, TOGGLE_BORDER], [toggleExpandedBorder.color, toggleExpandedBorder.border])
}

const COMPARED_FIELDS = ['width', 'height', 'background', 'radius', 'border', 'iconWidth', 'iconHeight', 'strokeWidth', 'fill', 'shapeStroke', 'paths', 'labelText', 'labelColor', 'labelFontSize']
const itemKey = (link) => link.title ?? link.label
const isUsageItem = (link) => itemKey(link).startsWith(USAGE_ITEM_PREFIX)

function compareWithPrototype(app, proto) {
  for (const mode of ['collapsed', 'expanded']) {
    const appItems = new Map(app[mode].links.map((link) => [itemKey(link), link]))
    const protoItems = new Map(proto[mode].links.filter((link) => !itemKey(link).startsWith(USAGE_ITEM_PREFIX)).map((link) => [itemKey(link), link]))
    const onlyApp = [...appItems.keys()].filter((key) => !protoItems.has(key))
    const onlyProto = [...protoItems.keys()].filter((key) => !appItems.has(key))
    check(`10. ${mode}: mesmos itens no protótipo e no app (sem o avatar de uso, Etapa 8)`, { onlyApp: [], onlyProto: [] }, { onlyApp, onlyProto })
    const diffs = []
    for (const [key, appLink] of appItems) {
      const protoLink = protoItems.get(key)
      if (!protoLink) {
        continue
      }
      for (const field of COMPARED_FIELDS) {
        if (appLink.tag === 'BUTTON') {
          continue
        }
        if (field === 'labelColor' && appLink.labelText === ACCEPTED_LINK_LABEL) {
          continue
        }
        if (JSON.stringify(appLink[field]) !== JSON.stringify(protoLink[field])) {
          diffs.push(`${key}.${field}: app ${JSON.stringify(appLink[field])} protótipo ${JSON.stringify(protoLink[field])}`)
        }
      }
    }
    check(`10. ${mode}: campos dos itens iguais ao protótipo (cor de link e sublinhado aceitos, D-C)`, [], diffs)
    check(`10. ${mode}: largura do trilho igual ao protótipo`, proto[mode].rootWidth, app[mode].rootWidth)
    const cardsOf = (metrics) => metrics[mode].navs.map((nav) => ({ radius: nav.radius, padding: nav.padding, gap: nav.gap }))
    check(`10. ${mode}: cartões (raio, padding, gap) iguais ao protótipo`, cardsOf(proto), cardsOf(app))
  }
}

function pixelDiff({ appB64, protoB64, cropHeight, masks, tolerance }) {
  const load = (b64) => new Promise((resolve, reject) => {
    const img = new Image()
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error('imagem não carregou'))
    img.src = 'data:image/png;base64,' + b64
  })
  return Promise.all([load(appB64), load(protoB64)]).then(([app, proto]) => {
    const width = Math.min(app.width, proto.width)
    const height = Math.min(cropHeight, app.height, proto.height)
    const read = (img) => {
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = height
      const ctx = canvas.getContext('2d')
      ctx.drawImage(img, 0, 0)
      return ctx.getImageData(0, 0, width, height).data
    }
    const appPixels = read(app)
    const protoPixels = read(proto)
    let masked = 0
    let mismatched = 0
    let maxDiff = 0
    let first = null
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (masks.some((mask) => x >= mask.left && x < mask.right && y >= mask.top && y < mask.bottom)) {
          masked += 1
          continue
        }
        const i = (y * width + x) * 4
        const diff = Math.max(Math.abs(appPixels[i] - protoPixels[i]), Math.abs(appPixels[i + 1] - protoPixels[i + 1]), Math.abs(appPixels[i + 2] - protoPixels[i + 2]))
        maxDiff = Math.max(maxDiff, diff)
        if (diff > tolerance) {
          mismatched += 1
          first = first ?? { x, y, diff }
        }
      }
    }
    return { appSize: [app.width, app.height], protoSize: [proto.width, proto.height], compared: [width, height], masked, mismatched, maxDiff, first }
  })
}

async function setViewport(send, viewport) {
  await send('Emulation.setDeviceMetricsOverride', { width: viewport.width, height: viewport.height, deviceScaleFactor: 1, mobile: false })
  await wait(SETTLE_MS)
  return evaluate('JSON.stringify({ w: innerWidth, h: innerHeight })').then((value) => JSON.parse(value))
}

async function barAtViewport(viewport) {
  const size = await setViewport(send, viewport)
  const collapsed = await evaluate(`(${measureBar})()`)
  await clickSelector(`button[aria-label="${TOGGLE_COLLAPSED_LABEL}"]`)
  await wait(SETTLE_MS)
  const expanded = await evaluate(`(${measureBar})()`)
  const hits = await evaluate(`(${sampleRailHits})(${JSON.stringify(CRITERION_HIT_REGION)})`)
  await clickSelector(`button[aria-label="${TOGGLE_EXPANDED_LABEL}"]`)
  await wait(SETTLE_MS)
  const before = await measureBarWithOldStyle()
  return { size, collapsed, expanded, hits, before }
}

const OLD_BAR_STYLE = 'left: 24px; right: 24px; max-width: 760px; margin-left: auto; margin-right: auto'

async function measureBarWithOldStyle() {
  await evaluate(`document.querySelector('form').style.cssText = ${JSON.stringify(OLD_BAR_STYLE)}`)
  await wait(SETTLE_MS)
  const measured = await evaluate(`(${measureBar})()`)
  await evaluate(`document.querySelector('form').removeAttribute('style')`)
  await wait(SETTLE_MS)
  return measured
}

async function darkToggleChecks() {
  await evaluate("document.documentElement.dataset.theme = 'dark'")
  await wait(SETTLE_MS)
  const collapsed = await evaluate(`(${measureRail})()`)
  const toggleCollapsed = collapsed.links.find((link) => link.tag === 'BUTTON')
  check('A. toggle recolhido (escuro): cor e borda = token ink escuro', [TOGGLE_DARK_COLOR, TOGGLE_DARK_BORDER], [toggleCollapsed.color, toggleCollapsed.border])
  await clickSelector(`button[aria-label="${TOGGLE_COLLAPSED_LABEL}"]`)
  await wait(SETTLE_MS)
  const expanded = await evaluate(`(${measureRail})()`)
  const toggleExpanded = expanded.links.find((link) => link.tag === 'BUTTON')
  check('A. toggle expandido (escuro): cor e borda = token ink escuro', [TOGGLE_DARK_COLOR, TOGGLE_DARK_BORDER], [toggleExpanded.color, toggleExpanded.border])
  await clickSelector(`button[aria-label="${TOGGLE_EXPANDED_LABEL}"]`)
  await wait(SETTLE_MS)
  await evaluate(LIGHT_THEME_JS)
  await wait(SETTLE_MS)
}

async function clickNoNavigationCheck() {
  const before = await evaluate('location.href')
  await clickSelector('a[title="Plano"]')
  await wait(SETTLE_MS)
  const parsed = JSON.parse(await evaluate(`JSON.stringify({ href: location.href, conversas: document.querySelector('nav[aria-label="Projeto loja-online"] a[title="Conversas"]').getAttribute('aria-current'), plano: document.querySelector('nav[aria-label="Projeto loja-online"] a[title="Plano"]').getAttribute('aria-current') })`))
  check('9. clique em Plano: não navega e Conversas segue ativo', { href: before, conversas: 'page', plano: null }, parsed)
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const appSocket = await connect(APP_DEBUG_LIST_URL, (url) => url.startsWith(APP_URL_PREFIX))
  send = createClient(appSocket)
  let appMetrics
  let bar
  try {
    appMetrics = await measureBoth('app')
    appChecks(appMetrics)
    await darkToggleChecks()
    await clickNoNavigationCheck()
    bar = []
    for (const viewport of VIEWPORTS) {
      bar.push({ requested: viewport, ...(await barAtViewport(viewport)) })
    }
    await send('Emulation.clearDeviceMetricsOverride')
  } finally {
    appSocket.close()
  }
  writeFileSync(join(OUT_DIR, 'app-metricas.json'), JSON.stringify({ appMetrics, bar }, null, 2))
  for (const entry of bar) {
    const sizeOk = entry.size.w === entry.requested.width && entry.size.h === entry.requested.height
    console.log(`INFO | viewport ${entry.requested.width}x${entry.requested.height} | medido ${entry.size.w}x${entry.size.h} | ${sizeOk ? 'tamanho aplicado' : 'tamanho NÃO aplicado'}`)
    console.log(`INFO | viewport ${entry.requested.width}x${entry.requested.height} | FORM recolhido ${JSON.stringify(entry.collapsed.form)} | antes ${JSON.stringify(entry.before.form)}`)
    console.log(`INFO | viewport ${entry.requested.width}x${entry.requested.height} | FORM expandido ${JSON.stringify(entry.expanded.form)}`)
  }
  const formOf = (measured) => ({ left: measured.form.left, right: measured.form.right, width: measured.form.width, top: measured.form.top, bottom: measured.form.bottom })
  for (const entry of bar) {
    const label = `${entry.requested.width}×${entry.requested.height}`
    if (entry.requested.width !== 1200) {
      check(`2. ${label} recolhido: FORM igual ao de antes`, formOf(entry.before), formOf(entry.collapsed))
      check(`2. ${label} expandido: FORM igual ao de antes`, formOf(entry.before), formOf(entry.expanded))
    } else {
      check(`2. ${label} recolhido: FORM igual ao de antes`, formOf(entry.before), formOf(entry.collapsed))
    }
  }
  const hit1200 = bar.find((entry) => entry.requested.width === 1200)
  const notRail = hit1200.hits.filter((hit) => !hit.inRail)
  check('2. 1200×780 expandido: x 220–232, y 720–760 retorna elemento do trilho (nenhum FORM)', [], notRail.map((hit) => `${hit.x},${hit.y}:${hit.tag}`))

  if (PROTOTYPE_FILE) {
    const protoSocket = await connect(PROTOTYPE_DEBUG_LIST_URL, (url) => url.startsWith('about:') || url.startsWith('file:'))
    send = createClient(protoSocket)
    try {
      await send('Page.enable')
      await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 900, deviceScaleFactor: 1, mobile: false })
      await send('Page.navigate', { url: pathToFileURL(PROTOTYPE_FILE).href })
      await wait(PROTOTYPE_SETTLE_MS)
      const protoMetrics = await measureBoth('prototipo')
      compareWithPrototype(appMetrics, protoMetrics)
      for (const [mode, file] of [['collapsed', 'recolhido'], ['expanded', 'expandido']]) {
        const toggle = appMetrics[mode].links.find((link) => link.tag === 'BUTTON')
        const masks = [...appMetrics[mode].links, ...protoMetrics[mode].links].filter((link) => link.labelBox).map((link) => link.labelBox)
        const toggleMasks = [...appMetrics[mode].links, ...protoMetrics[mode].links].filter((link) => link.tag === 'BUTTON').map((link) => ({ left: link.left, right: link.right, top: link.top, bottom: link.bottom }))
        masks.push(...toggleMasks)
        const appB64 = readFileSync(join(OUT_DIR, `app-${file}.png`)).toString('base64')
        const protoB64 = readFileSync(join(OUT_DIR, `prototipo-${file}.png`)).toString('base64')
        const cropHeight = Math.ceil(toggle.bottom)
        const diff = await evaluate(`(${pixelDiff.toString()})(${JSON.stringify({ appB64, protoB64, cropHeight, masks, tolerance: PIXEL_TOLERANCE })})`)
        console.log(`INFO | pixels ${file} | ${JSON.stringify({ ...diff, first: diff.first })}`)
        check(`10. ${mode}: pixels iguais até o toggle, fora dos rótulos (D-C), tolerância ${PIXEL_TOLERANCE}`, 0, diff.mismatched)
      }
      writeFileSync(join(OUT_DIR, 'prototipo-metricas.json'), JSON.stringify(protoMetrics, null, 2))
    } finally {
      protoSocket.close()
    }
  }

  const failed = results.filter((result) => !result.passed).length
  console.log(`TOTAL ${results.length} | FALHAS ${failed}`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
