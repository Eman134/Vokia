import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const APP_DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-trilho-7d'
const SETTLE_MS = 600
const POLL_MS = 100
const READY_TIMEOUT_MS = 30000
const LIGHT_THEME_JS = "document.documentElement.dataset.theme = 'light'"
const STORE_JS = "document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('usage')"
const STARTUP_ERROR = 'Não foi possível iniciar o uso dos planos: falha simulada na Ártemis'
// Token --color-danger no claro (src/styles/tokens.css:22: #be3c2f).
const DANGER_LIGHT = 'rgb(190, 60, 47)'
const AVATAR_JS = `document.querySelector('button[aria-label^="Uso dos planos"]')`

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

async function waitForWorkspace() {
  const started = Date.now()
  while (!(await evaluate(`document.querySelector('nav[aria-label="Workspace"]') !== null`))) {
    if (Date.now() - started > READY_TIMEOUT_MS) {
      throw new Error('trilho não montou após recarregar a página')
    }
    await wait(POLL_MS)
  }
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

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect(APP_DEBUG_LIST_URL, (url) => url.startsWith(APP_URL_PREFIX))
  send = createClient(socket)
  try {
    await send('Page.enable')
    await send('Page.reload')
    await waitForWorkspace()
    await evaluate(LIGHT_THEME_JS)
    await wait(SETTLE_MS)
    check('sem erro: avatar sem dados e sem anel', { label: 'Uso dos planos: sem dados', svg: 0 }, await evaluate(`(() => {
      const btn = ${AVATAR_JS}
      return { label: btn.getAttribute('aria-label'), svg: btn.querySelectorAll('svg').length }
    })()`))

    await evaluate(`${STORE_JS}.startupError = ${JSON.stringify(STARTUP_ERROR)}`)
    await wait(SETTLE_MS)
    const state = await evaluate(`(() => {
      const btn = ${AVATAR_JS}
      return {
        disabled: btn.disabled,
        expanded: btn.getAttribute('aria-expanded'),
        svg: btn.querySelectorAll('svg').length,
        dot: [...btn.querySelectorAll('span')].filter((span) => span.className.includes('size-2.25')).length,
        label: btn.getAttribute('aria-label'),
      }
    })()`)
    check('erro: avatar habilitado', false, state.disabled)
    check('erro: sem anel no avatar (0 svg)', 0, state.svg)
    check('erro: sem ponto de alerta', 0, state.dot)
    check('erro: aria-label continua "sem dados"', 'Uso dos planos: sem dados', state.label)

    await clickElement('button[aria-label^="Uso dos planos"]')
    await wait(SETTLE_MS)
    check('erro: clique abre o painel', 'true', await evaluate(`${AVATAR_JS}.getAttribute('aria-expanded')`))

    const panel = await evaluate(`(() => {
      const dialog = document.querySelector('[role="dialog"][aria-label="Uso dos planos"]')
      if (dialog === null) return null
      const text = dialog.querySelector('span.text-meta')
      return { text: text?.innerText ?? null, color: text ? getComputedStyle(text).color : null }
    })()`)
    check('erro: painel mostra o texto do erro', STARTUP_ERROR, panel?.text ?? null)
    check('erro: texto com a cor do token danger (claro)', DANGER_LIGHT, panel?.color ?? null)

    const shot = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join(OUT_DIR, 'erro-8r-painel.png'), Buffer.from(shot.data, 'base64'))
    await clickElement('button[aria-label="Fechar"]')
  } finally {
    await send('Page.reload')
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
