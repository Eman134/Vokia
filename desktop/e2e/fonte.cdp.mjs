import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-fonte-trilho'
const SANS_FAMILY = 'Geist, system-ui, sans-serif'
const WEIGHTS = ['400', '500', '600']
const WEIGHT_BY_CLASS = [
  ['.font-semibold, .text-title, .text-section, .text-lead', '600'],
  ['.font-medium', '500'],
]
const DEFAULT_WEIGHT = '400'
const PROBE_SIZE_PX = 13
const results = []
let send

function check(name, expected, actual) {
  const passed = JSON.stringify(expected) === JSON.stringify(actual)
  results.push({ name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | esperado ${JSON.stringify(expected)} | obtido ${JSON.stringify(actual)}`)
}

function measureFonts({ weights, sansFamily, weightByClass, defaultWeight, probeSize }) {
  const faces = [...document.fonts]
  const loaded = faces.filter((face) => face.status === 'loaded')
  const textElements = [...document.querySelectorAll('body *')]
    .filter((el) => [...el.childNodes].some((node) => node.nodeType === 3 && node.textContent.trim() !== ''))
    .map((el) => {
      const own = [...el.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent.trim()).join(' ')
      const style = getComputedStyle(el)
      const match = weightByClass.find(([selector]) => el.closest(selector))
      return {
        text: own.slice(0, 30),
        family: style.fontFamily,
        weight: style.fontWeight,
        expectedWeight: match ? match[1] : defaultWeight,
        mono: el.closest('.font-mono') !== null,
      }
    })
  return {
    checks: Object.fromEntries(weights.map((w) => [w, document.fonts.check(`${w} ${probeSize}px Geist`)])),
    loadedGeist: loaded.filter((face) => face.family.replace(/"/g, '') === 'Geist').map((face) => face.weight),
    geistVariableFaces: faces.filter((face) => face.family.replace(/"/g, '') === 'Geist Variable').length,
    monoRegistered: faces.some((face) => face.family.replace(/"/g, '').startsWith('Geist Mono')),
    bodyFamily: getComputedStyle(document.body).fontFamily,
    sansFamily,
    textElements,
    railTexts: [...document.querySelectorAll('nav')].flatMap((nav) => [...nav.querySelectorAll('*')]).filter((el) => [...el.childNodes].some((node) => node.nodeType === 3 && node.textContent.trim() !== '')).length,
  }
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

async function main() {
  const socket = await connect()
  send = createClient(socket)
  mkdirSync(OUT_DIR, { recursive: true })
  try {
    await evaluate('document.fonts.ready.then(() => true)')
    const measured = await evaluate(`(${measureFonts})(${JSON.stringify({
      weights: WEIGHTS,
      sansFamily: SANS_FAMILY,
      weightByClass: WEIGHT_BY_CLASS,
      defaultWeight: DEFAULT_WEIGHT,
      probeSize: PROBE_SIZE_PX,
    })})`)
    for (const weight of WEIGHTS) {
      check(`document.fonts.check ${weight} 13px Geist`, true, measured.checks[weight])
      check(`face Geist ${weight} carregada`, true, measured.loadedGeist.includes(weight))
    }
    check('nenhuma face Geist Variable', 0, measured.geistVariableFaces)
    check('Geist Mono continua registrada (import mantido)', true, measured.monoRegistered)
    check('font-family do body', SANS_FAMILY, measured.bodyFamily)
    check('rótulos de texto no trilho atual (nada a conferir antes das Etapas 7 e 8)', 0, measured.railTexts)

    const sans = measured.textElements.filter((el) => !el.mono)
    const mismatchFamily = sans.filter((el) => el.family !== SANS_FAMILY)
    check(`textos sans com font-family ${SANS_FAMILY} (de ${sans.length})`, [], mismatchFamily.map((el) => `${el.text}: ${el.family}`))
    const mismatchWeight = measured.textElements.filter((el) => el.weight !== el.expectedWeight)
    check(`pesos computados batem com a classe (de ${measured.textElements.length} textos)`, [], mismatchWeight.map((el) => `${el.text}: ${el.weight} != ${el.expectedWeight}`))
    const mono = measured.textElements.filter((el) => el.mono)
    check(`textos mono com Geist Mono (de ${mono.length})`, [], mono.filter((el) => !el.family.includes('Geist Mono')).map((el) => `${el.text}: ${el.family}`))

    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join(OUT_DIR, 'app-fonte.png'), Buffer.from(data, 'base64'))
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`TOTAL ${results.length} | FALHAS ${failed}`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
