import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const APP_DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const PROTOTYPE_DEBUG_LIST_URL = 'http://127.0.0.1:9333/json/list'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-trilho-7c'
const PROTOTYPE_FILE = process.argv[3]
const VIEWPORTS = [
  { width: 1200, height: 780 },
  { width: 1440, height: 900 },
]
const DIRECTIONS = [
  { name: 'expandir', startExpanded: false, clickLabel: 'Expandir menu' },
  { name: 'recolher', startExpanded: true, clickLabel: 'Recolher menu' },
]
const FRAME_STEP_MS = 16
const FRAME_COUNT = 19
const WINDOW_MS = 300
const SAMPLER_TIMEOUT_MS = 3000
const SETTLE_MS = 600
const POLL_MS = 50
const LIGHT_THEME_JS = "document.documentElement.dataset.theme = 'light'"

let send

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function installSampler({ clickLabel, windowMs, timeoutMs }) {
  const root = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const toggle = root.querySelector(`button[aria-label="${clickLabel}"]`)
  const state = { t0: null, done: false, started: performance.now(), samples: [] }
  window.__sampler = state
  const svgOf = (el) => (el ? el.querySelector('svg') : null)
  const elementsOf = () => {
    const out = {}
    out.logo = svgOf(root.querySelector('a[aria-label^="Vokia"]'))
    ;[...root.querySelectorAll('nav[aria-label="Workspace"] > a')].forEach((a, i) => {
      out[`ws${i}`] = svgOf(a)
    })
    const projectNav = root.querySelector('nav[aria-label^="Projeto"]')
    const links = projectNav ? [...projectNav.querySelectorAll(':scope > a')] : []
    out.switch = svgOf(links[0])
    links.slice(1).forEach((a, i) => {
      out[`tool${i}`] = svgOf(a)
    })
    out.config = svgOf(root.querySelector('a[aria-label="Configurações"]'))
    out.toggle = svgOf(root.querySelector('button[aria-label^="Expandir"], button[aria-label^="Recolher"]'))
    return out
  }
  const rel = (el) => {
    const r = el.getBoundingClientRect()
    const rr = root.getBoundingClientRect()
    return { x: r.left - rr.left, y: r.top - rr.top, w: r.width, h: r.height }
  }
  const record = (now) => {
    const rr = root.getBoundingClientRect()
    const els = elementsOf()
    const sample = {
      t: now,
      root: { w: rr.width, h: rr.height, right: rr.right },
      els: Object.fromEntries(Object.entries(els).map(([key, el]) => [key, el ? rel(el) : null])),
    }
    const form = document.querySelector('form')
    if (form) {
      const f = form.getBoundingClientRect()
      sample.form = { l: f.left, r: f.right, w: f.width, coversRail: f.left < rr.right }
    }
    state.samples.push(sample)
  }
  toggle.addEventListener('click', () => {
    state.t0 = performance.now()
  }, { once: true })
  const loop = (now) => {
    record(now)
    if ((state.t0 !== null && now - state.t0 > windowMs + 20) || now - state.started > timeoutMs) {
      state.done = true
      return
    }
    requestAnimationFrame(loop)
  }
  requestAnimationFrame(loop)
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

async function clickToggle(label) {
  const point = await evaluate(`(() => {
    const element = document.querySelector('nav[aria-label="Workspace"]').parentElement.querySelector('button[aria-label="${label}"]')
    if (!element) return null
    const box = element.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)
  if (point === null) {
    throw new Error(`toggle não encontrado: ${label}`)
  }
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
}

async function ensureState(expanded) {
  const isExpanded = await evaluate(`document.querySelector('nav[aria-label="Workspace"]').parentElement.querySelector('button[aria-label^="Recolher"]') !== null`)
  if (isExpanded !== expanded) {
    await clickToggle(expanded ? 'Expandir menu' : 'Recolher menu')
    await wait(SETTLE_MS)
  }
}

async function captureDirection(direction) {
  await ensureState(direction.startExpanded)
  await evaluate(`(${installSampler.toString()})(${JSON.stringify({ clickLabel: direction.clickLabel, windowMs: WINDOW_MS, timeoutMs: SAMPLER_TIMEOUT_MS })})`)
  await clickToggle(direction.clickLabel)
  for (;;) {
    const done = await evaluate('window.__sampler.done === true')
    if (done) {
      break
    }
    await wait(POLL_MS)
  }
  const captured = await evaluate('({ t0: window.__sampler.t0, samples: window.__sampler.samples })')
  await wait(SETTLE_MS)
  return captured
}

async function setViewport(viewport) {
  await send('Emulation.setDeviceMetricsOverride', { width: viewport.width, height: viewport.height, deviceScaleFactor: 1, mobile: false })
  await wait(SETTLE_MS)
  return evaluate('({ w: innerWidth, h: innerHeight })')
}

async function runTarget(label, viewports) {
  const output = {}
  for (const viewport of viewports) {
    const size = await setViewport(viewport)
    output[`${viewport.width}x${viewport.height}`] = { size, directions: {} }
    for (const direction of DIRECTIONS) {
      output[`${viewport.width}x${viewport.height}`].directions[direction.name] = await captureDirection(direction)
    }
  }
  console.log(`INFO | ${label} capturado`)
  return output
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const appSocket = await connect(APP_DEBUG_LIST_URL, (url) => url.startsWith(APP_URL_PREFIX))
  send = createClient(appSocket)
  let app
  try {
    await evaluate(LIGHT_THEME_JS)
    app = await runTarget('app', VIEWPORTS)
    await send('Emulation.clearDeviceMetricsOverride')
  } finally {
    appSocket.close()
  }
  writeFileSync(join(OUT_DIR, 'app-frames-final.json'), JSON.stringify(app, null, 2))

  if (PROTOTYPE_FILE) {
    const protoSocket = await connect(PROTOTYPE_DEBUG_LIST_URL, (url) => url.startsWith('about:') || url.startsWith('file:'))
    send = createClient(protoSocket)
    try {
      await send('Page.enable')
      await send('Page.navigate', { url: pathToFileURL(PROTOTYPE_FILE).href })
      await wait(6000)
      const proto = await runTarget('prototipo', VIEWPORTS)
      writeFileSync(join(OUT_DIR, 'prototipo-frames-final.json'), JSON.stringify(proto, null, 2))
    } finally {
      protoSocket.close()
    }
  }
  process.exitCode = 0
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
