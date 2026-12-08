import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-tokens-trilho'
const ICON_SIZE_PX = 16
const ICON_STROKE = '1.4px'
const ICON_FILL = 'none'
const HEX_RADIX = 16
const CHANNEL_SHIFT_RED = 16
const CHANNEL_SHIFT_GREEN = 8
const CHANNEL_MASK = 255

const TOKENS = [
  ['bg', '#fafafa', '#121214'],
  ['surface', '#ffffff', '#1a1a1e'],
  ['surface-2', '#f3f3f5', '#232328'],
  ['line', '#e6e6ea', '#2f2f36'],
  ['ink', '#1c1c21', '#ececf0'],
  ['muted', '#6b6b76', '#a1a1ac'],
  ['faint', '#a6a6b0', '#686873'],
  ['accent', '#5b57d1', '#a8a5ff'],
  ['accent-soft', '#eeedfb', '#262540'],
  ['ok', '#2f9e5b', '#5fd08e'],
  ['warn', '#e07b24', '#ffa257'],
  ['danger', '#cf4a3c', '#ff7f70'],
  ['sticky', '#fff1a8', '#e8dc8f'],
  ['dot', '#e3e3e8', '#26262c'],
]
const RADII = [
  ['chip', '6px'],
  ['control', '10px'],
  ['control-lg', '12px'],
  ['card', '14px'],
  ['popover', '16px'],
]
const EXPECTED_BY_THEME = {
  light: { bg: 'rgb(250, 250, 250)', color: 'rgb(28, 28, 33)', scheme: 'light', shadow: 'rgba(28, 28, 33, 0.08)' },
  dark: { bg: 'rgb(18, 18, 20)', color: 'rgb(236, 236, 240)', scheme: 'dark', shadow: 'rgba(0, 0, 0, 0.45)' },
}
const SYSTEM_SCHEME = 'light dark'
const SET_SYSTEM_THEME = "document.documentElement.removeAttribute('data-theme')"
const THEMES = [
  { name: 'claro', set: "document.documentElement.dataset.theme = 'light'", column: 'light' },
  { name: 'escuro', set: "document.documentElement.dataset.theme = 'dark'", column: 'dark' },
  { name: 'sistema', set: SET_SYSTEM_THEME },
  { name: 'sistema-so-claro', set: SET_SYSTEM_THEME, systemScheme: 'light' },
]

const results = []
let send

const hexToRgb = (hex) => {
  const channels = parseInt(hex.slice(1), HEX_RADIX)
  const red = channels >> CHANNEL_SHIFT_RED
  const green = (channels >> CHANNEL_SHIFT_GREEN) & CHANNEL_MASK
  const blue = channels & CHANNEL_MASK
  return `rgb(${red}, ${green}, ${blue})`
}

function check(theme, name, expected, actual) {
  const passed = expected === actual
  results.push({ theme, name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${theme} | ${name} | esperado ${expected} | obtido ${actual}`)
}

function measurePage({ tokens, radii, iconSize }) {
  const probe = document.createElement('div')
  document.body.append(probe)
  const computed = (property, value) => {
    probe.style[property] = value
    return getComputedStyle(probe)[property]
  }
  const root = getComputedStyle(document.documentElement)
  const body = getComputedStyle(document.body)
  const result = {
    colorScheme: root.colorScheme,
    systemDark: matchMedia('(prefers-color-scheme: dark)').matches,
    body: { bg: body.backgroundColor, color: body.color },
    tokens: Object.fromEntries(
      tokens.map((name) => [
        name,
        {
          defined: root.getPropertyValue(`--color-${name}`).trim() !== '',
          value: computed('color', `var(--color-${name})`),
        },
      ]),
    ),
    radii: Object.fromEntries(radii.map((name) => [name, computed('borderRadius', `var(--radius-${name})`)])),
    shadow: computed('boxShadow', 'var(--shadow-float)'),
    rail: getComputedStyle(document.querySelector('nav .shadow-float')).boxShadow,
    icons: [...document.querySelectorAll('nav svg')]
      .filter((svg) => svg.getBoundingClientRect().width === iconSize)
      .map((svg) => ({
        fillAttr: svg.getAttribute('fill'),
        strokeAttr: svg.getAttribute('stroke-width'),
        paths: [...svg.querySelectorAll('path')].map((path) => {
          const style = getComputedStyle(path)
          return { fill: style.fill, stroke: style.strokeWidth }
        }),
      })),
  }
  probe.remove()
  return result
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

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

const SRGB_COLOR = /color\(srgb ([\d.]+) ([\d.]+) ([\d.]+) \/ ([\d.]+)\)/g
const toRgba = (text) =>
  text.replace(SRGB_COLOR, (_, red, green, blue, alpha) => {
    const channel = (value) => Math.round(Number(value) * CHANNEL_MASK)
    return `rgba(${channel(red)}, ${channel(green)}, ${channel(blue)}, ${alpha})`
  })
const lastShadowLayer = (shadow) => {
  const normalized = toRgba(shadow)
  return normalized.slice(normalized.lastIndexOf('rgba('))
}

function checkTheme(theme, measured) {
  const systemScheme = theme.systemScheme ?? (measured.systemDark ? 'dark' : 'light')
  const column = theme.column ?? systemScheme
  const expected = EXPECTED_BY_THEME[column]
  const label = theme.name
  if (theme.systemScheme) {
    check(label, 'prefers-color-scheme emulado', theme.systemScheme, measured.systemDark ? 'dark' : 'light')
  }
  check(label, 'color-scheme', theme.column ? expected.scheme : SYSTEM_SCHEME, measured.colorScheme)
  check(label, 'body fundo', expected.bg, measured.body.bg)
  check(label, 'body tinta', expected.color, measured.body.color)
  for (const [name, hexLight, hexDark] of TOKENS) {
    const token = measured.tokens[name]
    const value = column === 'light' ? hexLight : hexDark
    check(label, `--color-${name} definido`, true, token.defined)
    check(label, `--color-${name}`, hexToRgb(value), token.value)
  }
  for (const [name, px] of RADII) {
    check(label, `--radius-${name}`, px, measured.radii[name])
  }
  check(label, '--shadow-float', `${expected.shadow} 0px 10px 28px 0px`, toRgba(measured.shadow))
  check(label, 'sombra aplicada na barra (última camada)', `${expected.shadow} 0px 10px 28px 0px`, lastShadowLayer(measured.rail))
  check(label, 'ícones 16 px do trilho encontrados', true, measured.icons.length > 0)
  for (const [index, icon] of measured.icons.entries()) {
    check(label, `ícone ${index + 1} traço 1.4 (atributo)`, '1.4', icon.strokeAttr)
    check(label, `ícone ${index + 1} sem preenchimento (atributo)`, ICON_FILL, icon.fillAttr)
    for (const path of icon.paths) {
      check(label, `ícone ${index + 1} caminho stroke`, ICON_STROKE, path.stroke)
      check(label, `ícone ${index + 1} caminho fill`, ICON_FILL, path.fill)
    }
  }
}

async function main() {
  const socket = await connect()
  send = createClient(socket)
  mkdirSync(OUT_DIR, { recursive: true })
  const initialTheme = await evaluate(`document.documentElement.getAttribute('data-theme')`)
  try {
    for (const theme of THEMES) {
      await send('Emulation.setEmulatedMedia', {
        features: theme.systemScheme ? [{ name: 'prefers-color-scheme', value: theme.systemScheme }] : [],
      })
      await evaluate(theme.set)
      const measured = await evaluate(`(${measurePage})(${JSON.stringify({
        tokens: TOKENS.map(([name]) => name),
        radii: RADII.map(([name]) => name),
        iconSize: ICON_SIZE_PX,
      })})`)
      checkTheme(theme, measured)
      await screenshot(`tokens-${theme.name}`)
    }
  } finally {
    await send('Emulation.setEmulatedMedia', { features: [] })
    await evaluate(
      initialTheme === null
        ? `document.documentElement.removeAttribute('data-theme')`
        : `document.documentElement.dataset.theme = ${JSON.stringify(initialTheme)}`,
    )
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
