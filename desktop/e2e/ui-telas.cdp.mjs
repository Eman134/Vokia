// Validação visual E2E (Etapa 10): fotografa cada página de PAGE_VIEWS nos temas claro e escuro, com hover e seleção de botões.
// Uso (via ui-telas-rodar.sh): node e2e/ui-telas.cdp.mjs <pre|run|post|report> <fake>
// Falha em: erro ao abrir a página, rolagem horizontal, aria-disabled="true" sem comportamento e box-shadow com blur > 0 fora da lista permitida.
// Contraste, corte de texto e hover/seleção sem diferença visual entram como achados em achados-ui.json (revisão humana), sem derrubar o script.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { createCdp, sleep, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-ui'
const SHOTS_DIR = resolve('e2e/evidencias-ui')
const FINDINGS_PATH = join(SHOTS_DIR, 'achados-ui.json')
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eui'
const VIEWPORT = { width: 1440, height: 900 }
const THEMES = [['claro', 'light'], ['escuro', 'dark']]
const PAGES = [
  ['conversas', 'Conversas'],
  ['backlog', 'Backlog'],
  ['canvas', 'Artefatos'],
  ['agentes', 'Agentes'],
  ['projetos', 'Projetos'],
  ['config', 'Configurações'],
  ['skills', 'Skills'],
  ['memoria', 'Memória'],
  ['mapa', 'Mapa'],
  ['novo-projeto', 'Novo projeto'],
  ['onboarding', 'Onboarding'],
]
const SETTLE_MS = 500
const HOVER_SETTLE_MS = 250
const MAX_HOVER_BUTTONS = 6
const MIN_TEXT_CONTRAST = 4.5
const MIN_LARGE_TEXT_CONTRAST = 3
const LARGE_TEXT_PX = 24
const LARGE_BOLD_TEXT_PX = 18.66
const BOLD_WEIGHT = 700
const MAX_FINDINGS_PER_KIND = 12
// Sombras com blur permitidas: só o token --shadow-seg (segmented control). O resto do caderno usa sombra de papel sem blur.
const ALLOWED_BLUR_SHADOWS = ['0px 1px 2px 0px']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: join(OUT_DIR, 'RESULTADO-ui.md'),
  title: 'Validação visual E2E das telas (claro e escuro)',
  scriptName: 'ui-telas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/ui-telas-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, waitForAppMount } = cdp
const NAVIGATION = STORE('navigation')
const findings = []

const note = (page, theme, kind, detail) => findings.push({ page, theme, kind, detail })

async function shot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(SHOTS_DIR, name), Buffer.from(data, 'base64'))
}

async function moveMouse(x, y) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y })
  await sleep(HOVER_SETTLE_MS)
}

const AUDIT_JS = `(() => {
  const ALLOWED = ${JSON.stringify(ALLOWED_BLUR_SHADOWS)}
  const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  canvas.canvas.width = 1
  canvas.canvas.height = 1
  const rgba = (color) => {
    canvas.clearRect(0, 0, 1, 1)
    canvas.fillStyle = '#000'
    canvas.fillStyle = color
    canvas.fillRect(0, 0, 1, 1)
    const [r, g, b, a] = canvas.getImageData(0, 0, 1, 1).data
    return { r, g, b, a: a / 255 }
  }
  const over = (top, bottom) => ({
    r: top.r * top.a + bottom.r * (1 - top.a),
    g: top.g * top.a + bottom.g * (1 - top.a),
    b: top.b * top.a + bottom.b * (1 - top.a),
    a: 1,
  })
  const luminance = ({ r, g, b }) => {
    const channel = (value) => { const v = value / 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4 }
    return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
  }
  const ratio = (a, b) => { const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x); return (hi + 0.05) / (lo + 0.05) }
  const backdrop = (element) => {
    const layers = []
    for (let node = element; node; node = node.parentElement) {
      const color = rgba(getComputedStyle(node).backgroundColor)
      if (color.a > 0) layers.push(color)
      if (color.a === 1) break
    }
    return layers.reverse().reduce((below, layer) => over(layer, below), { r: 255, g: 255, b: 255, a: 1 })
  }
  const visible = (element) => {
    const box = element.getBoundingClientRect()
    const style = getComputedStyle(element)
    return box.width > 0 && box.height > 0 && style.visibility !== 'hidden' && style.display !== 'none' && Number(style.opacity) > 0
  }
  const label = (element) => {
    const id = element.id ? '#' + element.id : ''
    const testId = element.dataset?.testid ? '[data-testid=' + element.dataset.testid + ']' : ''
    const classes = typeof element.className === 'string' ? element.className.trim().split(/\\s+/).slice(0, 3).join('.') : ''
    return element.tagName.toLowerCase() + id + testId + (classes ? '.' + classes : '')
  }
  const all = [...document.querySelectorAll('body *')].filter(visible)
  const blurShadows = []
  const lowContrast = []
  const clipped = []
  const ariaDisabled = []
  for (const element of all) {
    const style = getComputedStyle(element)
    if (style.boxShadow !== 'none') {
      const layers = style.boxShadow.split(/,(?![^(]*\\))/).map((part) => part.trim())
      for (const layer of layers) {
        const lengths = layer.replace(/rgba?\\([^)]*\\)|color\\([^)]*\\)|oklch\\([^)]*\\)|oklab\\([^)]*\\)/g, '').trim().split(/\\s+/).filter((part) => /^-?[0-9.]+px$/.test(part)).map(parseFloat)
        const blur = lengths[2] ?? 0
        if (blur > 0 && !ALLOWED.some((allowed) => layer.includes(allowed))) blurShadows.push({ element: label(element), shadow: layer })
      }
    }
    const ownText = [...element.childNodes].some((child) => child.nodeType === Node.TEXT_NODE && child.textContent.trim().length > 0)
    if (ownText) {
      const size = parseFloat(style.fontSize)
      const large = size >= ${LARGE_TEXT_PX} || (size >= ${LARGE_BOLD_TEXT_PX} && Number(style.fontWeight) >= ${BOLD_WEIGHT})
      const foreground = rgba(style.color)
      const background = backdrop(element)
      const effective = foreground.a < 1 ? over(foreground, background) : foreground
      const contrast = ratio(effective, background)
      if (contrast < (large ? ${MIN_LARGE_TEXT_CONTRAST} : ${MIN_TEXT_CONTRAST})) {
        lowContrast.push({ element: label(element), text: element.textContent.trim().slice(0, 40), contrast: Math.round(contrast * 100) / 100, size })
      }
      const clips = element.scrollWidth > element.clientWidth + 1 && ['hidden', 'clip'].includes(style.overflowX) && style.textOverflow !== 'ellipsis'
      if (clips) clipped.push({ element: label(element), text: element.textContent.trim().slice(0, 40), scrollWidth: element.scrollWidth, clientWidth: element.clientWidth })
    }
    if (element.getAttribute('aria-disabled') === 'true') {
      const controls = element.matches('button, input, select, textarea') ? [element] : [...element.querySelectorAll('button, input, select, textarea')]
      const native = controls.length > 0 && controls.every((control) => control.disabled)
      ariaDisabled.push({ element: label(element), native, text: element.textContent.trim().slice(0, 30), hasHref: element.hasAttribute('href'), tabindex: element.getAttribute('tabindex') })
    }
  }
  return {
    overflowX: document.documentElement.scrollWidth - innerWidth,
    blurShadows,
    lowContrast,
    clipped,
    ariaDisabled,
  }
})()`

const BUTTONS_JS = `(() => {
  const rail = document.querySelector('nav[aria-label="Workspace"]')?.parentElement
  return [...document.querySelectorAll('button:not([disabled]), [role="tab"], a[href]')]
    .filter((element) => {
      const box = element.getBoundingClientRect()
      return box.width > 8 && box.height > 8 && box.top >= 0 && box.bottom <= innerHeight && !(rail && rail.contains(element)) && getComputedStyle(element).visibility !== 'hidden'
    })
    .slice(0, ${MAX_HOVER_BUTTONS})
    .map((element, index) => { element.dataset.uiProbe = String(index); const box = element.getBoundingClientRect(); return { index, x: box.left + box.width / 2, y: box.top + box.height / 2, text: (element.getAttribute('aria-label') ?? element.textContent).trim().slice(0, 30), cursor: getComputedStyle(element).cursor } })
})()`

const STYLE_OF_PROBE = (index) => `(() => { const element = document.querySelector('[data-ui-probe="${index}"]'); if (!element) return null; const s = getComputedStyle(element); return [s.backgroundColor, s.color, s.borderColor, s.boxShadow, s.textDecorationLine, s.transform, s.opacity, s.outlineStyle].join('|') })()`

const SELECTED_JS = `(() => [...document.querySelectorAll('[aria-selected="true"], [aria-current="page"], [aria-pressed="true"], [aria-checked="true"]')].filter((element) => element.getBoundingClientRect().width > 0).slice(0, 8).map((element) => {
  const peers = [...element.parentElement.children].filter((peer) => peer !== element)
  const pick = (node) => { const s = getComputedStyle(node); return [s.backgroundColor, s.color, s.borderColor, s.boxShadow, s.fontWeight, s.textDecorationLine].join('|') }
  return { text: (element.getAttribute('aria-label') ?? element.textContent).trim().slice(0, 30), peers: peers.length, distinct: peers.length === 0 || peers.every((peer) => pick(peer) !== pick(element)), role: element.getAttribute('role') ?? element.tagName.toLowerCase() }
}))()`

async function hoverProbes(pageId, themeName) {
  const buttons = await evaluate(BUTTONS_JS)
  let shotTaken = false
  for (const button of buttons) {
    await moveMouse(5, 5)
    const before = await evaluate(STYLE_OF_PROBE(button.index))
    await moveMouse(button.x, button.y)
    const during = await evaluate(STYLE_OF_PROBE(button.index))
    if (before === null || during === null) {
      note(pageId, themeName, 'controle-sumiu-no-hover', { text: button.text })
      continue
    }
    if (before === during) note(pageId, themeName, 'hover-sem-mudanca', { text: button.text, cursor: button.cursor })
    if (button.cursor !== 'pointer' && button.cursor !== 'default') note(pageId, themeName, 'cursor-inesperado', { text: button.text, cursor: button.cursor })
    if (!shotTaken) {
      await shot(`${pageId}-${themeName}-hover.png`)
      shotTaken = true
    }
  }
  await moveMouse(5, 5)
  return buttons.length
}

async function selectedProbes(pageId, themeName) {
  const selected = await evaluate(SELECTED_JS)
  for (const item of selected) if (!item.distinct) note(pageId, themeName, 'selecao-sem-diferenca', item)
  if (selected.length > 0) await shot(`${pageId}-${themeName}-selecionado.png`)
  return selected.length
}

async function auditPage(pageId, label, themeName, theme) {
  await evaluate(`document.documentElement.dataset.theme = '${theme}'`)
  await evaluate(`${NAVIGATION}.goTo('${pageId}')`)
  await sleep(SETTLE_MS)
  const arrived = await evaluate(`${NAVIGATION}.page`)
  check(`${label} (${themeName}): a navegação chega na página ${pageId}`, arrived === pageId, arrived)
  await shot(`${pageId}-${themeName}.png`)
  const audit = await evaluate(AUDIT_JS)
  check(`${label} (${themeName}): sem rolagem horizontal da página`, audit.overflowX <= 0, audit.overflowX)
  check(`${label} (${themeName}): nenhum box-shadow com blur > 0 fora da lista permitida`, audit.blurShadows.length === 0, audit.blurShadows.slice(0, 5))
  const dead = audit.ariaDisabled.filter((item) => !item.native && item.tabindex !== '-1' && !item.hasHref)
  check(`${label} (${themeName}): aria-disabled="true" só em controle realmente inerte`, dead.length === 0, dead.slice(0, 5))
  for (const item of audit.lowContrast.slice(0, MAX_FINDINGS_PER_KIND)) note(pageId, themeName, 'contraste-baixo', item)
  for (const item of audit.clipped.slice(0, MAX_FINDINGS_PER_KIND)) note(pageId, themeName, 'texto-cortado', item)
  const hovered = await hoverProbes(pageId, themeName)
  const selected = await selectedProbes(pageId, themeName)
  console.log(`  ${pageId}/${themeName}: ${hovered} botões em hover, ${selected} controles selecionados, ${audit.lowContrast.length} contrastes baixos, ${audit.clipped.length} cortes`)
}

async function run() {
  mkdirSync(SHOTS_DIR, { recursive: true })
  await selectBaseProject(evaluate)
  await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })
  await send('Emulation.setEmulatedMedia', { media: '', features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] })
  for (const [pageId, label] of PAGES) {
    for (const [themeName, theme] of THEMES) {
      try {
        await auditPage(pageId, label, themeName, theme)
      } catch (error) {
        check(`${label} (${themeName}): a página abre e é auditada sem erro`, false, String(error.message ?? error))
      }
    }
  }
  await evaluate(`document.documentElement.dataset.theme = 'light'`)
  writeFileSync(FINDINGS_PATH, `${JSON.stringify(findings, null, 2)}\n`)
  const shots = PAGES.length * THEMES.length
  check(`roteiro gerou as ${shots} capturas base (páginas × temas)`, true, shots)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') return resetDataDir()
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
