import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const APP_DEBUG_LIST_URL = `http://127.0.0.1:${process.env.TRILHO_CDP_PORT ?? '9222'}/json/list`
const APP_URL_PREFIX = process.env.TRILHO_APP_URL ?? 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-trilho-7d'
const PHASE = process.argv[3] ?? 'antes'
const VIEWPORTS = [
  { width: 1200, height: 780 },
  { width: 1440, height: 900 },
]
const DIRECTIONS = [
  { name: 'expandir', clickLabel: 'Expandir menu' },
  { name: 'recolher', clickLabel: 'Recolher menu' },
]
const FRAME_COUNT = 19
const FRAME_STEP_MS = 16
const WINDOW_MS = 300
const SAMPLER_TIMEOUT_MS = 3000
const SETTLE_MS = 600
const POLL_MS = 50
const ICON_TOLERANCE_PX = 0.5
const COLLAPSED_WIDTH_PX = 88
const USAGE_RESET_S = 86400
const USAGE_PERCENT = 33
const LIGHT_THEME_JS = "document.documentElement.dataset.theme = 'light'"
const DARK_THEME_JS = "document.documentElement.dataset.theme = 'dark'"
const STORE_JS = "document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('usage')"
const RAIL_JS = `document.querySelector('nav[aria-label="Workspace"]').parentElement`
const INK_LIGHT = 'rgb(28, 28, 33)'
const INK_DARK = 'rgb(236, 236, 240)'
const COLLAPSED_X = { logo: 24, card: 19, item: 25, config: 25, toggle: 25, avatar: 22 }

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const round = (value) => Math.round(value * 100) / 100
const results = []
let send

function check(name, expected, actual) {
  const passed = JSON.stringify(expected) === JSON.stringify(actual)
  results.push({ name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | esperado ${JSON.stringify(expected)} | obtido ${JSON.stringify(actual)}`)
}

function installSampler({ clickLabel, frameCount, intervalMs, timeoutMs }) {
  const panel = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const column = panel.parentElement
  const toggle = panel.querySelector(`button[aria-label="${clickLabel}"]`)
  const state = { t0: null, done: false, started: performance.now(), samples: [] }
  window.__sampler = state
  const rectOf = (el) => {
    const r = el.getBoundingClientRect()
    const c = column.getBoundingClientRect()
    return { x: r.left - c.left, y: r.top - c.top, w: r.width, h: r.height }
  }
  const hitOf = (el) => {
    const r = el.getBoundingClientRect()
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)
    return top !== null && column.contains(top)
  }
  const iconOf = (el) => {
    const icon = el.querySelector('svg') ?? el
    return { box: rectOf(el), svg: rectOf(icon), hit: hitOf(icon) }
  }
  const targetsOf = () => {
    const out = {
      logo: panel.querySelector(':is(a,button)[aria-label^="Vokia"]'),
      config: panel.querySelector(':is(a,button)[aria-label="Configurações"]'),
      toggle: panel.querySelector('button[aria-label^="Expandir"], button[aria-label^="Recolher"]'),
      avatar: panel.querySelector('button[aria-label^="Uso dos planos"]'),
    }
    ;[...panel.querySelectorAll('nav[aria-label="Workspace"] > :is(a,button)')].forEach((a, i) => {
      out[`ws${i}`] = a
    })
    const projectNav = panel.querySelector('nav[aria-label^="Projeto"]')
    const links = projectNav ? [...projectNav.querySelectorAll(':scope > :is(a,button)')] : []
    out.switch = links[0]
    links.slice(1).forEach((a, i) => {
      out[`tool${i}`] = a
    })
    return out
  }
  const boxOf = (r) => ({ x: r.left, y: r.top, w: r.width, h: r.height })
  const record = (now) => {
    const icons = Object.fromEntries(Object.entries(targetsOf()).map(([key, el]) => [key, el ? iconOf(el) : null]))
    const labelEl = panel.querySelector('nav[aria-label="Workspace"] > :is(a,button) > span:nth-child(2)')
    const section = document.querySelector('section.overflow-y-auto')
    const blocks = [...section.querySelectorAll('p, li, span, div')].filter((el) =>
      [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim() !== ''),
    )
    state.samples.push({
      dt: state.t0 === null ? null : Math.round((now - state.t0) * 10) / 10,
      column: { w: column.getBoundingClientRect().width },
      card: rectOf(panel.querySelector('nav[aria-label="Workspace"]')),
      icons,
      label: labelEl === null ? null : hitOf(labelEl),
      aside: boxOf(document.querySelector('aside').getBoundingClientRect()),
      section: boxOf(section.getBoundingClientRect()),
      form: boxOf(document.querySelector('form').getBoundingClientRect()),
      text: {
        blocks: blocks.length,
        signature: blocks
          .map((el) => {
            const r = el.getBoundingClientRect()
            return `${r.width.toFixed(1)}x${r.height.toFixed(1)}x${el.getClientRects().length}`
          })
          .join('|'),
      },
    })
  }
  record(performance.now())
  toggle.addEventListener('click', () => {
    state.t0 = performance.now()
  }, { once: true })
  let framesAfterClick = 0
  const timer = setInterval(() => {
    const now = performance.now()
    record(now)
    if (state.t0 !== null) framesAfterClick += 1
    if (framesAfterClick >= frameCount || now - state.started > timeoutMs) {
      state.done = true
      clearInterval(timer)
    }
  }, intervalMs)
  return true
}

function installLayoutObserver({ clickLabel }) {
  const panel = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const column = panel.parentElement
  const toggle = panel.querySelector(`button[aria-label="${clickLabel}"]`)
  const state = { t0: null, entries: [] }
  window.__ls = state
  const describe = (node) => {
    if (!node) return null
    const classes = typeof node.className === 'string' ? node.className.trim().split(/\s+/).slice(0, 4).join('.') : ''
    const label = node.getAttribute('aria-label')
    return `${node.tagName.toLowerCase()}${classes ? `.${classes}` : ''}${label ? `[aria-label="${label}"]` : ''}`
  }
  const observer = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      state.entries.push({
        startTime: entry.startTime,
        value: entry.value,
        hadRecentInput: entry.hadRecentInput,
        sources: (entry.sources ?? []).map((source) => ({
          node: describe(source.node),
          inRail: source.node !== null && column.contains(source.node),
        })),
      })
    }
  })
  window.__lsObserver = observer
  observer.observe({ type: 'layout-shift', buffered: true })
  toggle.addEventListener('click', () => {
    state.t0 = performance.now()
  }, { once: true })
  return true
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
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  }
  return result.value
}

async function clickElement(selector) {
  const point = await evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)})
    if (!el) return null
    const box = el.getBoundingClientRect()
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

async function panelOpen() {
  return evaluate(`document.querySelector('button[aria-label^="Uso dos planos:"]')?.getAttribute('aria-expanded') === 'true'`)
}

async function closePanelIfOpen() {
  if (!(await panelOpen())) return
  await clickElement('button[aria-label="Fechar"]')
  await wait(SETTLE_MS)
}

async function ensureState(expanded) {
  const isExpanded = await evaluate(`${RAIL_JS}.querySelector('button[aria-label^="Recolher"]') !== null`)
  if (isExpanded !== expanded) {
    await clickElement(`button[aria-label="${expanded ? 'Expandir menu' : 'Recolher menu'}"]`)
    await wait(SETTLE_MS)
  }
}

async function setViewport(viewport) {
  await send('Emulation.setDeviceMetricsOverride', { width: viewport.width, height: viewport.height, deviceScaleFactor: 1, mobile: false })
  await wait(SETTLE_MS)
  return evaluate('({ w: innerWidth, h: innerHeight })')
}

async function applyUsage() {
  const now = Math.floor(Date.now() / 1000)
  await evaluate(`${STORE_JS}.apply(${JSON.stringify({
    type: 'plan-usage',
    fiveHour: { percent: USAGE_PERCENT, resetsAt: now + USAGE_RESET_S },
    sevenDay: { percent: 52, resetsAt: now + USAGE_RESET_S },
  })})`)
  await wait(SETTLE_MS)
}

async function metricsOf() {
  const { metrics } = await send('Performance.getMetrics')
  return Object.fromEntries(metrics.map((metric) => [metric.name, metric.value]))
}

async function runSampler(direction) {
  await ensureState(direction.name === 'recolher')
  await evaluate(`(${installSampler.toString()})(${JSON.stringify({ clickLabel: direction.clickLabel, frameCount: FRAME_COUNT, intervalMs: FRAME_STEP_MS, timeoutMs: SAMPLER_TIMEOUT_MS })})`)
  await clickElement(`button[aria-label="${direction.clickLabel}"]`)
  for (;;) {
    if (await evaluate('window.__sampler.done === true')) break
    await wait(POLL_MS)
  }
  const captured = await evaluate('({ t0: window.__sampler.t0, samples: window.__sampler.samples })')
  await wait(SETTLE_MS)
  return captured
}

async function runMetrics(direction) {
  await ensureState(direction.name === 'recolher')
  await evaluate(`(${installLayoutObserver.toString()})(${JSON.stringify({ clickLabel: direction.clickLabel })})`)
  const before = await metricsOf()
  await clickElement(`button[aria-label="${direction.clickLabel}"]`)
  await wait(WINDOW_MS)
  const after = await metricsOf()
  const observed = await evaluate('({ t0: window.__ls.t0, entries: window.__ls.entries })')
  await evaluate('window.__lsObserver.disconnect()')
  const shifts = observed.entries.filter((entry) => observed.t0 !== null && entry.startTime >= observed.t0)
  await wait(SETTLE_MS)
  return { before, after, shifts }
}

function summarizeSampler(captured) {
  const [reference] = captured.samples
  const changedFrames = (pick) => captured.samples.filter((sample) => JSON.stringify(pick(sample)) !== JSON.stringify(pick(reference))).length
  const iconSummary = (key) => {
    const base = reference.icons[key]?.svg
    let maxDx = 0
    let maxDy = 0
    let missing = 0
    for (const sample of captured.samples) {
      const icon = sample.icons[key]
      if (!icon || !base) {
        missing += 1
        continue
      }
      maxDx = Math.max(maxDx, Math.abs(icon.svg.x - base.x))
      maxDy = Math.max(maxDy, Math.abs(icon.svg.y - base.y))
    }
    return { maxDx: round(maxDx), maxDy: round(maxDy), missing }
  }
  const icons = Object.fromEntries(
    Object.keys(reference.icons).filter((key) => reference.icons[key] !== null).map((key) => [key, iconSummary(key)]),
  )
  return {
    frames: captured.samples.length,
    framesAfterClick: captured.samples.filter((sample) => sample.dt !== null).length,
    preClickFrames: captured.samples.filter((sample) => sample.dt === null).length,
    icons,
    maxIconDev: Math.max(...Object.values(icons).map((icon) => Math.max(icon.maxDx, icon.maxDy))),
    iconHitFrames: captured.samples.filter((sample) => Object.values(sample.icons).some((icon) => icon !== null && !icon.hit)).length,
    labelHitFrames: captured.samples.filter((sample) => sample.label === false).length,
    asideChangedFrames: changedFrames((sample) => sample.aside),
    sectionChangedFrames: changedFrames((sample) => sample.section),
    formChangedFrames: changedFrames((sample) => sample.form),
    columnFrames: captured.samples.filter((sample) => sample.column.w !== COLLAPSED_WIDTH_PX).length,
    textBlocks: reference.text.blocks,
    textChangedFrames: changedFrames((sample) => sample.text.signature),
    rootWidths: [...new Set(captured.samples.map((sample) => round(sample.column.w)))],
  }
}

function summarizeMetrics(run) {
  const deltaOf = (name) => (run.after[name] ?? 0) - (run.before[name] ?? 0)
  const outside = run.shifts.filter((shift) => shift.sources.length === 0 || shift.sources.some((source) => !source.inRail))
  const bySource = {}
  for (const shift of run.shifts) {
    const sources = shift.sources.length ? shift.sources : [{ node: '(sem sources)', inRail: false }]
    for (const source of sources) {
      const key = `${source.inRail ? 'trilho' : 'FORA'} · ${source.node}`
      bySource[key] = (bySource[key] ?? 0) + 1
    }
  }
  return {
    layoutCountDelta: deltaOf('LayoutCount'),
    recalcStyleCountDelta: deltaOf('RecalcStyleCount'),
    layoutShiftEntries: run.shifts.length,
    layoutShiftValueSum: Math.round(run.shifts.reduce((sum, shift) => sum + shift.value, 0) * 10000) / 10000,
    outsideEntries: outside.length,
    outsideValueSum: Math.round(outside.reduce((sum, shift) => sum + shift.value, 0) * 10000) / 10000,
    layoutShiftSources: bySource,
  }
}

function checkRun(key, sampler, metrics) {
  check(`${key} · C1 ícones com x e y constantes (tol. ${ICON_TOLERANCE_PX} px)`, true, sampler.maxIconDev <= ICON_TOLERANCE_PX)
  check(`${key} · C1 ícones sempre no trilho (elementFromPoint, frames com falha)`, 0, sampler.iconHitFrames)
  check(`${key} · C2 aside e Conversation com rect fixo (frames alterados)`, 0, sampler.asideChangedFrames + sampler.sectionChangedFrames)
  check(`${key} · C2 layout-shift fora do trilho (soma)`, 0, metrics.outsideValueSum)
  check(`${key} · C3 conversa com texto medido (blocos)`, true, sampler.textBlocks > 0)
  check(`${key} · C3 quebra de linha da conversa (frames alterados)`, 0, sampler.textChangedFrames)
  check(`${key} · C4 barra com left, right e width fixos (frames alterados)`, 0, sampler.formChangedFrames)
  check(`${key} · C4 coluna do trilho em 88 px (frames fora)`, 0, sampler.columnFrames)
  check(`${key} · C4 rótulo do expandido dentro do trilho (frames fora)`, 0, sampler.labelHitFrames)
}

function checkCollapsed(viewportKey, sample) {
  const actual = {
    logo: sample.icons.logo.box.x,
    card: sample.card.x,
    item: sample.icons.ws0.box.x,
    config: sample.icons.config.box.x,
    toggle: sample.icons.toggle.box.x,
    avatar: sample.icons.avatar.svg.x,
  }
  for (const [name, expected] of Object.entries(COLLAPSED_X)) {
    check(`${viewportKey} · C5 ${name} em x ${expected} (recolhido)`, expected, Math.round(actual[name]))
  }
}

const toggleStyle = () =>
  evaluate(`(() => {
    const el = ${RAIL_JS}.querySelector('button[aria-label^="Expandir"], button[aria-label^="Recolher"]')
    const style = getComputedStyle(el)
    return { borderWidth: style.borderTopWidth, color: style.color }
  })()`)

async function checkSettingsIcon() {
  const info = await evaluate(`(() => {
    const pick = (el) => {
      const svg = el.querySelector('svg')
      const box = svg.getBoundingClientRect()
      return { w: box.width, h: box.height, stroke: getComputedStyle(svg).strokeWidth }
    }
    const config = document.querySelector(':is(a,button)[aria-label="Configurações"]')
    return {
      config: pick(config),
      toggle: pick(${RAIL_JS}.querySelector('button[aria-label^="Expandir"], button[aria-label^="Recolher"]')),
      workspace: pick(document.querySelector('nav[aria-label="Workspace"] > :is(a,button)')),
      label: config.getAttribute('aria-label'),
      href: config.getAttribute('href'),
    }
  })()`)
  check('engrenagem · tamanho igual ao do toggle do rodapé', { w: info.toggle.w, h: info.toggle.h }, { w: info.config.w, h: info.config.h })
  check('engrenagem · tamanho igual ao de um item do Workspace', { w: info.workspace.w, h: info.workspace.h }, { w: info.config.w, h: info.config.h })
  check('engrenagem · traço 1.4 (stroke-width computado)', '1.4px', info.config.stroke)
  check('engrenagem · aria-label "Configurações" e sem href', { label: 'Configurações', href: null }, { label: info.label, href: info.href })
}

async function checkDocumentRules() {
  const hrefs = () => evaluate(`${RAIL_JS}.parentElement.querySelectorAll('a[href]').length`)
  await ensureState(false)
  check('href · nenhum <a> com href no trilho recolhido', 0, await hrefs())
  await ensureState(true)
  check('href · nenhum <a> com href no trilho expandido', 0, await hrefs())
  await clickElement('button[aria-label^="Uso dos planos:"]')
  await wait(SETTLE_MS)
  check('href · painel de uso abre para a checagem', true, await panelOpen())
  check('href · nenhum <a> com href com o painel de uso aberto', 0, await hrefs())
  await closePanelIfOpen()
  await ensureState(false)
  await checkSettingsIcon()
  const light = await toggleStyle()
  check('D-M toggle sem borda visível (claro): largura 0', '0px', light.borderWidth)
  check('D-M toggle cor ink (claro)', INK_LIGHT, light.color)
  await evaluate(DARK_THEME_JS)
  await wait(SETTLE_MS)
  const dark = await toggleStyle()
  check('D-M toggle sem borda visível (escuro): largura 0', '0px', dark.borderWidth)
  check('D-M toggle cor ink (escuro)', INK_DARK, dark.color)
  await evaluate(LIGHT_THEME_JS)
  await wait(SETTLE_MS)
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect(APP_DEBUG_LIST_URL, (url) => url.startsWith(APP_URL_PREFIX))
  send = createClient(socket)
  const summary = {}
  const collapsedByViewport = {}
  try {
    await send('Performance.enable')
    await evaluate(LIGHT_THEME_JS)
    for (const viewport of VIEWPORTS) {
      const size = await setViewport(viewport)
      const viewportKey = `${viewport.width}x${viewport.height}`
      await closePanelIfOpen()
      await applyUsage()
      for (const direction of DIRECTIONS) {
        const key = `${viewportKey}-${direction.name}`
        const panel = { before: await panelOpen() }
        const sampled = await runSampler(direction)
        panel.afterSampler = await panelOpen()
        const measured = await runMetrics(direction)
        panel.afterMetrics = await panelOpen()
        const samplerSummary = summarizeSampler(sampled)
        const metricsSummary = summarizeMetrics(measured)
        summary[key] = { size, panel, sampler: samplerSummary, metrics: metricsSummary }
        if (direction.name === 'expandir') collapsedByViewport[viewportKey] = sampled.samples[0]
        writeFileSync(join(OUT_DIR, `${PHASE}-${key}.json`), JSON.stringify({ size, direction: direction.name, usage: { fiveHour: USAGE_PERCENT }, panel, sampler: sampled, metrics: measured, summary: summary[key] }, null, 2))
        console.log(`INFO | ${key} | sampler ${JSON.stringify(samplerSummary)}`)
        console.log(`INFO | ${key} | métricas ${JSON.stringify(metricsSummary)}`)
        checkRun(key, samplerSummary, metricsSummary)
      }
      checkCollapsed(viewportKey, collapsedByViewport[viewportKey])
    }
    await checkDocumentRules()
    await ensureState(false)
  } finally {
    socket.close()
  }
  writeFileSync(join(OUT_DIR, `resumo-${PHASE}.json`), JSON.stringify({ summary, checks: results }, null, 2))
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
