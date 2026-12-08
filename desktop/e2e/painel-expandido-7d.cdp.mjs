const APP_DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const SETTLE_MS = 600
const USAGE_RESET_S = 86400
const PANEL_OFFSET_PX = 54
const VIEWPORTS = [
  { width: 1200, height: 780 },
  { width: 1440, height: 900 },
]
const STORE_JS = "document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('usage')"
const RAIL_JS = `document.querySelector('nav[aria-label="Workspace"]').parentElement`
const PANEL_JS = `document.querySelector('[role="dialog"][aria-label="Uso dos planos"]')`

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
let send

function check(name, expected, actual) {
  const passed = JSON.stringify(expected) === JSON.stringify(actual)
  results.push({ name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | esperado ${JSON.stringify(expected)} | obtido ${JSON.stringify(actual)}`)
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

const measureJs = `(() => {
  const round = (value) => Math.round(value * 10) / 10
  const column = ${RAIL_JS}.parentElement.getBoundingClientRect()
  const btnEl = document.querySelector('button[aria-label^="Uso dos planos"]')
  const btn = btnEl.getBoundingClientRect()
  const ring = btnEl.querySelector('svg')?.getBoundingClientRect() ?? null
  const textColumn = btnEl.querySelector(':scope > span.flex-col')?.getBoundingClientRect() ?? null
  const panel = ${PANEL_JS}?.getBoundingClientRect() ?? null
  return {
    buttonHeight: round(btn.height),
    buttonX: round(btn.left - column.left),
    buttonY: round(btn.top - column.top),
    ringX: ring === null ? null : round(ring.left - column.left),
    ringY: ring === null ? null : round(ring.top - column.top),
    textColumnHeight: textColumn === null ? null : round(textColumn.height),
    panelLeftMinusButtonLeft: panel === null ? null : round(panel.left - btn.left),
    panelBottomMinusButtonBottom: panel === null ? null : round(panel.bottom - btn.bottom),
  }
})()`

async function ensureRail(expanded) {
  const isExpanded = await evaluate(`${RAIL_JS}.querySelector('button[aria-label^="Recolher"]') !== null`)
  if (isExpanded !== expanded) {
    await clickElement(`button[aria-label="${expanded ? 'Expandir menu' : 'Recolher menu'}"]`)
    await wait(SETTLE_MS)
  }
}

async function measureOpenPanel(viewportKey, mode) {
  await clickElement('button[aria-label^="Uso dos planos:"]')
  await wait(SETTLE_MS)
  const measured = await evaluate(measureJs)
  console.log(`MEDIDA | ${viewportKey} | ${mode} | ${JSON.stringify(measured)}`)
  check(`${viewportKey} ${mode} · botão do avatar com 44 px de altura`, 44, Math.round(measured.buttonHeight))
  check(`${viewportKey} ${mode} · painel com left 54 px do botão`, PANEL_OFFSET_PX, Math.round(measured.panelLeftMinusButtonLeft))
  check(`${viewportKey} ${mode} · painel alinhado ao bottom do botão`, 0, Math.round(measured.panelBottomMinusButtonBottom))
  await clickElement('button[aria-label="Fechar"]')
  await wait(SETTLE_MS)
  return measured
}

async function main() {
  const socket = await connect(APP_DEBUG_LIST_URL, (url) => url.startsWith(APP_URL_PREFIX))
  send = createClient(socket)
  try {
    await send('Performance.enable')
    await evaluate(`document.documentElement.dataset.theme = 'light'`)
    const now = Math.floor(Date.now() / 1000)
    await evaluate(`${STORE_JS}.apply(${JSON.stringify({
      type: 'plan-usage',
      fiveHour: { percent: 33, resetsAt: now + USAGE_RESET_S },
      sevenDay: { percent: 52, resetsAt: now + USAGE_RESET_S },
    })})`)
    await wait(SETTLE_MS)
    for (const viewport of VIEWPORTS) {
      const viewportKey = `${viewport.width}x${viewport.height}`
      await send('Emulation.setDeviceMetricsOverride', { width: viewport.width, height: viewport.height, deviceScaleFactor: 1, mobile: false })
      await wait(SETTLE_MS)
      await ensureRail(false)
      const collapsed = await measureOpenPanel(viewportKey, 'recolhido')
      check(`${viewportKey} recolhido · anel do avatar em x 22`, 22, Math.round(collapsed.ringX))
      await ensureRail(true)
      const expanded = await measureOpenPanel(viewportKey, 'expandido')
      check(`${viewportKey} expandido · anel do avatar com y igual ao recolhido (tol. 0,5)`, true, Math.abs(expanded.ringY - collapsed.ringY) <= 0.5)
      check(`${viewportKey} expandido · botão com y igual ao recolhido`, collapsed.buttonY, expanded.buttonY)
      console.log(`INFO | ${viewportKey} | coluna de texto do expandido: altura ${expanded.textColumnHeight} px (botão ${expanded.buttonHeight} px)`)
    }
    await ensureRail(false)
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
