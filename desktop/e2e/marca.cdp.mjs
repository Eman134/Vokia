import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-marca'
const SETTLE_MS = 400
const VIEWPORT = { width: 1440, height: 900 }
const RAIL_LOGO_SIZE = 24
const RAIL_BOX_SIZE = 40
const VARIANTS = ['cheio', 'contorno', 'gota', 'cor']
const SIZES = [64, 32, 16]
const THEMES = ['light', 'dark']
const SIGNATURE_LOGO_SIZE = { horizontal: 32, vertical: 48 }
const SIGNATURE_CLEAR_UNITS = 4
const LOGO_VIEWBOX = 64
const EXPECTED_PATH_COUNT = { cheio: 3, contorno: 2, gota: 2, cor: 3 }
const RAIL_LOGO_SELECTOR = 'a[aria-label="Vokia, início"]'
const TOGGLE_LABELS = ['Expandir menu', 'Recolher menu']

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
let send

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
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

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

// Roda dentro da página: monta cada variação no Vue do app, nos dois temas e nos tamanhos da nota.
async function pageMatrix({ variants, sizes, themes, expectedPathCount }) {
  const vue = await import('/node_modules/.vite/deps/vue.js')
  const { default: VokiaLogo } = await import('/src/features/brand/VokiaLogo.vue')
  const constants = await import('/src/features/brand/brandLogo.ts')
  const expectedPaths = {
    cheio: [constants.LOGO_V_PATH, constants.LOGO_FLAME_PATH, constants.LOGO_FLAME_CUT_PATH],
    contorno: [constants.LOGO_V_PATH, constants.LOGO_FLAME_PATH],
    gota: [constants.LOGO_DROP_PATH, constants.LOGO_DROP_CUT_PATH],
    cor: [constants.LOGO_V_PATH, constants.LOGO_FLAME_PATH, constants.LOGO_FLAME_CORE_PATH],
  }
  const originalTheme = document.documentElement.dataset.theme
  const cells = []
  for (const theme of themes) {
    document.documentElement.dataset.theme = theme
    for (const variant of variants) {
      for (const size of sizes) {
        const host = document.createElement('div')
        host.style.cssText = 'position:fixed;left:0;top:0;padding:8px;color:var(--color-ink);background:var(--color-bg)'
        document.body.append(host)
        const app = vue.createApp({ render: () => vue.h(VokiaLogo, { variant, size }) })
        app.mount(host)
        await new Promise((resolve) => requestAnimationFrame(() => resolve()))
        const svg = host.querySelector('svg')
        const paths = [...svg.querySelectorAll('path')]
        const rect = svg.getBoundingClientRect()
        const first = getComputedStyle(paths[0])
        cells.push({
          theme,
          variant,
          size,
          width: svg.getAttribute('width'),
          height: svg.getAttribute('height'),
          dataVariant: svg.getAttribute('data-variant'),
          pathCount: paths.length,
          expectedPathCount: expectedPathCount[variant],
          pathsMatch: JSON.stringify(paths.map((p) => p.getAttribute('d'))) === JSON.stringify(expectedPaths[variant]),
          renderedWidth: rect.width,
          renderedHeight: rect.height,
          hostColor: getComputedStyle(host).color,
          firstPathFill: first.fill,
          firstPathStroke: first.stroke,
          firstPathStrokeWidth: first.strokeWidth,
        })
        app.unmount()
        host.remove()
      }
    }
  }
  document.documentElement.dataset.theme = originalTheme
  return cells
}

// Roda dentro da página: dois logos "cor" na mesma página não podem repetir IDs de gradiente.
// sameApp: os dois logos no mesmo app Vue (caso da Vokia); senão, dois apps separados.
async function pageGradientIds({ sameApp }) {
  const vue = await import('/node_modules/.vite/deps/vue.js')
  const { default: VokiaLogo } = await import('/src/features/brand/VokiaLogo.vue')
  const logo = () => vue.h(VokiaLogo, { variant: 'cor', size: 64 })
  let hosts
  let apps
  if (sameApp) {
    const host = document.createElement('div')
    document.body.append(host)
    const app = vue.createApp({ render: () => vue.h('div', [logo(), logo()]) })
    app.mount(host)
    hosts = [host]
    apps = [app]
  } else {
    hosts = [document.createElement('div'), document.createElement('div')]
    apps = hosts.map((host) => {
      document.body.append(host)
      const app = vue.createApp({ render: logo })
      app.mount(host)
      return app
    })
  }
  await new Promise((resolve) => requestAnimationFrame(() => resolve()))
  const ids = [...document.querySelectorAll('linearGradient')].map((gradient) => gradient.id)
  const references = [...document.querySelectorAll('svg path')]
    .map((path) => getComputedStyle(path).fill)
    .filter((fill) => fill.startsWith('url('))
  const unresolved = references.filter((fill) => {
    const id = fill.replace(/^url\("?#/, '').replace(/"?\)$/, '')
    return document.getElementById(id) === null
  })
  let afterFirstUnmount = null
  if (sameApp) {
    apps[0].unmount()
    hosts[0].remove()
  } else {
    apps[0].unmount()
    hosts[0].remove()
    const survivorFill = getComputedStyle(hosts[1].querySelector('svg path')).fill
    const gradient = document.getElementById(survivorFill.replace(/^url\("?#/, '').replace(/"?\)$/, ''))
    afterFirstUnmount = { survivorFill, resolves: gradient !== null, stops: gradient ? gradient.querySelectorAll('stop').length : 0 }
    apps[1].unmount()
    hosts[1].remove()
  }
  return { ids, uniqueIds: new Set(ids).size === ids.length, referenceCount: references.length, unresolvedCount: unresolved.length, afterFirstUnmount }
}

// Roda dentro da página: assinatura horizontal e vertical, claro e sobre fundo escuro.
async function pageSignature({ combos }) {
  const vue = await import('/node_modules/.vite/deps/vue.js')
  const { default: VokiaSignature } = await import('/src/features/brand/VokiaSignature.vue')
  const out = []
  for (const combo of combos) {
    const host = document.createElement('div')
    document.body.append(host)
    const app = vue.createApp({ render: () => vue.h(VokiaSignature, { orientation: combo.orientation, onDark: combo.onDark }) })
    app.mount(host)
    await new Promise((resolve) => requestAnimationFrame(() => resolve()))
    const root = host.firstElementChild
    const svg = root.querySelector('svg')
    const word = [...root.querySelectorAll('span')].find((span) => span.textContent.trim() === 'Vokia')
    out.push({
      orientation: combo.orientation,
      onDark: combo.onDark,
      svgWidth: svg.getAttribute('width'),
      dataVariant: svg.getAttribute('data-variant'),
      padding: root.style.padding,
      wordClass: word?.className ?? null,
      text: word?.textContent.trim() ?? null,
    })
    app.unmount()
    host.remove()
  }
  return out
}

async function main() {
  const socket = await connect()
  send = createClient(socket)
  mkdirSync(OUT_DIR, { recursive: true })
  try {
    await send('Page.enable')
    await send('Emulation.setDeviceMetricsOverride', { width: VIEWPORT.width, height: VIEWPORT.height, deviceScaleFactor: 1, mobile: false })
    await wait(SETTLE_MS)

    // Critério 1: matriz de variações em 64/32/16 nos dois temas.
    const cells = await evaluate(`(${pageMatrix.toString()})(${JSON.stringify({ variants: VARIANTS, sizes: SIZES, themes: THEMES, expectedPathCount: EXPECTED_PATH_COUNT })})`)
    writeFileSync(join(OUT_DIR, 'matriz.json'), JSON.stringify(cells, null, 2))
    for (const cell of cells) {
      const id = `1 ${cell.theme} ${cell.variant} ${cell.size}px`
      check('1', `${id} · largura/altura = ${cell.size} e data-variant`, cell.width === String(cell.size) && cell.height === String(cell.size) && cell.dataVariant === cell.variant, cell)
      check('1', `${id} · nº de paths e d dos paths corretos`, cell.pathCount === cell.expectedPathCount && cell.pathsMatch, { pathCount: cell.pathCount, pathsMatch: cell.pathsMatch })
      check('1', `${id} · renderiza na caixa ${cell.size} px`, Math.round(cell.renderedWidth) === cell.size, cell.renderedWidth)
      if (cell.variant !== 'cor') {
        const inherited = cell.variant === 'contorno' ? cell.firstPathStroke : cell.firstPathFill
        check('1', `${id} · currentColor herda a cor do texto (tema ${cell.theme})`, inherited === cell.hostColor, { inherited, hostColor: cell.hostColor })
      }
    }
    const sixteenOutline = cells.find((cell) => cell.theme === 'light' && cell.variant === 'contorno' && cell.size === 16)
    check('1', 'contorno em 16 px: traço renderizado (observação de legibilidade)', sixteenOutline !== undefined, sixteenOutline && { strokeWidthViewBox: sixteenOutline.firstPathStrokeWidth, renderedPx: (3 * 16) / LOGO_VIEWBOX })

    // Critério 1 (IDs): gradientes únicos com duas instâncias de "cor".
    const sameApp = await evaluate(`(${pageGradientIds.toString()})(${JSON.stringify({ sameApp: true })})`)
    check('1', 'dois logos "cor" no mesmo app têm IDs de gradiente únicos', sameApp.uniqueIds && sameApp.ids.length === 4, sameApp)
    check('1', 'referências url(#id) do mesmo app resolvem', sameApp.unresolvedCount === 0, sameApp)
    const separateApps = await evaluate(`(${pageGradientIds.toString()})(${JSON.stringify({ sameApp: false })})`)
    writeFileSync(join(OUT_DIR, 'ids-apps-separados.json'), JSON.stringify(separateApps, null, 2))
    check('1 (forma de falha)', 'dois apps Vue separados na mesma página: IDs de gradiente únicos', separateApps.uniqueIds, separateApps)
    check('1 (forma de falha)', 'com dois apps separados, desmontar o primeiro não deixa o logo restante sem gradiente', separateApps.afterFirstUnmount?.resolves === true && separateApps.afterFirstUnmount?.stops === 2, separateApps.afterFirstUnmount)

    // Critério 4: assinatura horizontal e vertical, claro e sobre fundo escuro.
    const combos = [
      { orientation: 'horizontal', onDark: false },
      { orientation: 'horizontal', onDark: true },
      { orientation: 'vertical', onDark: false },
      { orientation: 'vertical', onDark: true },
    ]
    const signatures = await evaluate(`(${pageSignature.toString()})(${JSON.stringify({ combos })})`)
    writeFileSync(join(OUT_DIR, 'assinatura.json'), JSON.stringify(signatures, null, 2))
    for (const sig of signatures) {
      const id = `4 ${sig.orientation} ${sig.onDark ? 'escuro' : 'claro'}`
      const size = SIGNATURE_LOGO_SIZE[sig.orientation]
      const clear = `${(size * SIGNATURE_CLEAR_UNITS) / LOGO_VIEWBOX}px`
      check('4', `${id} · logo ${size} px`, sig.svgWidth === String(size), sig.svgWidth)
      check('4', `${id} · texto "Vokia"`, sig.text === 'Vokia', sig.text)
      check('4', `${id} · variação ${sig.onDark ? 'cor' : 'cheio'}`, sig.dataVariant === (sig.onDark ? 'cor' : 'cheio'), sig.dataVariant)
      check('4', `${id} · texto ${sig.onDark ? 'text-bg' : 'text-ink'}`, sig.wordClass.includes(sig.onDark ? 'text-bg' : 'text-ink'), sig.wordClass)
      check('4', `${id} · área livre ${clear}`, sig.padding === clear, sig.padding)
    }

    // Critério 5: logo do trilho 24 px dentro da caixa de 40 px, sem movimento ao alternar o modo.
    await screenshot('marca-trilho-claro-recolhido')
    const rail = async () =>
      evaluate(`(() => {
        const link = document.querySelector('${RAIL_LOGO_SELECTOR}')
        const svg = link.querySelector('svg')
        const column = link.closest('div.relative.shrink-0')
        const c = column.getBoundingClientRect()
        const a = link.getBoundingClientRect()
        const s = svg.getBoundingClientRect()
        const linkStyle = getComputedStyle(link)
        const cut = svg.querySelectorAll('path')[2]
        return {
          boxX: a.left - c.left, boxY: a.top - c.top, boxW: a.width, boxH: a.height,
          svgX: s.left - c.left, svgY: s.top - c.top, svgW: s.width, svgH: s.height,
          dataVariant: svg.getAttribute('data-variant'),
          linkColor: linkStyle.color, linkBg: linkStyle.backgroundColor,
          vFill: getComputedStyle(svg.querySelectorAll('path')[0]).fill,
          cutFill: cut ? getComputedStyle(cut).fill : null,
          href: link.getAttribute('href'),
        }
      })()`)
    const collapsed = await rail()
    check('5', 'trilho recolhido: logo SVG 24 px dentro de caixa 40 px', collapsed.svgW === RAIL_LOGO_SIZE && collapsed.boxW === RAIL_BOX_SIZE, { svg: collapsed.svgW, box: collapsed.boxW })
    check('5', 'trilho recolhido: logo na posição x 24 (padding do rail)', Math.round(collapsed.boxX) === 24, collapsed.boxX)
    check('5', 'logo do trilho é variação cheio, sem href', collapsed.dataVariant === 'cheio' && collapsed.href === null, { dataVariant: collapsed.dataVariant, href: collapsed.href })
    check('5', 'V do logo com a cor de texto do tile (bg)', collapsed.vFill === collapsed.linkColor, { vFill: collapsed.vFill, linkColor: collapsed.linkColor })
    check('5', 'recorte da chama com a cor do fundo do tile', collapsed.cutFill === collapsed.linkBg, { cutFill: collapsed.cutFill, linkBg: collapsed.linkBg })

    await clickElement(`button[aria-label="${TOGGLE_LABELS[0]}"]`)
    await wait(SETTLE_MS * 3)
    const expanded = await rail()
    check('5', 'expandido: logo do trilho não muda de posição (x e y)', Math.abs(expanded.boxX - collapsed.boxX) <= 0.5 && Math.abs(expanded.boxY - collapsed.boxY) <= 0.5, { collapsed: [collapsed.boxX, collapsed.boxY], expanded: [expanded.boxX, expanded.boxY] })
    check('5', 'expandido: SVG do logo mantém 24 px', expanded.svgW === RAIL_LOGO_SIZE, expanded.svgW)
    await screenshot('marca-trilho-claro-expandido')

    await clickElement(`button[aria-label="${TOGGLE_LABELS[1]}"]`)
    await wait(SETTLE_MS * 3)
    const back = await rail()
    check('5', 'recolhido de novo: logo volta à mesma posição', Math.abs(back.boxX - collapsed.boxX) <= 0.5 && Math.abs(back.boxY - collapsed.boxY) <= 0.5, { collapsed: [collapsed.boxX, collapsed.boxY], back: [back.boxX, back.boxY] })

    await send('Runtime.evaluate', { expression: `document.documentElement.dataset.theme = 'dark'` })
    await wait(SETTLE_MS)
    const dark = await rail()
    check('5', 'tema escuro: V e recorte seguem as cores do tile', dark.vFill === dark.linkColor && dark.cutFill === dark.linkBg, { vFill: dark.vFill, linkColor: dark.linkColor, cutFill: dark.cutFill, linkBg: dark.linkBg })
    await screenshot('marca-trilho-escuro-recolhido')
    await send('Runtime.evaluate', { expression: `document.documentElement.dataset.theme = 'light'` })
    await wait(SETTLE_MS)
  } finally {
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify(results, null, 2))
  for (const result of results) {
    console.log(`${result.passed ? 'PASSOU' : 'FALHOU'} | ${result.scenario} | ${result.name} | ${JSON.stringify(result.detail)}`)
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
