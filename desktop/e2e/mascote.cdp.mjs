import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const CDP_PORT = process.env.MASCOTE_CDP_PORT ?? '9222'
const APP_URL = process.env.MASCOTE_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-mascote'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-mascote.md'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const MOUNT_ID = 'mascote-e2e'
const READY_ATTEMPTS = 100
const READY_POLL_MS = 200
const RENDER_WAIT_MS = 120
const CAPTURE_PADDING_PX = 16
const HEAD_ZOOM_SCALE = 3
const SIZE_PX = 64
const SIZE_TOLERANCE_PX = 0.5
const CONTRAST_MIN = 3
const BODY_VIEWBOX = '0 -8 64 88'
const HEAD_VIEWBOX = '0 0 64 64'
const LOOKS = [
  'feliz',
  'piscando',
  'animado',
  'de-costas',
  'trabalhando',
  'precisa-de-voce',
  'tudo-em-dia',
  'erro',
  'pausado',
  'atualizacao-pronta',
]
const CASES = [
  ...LOOKS.map((look) => ({ id: look, look, size: SIZE_PX })),
  { id: 'cabeca-cor', look: 'feliz', head: 'cor', size: SIZE_PX },
  { id: 'cabeca-preto', look: 'feliz', head: 'preto', size: SIZE_PX },
  { id: 'cabeca-cor-2', look: 'feliz', head: 'cor', size: SIZE_PX },
]
const HEAD_CASES = ['cabeca-cor', 'cabeca-preto', 'cabeca-cor-2']
const EXPECTED_PARTS = {
  erro: ['fumaca'],
  'atualizacao-pronta': ['bracos-cima'],
  pausado: ['brasa'],
  'precisa-de-voce': ['aceno'],
}
const THEMES = [
  { id: 'light', nome: 'claro' },
  { id: 'dark', nome: 'escuro' },
]
const CRITERIOS = {
  1: 'look="erro" renderiza corpo curvado com [data-part="fumaca"]',
  2: 'look="atualizacao-pronta" renderiza [data-part="bracos-cima"]',
  3: 'head="cor" usa o gradiente da marca; head="preto" usa currentColor',
  4: 'As 10 looks existem, em 64 px, sem chave faltando no Record',
  5: 'rg "VokiaMascot" em src/features/team não retorna nada',
}
const EVIDENCIA = {
  1: 'mascote-claro.png, mascote-escuro.png (look erro)',
  2: 'mascote-claro.png, mascote-escuro.png (look atualizacao-pronta)',
  3: 'cabecas-claro.png, cabecas-escuro.png',
  4: 'mascote-claro.png, mascote-escuro.png',
  5: 'verificação estática (sistema de arquivos)',
}

const results = []
const observations = []
let send

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function check(criterio, nome, esperado, obtido) {
  const passed = JSON.stringify(esperado) === JSON.stringify(obtido)
  results.push({ criterio, nome, passed, esperado, obtido })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${criterio} | ${nome} | esperado ${JSON.stringify(esperado)} | obtido ${JSON.stringify(obtido)}`)
}

function luminance(rgb) {
  const [r, g, b] = rgb.match(/\d+/g).map((channel) => {
    const value = Number(channel) / 255
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a, b) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (light + 0.05) / (dark + 0.05)
}

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page')
  if (!target) throw new Error(`nenhuma página no CDP (${DEBUG_LIST_URL})`)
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
    if (waiter === undefined) return
    pending.delete(message.id)
    if (message.error) waiter.reject(new Error(message.error.message))
    else waiter.resolve(message.result)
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
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  return result.value
}

const call = (fn, ...args) => evaluate(`(${fn.toString()})(${args.map((arg) => JSON.stringify(arg)).join(', ')})`)

async function openApp() {
  await send('Page.enable')
  await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })
  const navigation = await send('Page.navigate', { url: APP_URL })
  if (navigation.errorText) throw new Error(`falha ao abrir ${APP_URL}: ${navigation.errorText}`)
  for (let attempt = 0; attempt < READY_ATTEMPTS; attempt += 1) {
    const ready = await evaluate(
      `document.readyState === 'complete' && location.href.startsWith(${JSON.stringify(APP_URL)}) && !!document.querySelector('#app')`,
    )
    if (ready) return
    await wait(READY_POLL_MS)
  }
  throw new Error(`app não carregou em ${APP_URL}`)
}

function mountMascots(mountId, cases) {
  const vueUrl = performance
    .getEntriesByType('resource')
    .map((entry) => entry.name)
    .find((name) => /\/node_modules\/\.vite\/deps\/vue\.js/.test(name))
  if (!vueUrl) throw new Error('módulo vue pré-empacotado pelo Vite não encontrado')
  return import(vueUrl).then(async ({ createApp, h }) => {
    const { default: VokiaMascot } = await import('/src/features/brand/VokiaMascot.vue')
    document.querySelector('#app').style.display = 'none'
    const host = document.createElement('main')
    host.id = mountId
    document.body.append(host)
    createApp({
      render: () =>
        h(
          'div',
          { style: 'display:flex;flex-wrap:wrap;gap:24px;padding:24px;background:var(--color-bg);width:1000px' },
          cases.map((item) =>
            h('figure', { 'data-case': item.id, style: 'margin:0;display:flex;flex-direction:column;align-items:center;gap:8px' }, [
              h(VokiaMascot, { look: item.look, size: item.size, head: item.head }),
              h('figcaption', { style: 'font-size:12px;color:var(--color-muted)' }, item.id),
            ]),
          ),
        ),
    }).mount(host)
    return host.querySelectorAll('figure').length
  })
}

async function readData() {
  const brand = await import('/src/features/brand/brandLogo.ts')
  return { gradient: brand.BRAND_GRADIENT }
}

function readMascots(mountId) {
  const grid = document.querySelector(`#${mountId}`).firstElementChild
  const gridBackground = getComputedStyle(grid).backgroundColor
  const allIds = [...grid.querySelectorAll('[id]')].map((el) => el.id)
  const figures = [...grid.querySelectorAll('figure[data-case]')].map((figure) => {
    const svg = figure.querySelector('svg')
    const box = svg.getBoundingClientRect()
    const shapes = [...svg.children]
      .filter((el) => el.tagName !== 'defs')
      .map((el) => {
        const bbox = el.getBBox()
        const style = getComputedStyle(el)
        return {
          tag: el.tagName,
          part: el.getAttribute('data-part'),
          d: el.getAttribute('d'),
          fillAttr: el.getAttribute('fill'),
          fillComputed: style.fill,
          bbox: { top: bbox.y, bottom: bbox.y + bbox.height, height: bbox.height },
        }
      })
    return {
      id: figure.dataset.case,
      width: box.width,
      height: box.height,
      viewBox: svg.getAttribute('viewBox'),
      ariaHidden: svg.getAttribute('aria-hidden'),
      role: svg.getAttribute('role'),
      ariaLabel: svg.getAttribute('aria-label'),
      color: getComputedStyle(svg).color,
      gradientIds: [...svg.querySelectorAll('linearGradient')].map((gradient) => gradient.id),
      gradientStops: [...svg.querySelectorAll('linearGradient stop')].map((stop) => stop.getAttribute('stop-color')),
      shapes,
    }
  })
  return { figures, gridBackground, allIds }
}

function regionOf(mountId, kind, padding) {
  const grid = document.querySelector(`#${mountId}`).firstElementChild
  const figures = [...grid.querySelectorAll('figure[data-case]')].filter((figure) =>
    kind === 'grade' ? true : figure.dataset.case.startsWith('cabeca'),
  )
  const boxes = figures.map((figure) => figure.getBoundingClientRect())
  const left = Math.min(...boxes.map((box) => box.left)) - padding
  const top = Math.min(...boxes.map((box) => box.top)) - padding
  const right = Math.max(...boxes.map((box) => box.right)) + padding
  const bottom = Math.max(...boxes.map((box) => box.bottom)) + padding
  return { x: left + window.scrollX, y: top + window.scrollY, width: right - left, height: bottom - top }
}

async function capture(outDir, file, region, scale) {
  const { data } = await send('Page.captureScreenshot', {
    format: 'png',
    captureBeyondViewport: true,
    clip: { ...region, scale },
  })
  writeFileSync(join(outDir, file), Buffer.from(data, 'base64'))
  return file
}

const bodyShape = (figure) => figure.shapes.filter((shape) => shape.tag === 'path').sort((a, b) => b.bbox.height - a.bbox.height)[0]
const partsOf = (figure) => [...new Set(figure.shapes.map((shape) => shape.part).filter(Boolean))].sort()

function staticChecks() {
  const filesIn = (dir) =>
    readdirSync(dir, { recursive: true })
      .filter((file) => /\.(vue|ts)$/.test(file))
      .map((file) => join(dir, file))
  return {
    teamHits: filesIn('src/features/team')
      .filter((file) => readFileSync(file, 'utf8').includes('VokiaMascot'))
      .map((file) => file.replaceAll('\\', '/')),
    keyframes: filesIn('src/features/brand')
      .filter((file) => readFileSync(file, 'utf8').includes('@keyframes'))
      .map((file) => file.replaceAll('\\', '/')),
  }
}

async function runTheme(theme, outDir, brandGradient) {
  const verify = (criterio, nome, esperado, obtido) => check(criterio, `${theme.nome} · ${nome}`, esperado, obtido)
  await evaluate(`document.documentElement.dataset.theme = ${JSON.stringify(theme.id)}`)
  await wait(RENDER_WAIT_MS)
  const { figures, gridBackground, allIds } = await call(readMascots, MOUNT_ID)
  const byId = Object.fromEntries(figures.map((figure) => [figure.id, figure]))

  verify(4, 'as 10 looks renderizam com formas', LOOKS, LOOKS.filter((look) => byId[look]?.shapes.length > 0))
  verify(
    4,
    'cada look em 64 px (largura e altura)',
    [],
    CASES.filter((item) => Math.abs(byId[item.id].width - SIZE_PX) > SIZE_TOLERANCE_PX || Math.abs(byId[item.id].height - SIZE_PX) > SIZE_TOLERANCE_PX).map((item) => item.id),
  )

  const erro = byId.erro
  const feliz = byId.feliz
  verify(1, 'erro tem [data-part="fumaca"]', true, partsOf(erro).includes('fumaca'))
  verify(1, 'erro: corpo com forma diferente do feliz (curvado)', true, bodyShape(erro).d !== bodyShape(feliz).d)
  verify(1, 'erro: ponta do corpo abaixo da do feliz (curvado)', true, bodyShape(erro).bbox.top > bodyShape(feliz).bbox.top + SIZE_TOLERANCE_PX)
  observations.push(`${theme.nome}, corpo: ponta do feliz em y=${bodyShape(feliz).bbox.top.toFixed(2)}, do erro em y=${bodyShape(erro).bbox.top.toFixed(2)}`)

  verify(2, 'atualizacao-pronta tem [data-part="bracos-cima"]', true, partsOf(byId['atualizacao-pronta']).includes('bracos-cima'))

  const cor = byId['cabeca-cor']
  const preto = byId['cabeca-preto']
  const cor2 = byId['cabeca-cor-2']
  const stopsEsperados = [brandGradient.flame.to, brandGradient.v.from, brandGradient.v.to]
  verify(3, 'head cor: gradiente da marca com as paradas de BRAND_GRADIENT', stopsEsperados, cor.gradientStops)
  const corUrls = cor.shapes.filter((shape) => shape.fillAttr?.startsWith('url(')).map((shape) => shape.fillAttr)
  verify(3, 'head cor: formas preenchidas com o gradiente do próprio mascote', [`url(#${cor.gradientIds[0]})`, `url(#${cor.gradientIds[0]})`], corUrls)
  verify(3, 'head cor: viewBox só cabeça', HEAD_VIEWBOX, cor.viewBox)
  const pretoPaints = preto.shapes.filter((shape) => shape.tag === 'path' && shape.fillAttr !== null && shape.fillAttr !== 'none')
  verify(3, 'head preto: formas preenchidas com currentColor (não #000)', ['currentColor', 'currentColor'], pretoPaints.map((shape) => shape.fillAttr))
  const pretoFill = preto.shapes.find((shape) => shape.fillAttr === 'currentColor').fillComputed
  verify(3, 'head preto: cor computada = cor do texto (currentColor)', preto.color, pretoFill)
  const ratio = contrast(pretoFill, gridBackground)
  observations.push(`${theme.nome}, head preto: contraste com o fundo ${ratio.toFixed(2)}:1`)
  verify(3, 'head preto visível no fundo do tema (contraste ≥ 3:1)', true, ratio >= CONTRAST_MIN)
  verify(3, 'dois head cor têm gradientes com IDs distintos', true, cor.gradientIds[0] !== cor2.gradientIds[0] && cor2.gradientIds.length === 1)
  verify(3, 'cada head cor referencia o gradiente da própria instância', [`url(#${cor2.gradientIds[0]})`, `url(#${cor2.gradientIds[0]})`], cor2.shapes.filter((shape) => shape.fillAttr?.startsWith('url(')).map((shape) => shape.fillAttr))

  verify('formas', 'head só cabeça: nenhuma forma fora de 0..64 (corpo não aparece)', [], HEAD_CASES.flatMap((id) => byId[id].shapes.filter((shape) => shape.bbox.bottom > 64.5 || shape.bbox.top < -0.5).map((shape) => `${id} ${shape.tag}`)))
  verify('formas', 'controle: o feliz (corpo) ultrapassa 64 (o teste acima discrimina)', true, byId.feliz.shapes.some((shape) => shape.bbox.bottom > 64.5))
  verify('formas', 'ids duplicados no mascote (gradientes)', [], allIds.filter((id, index) => allIds.indexOf(id) !== index))
  verify('formas', 'svg decorativo: aria-hidden="true", sem role nem aria-label', [], figures.filter((figure) => figure.ariaHidden !== 'true' || figure.role !== null || figure.ariaLabel !== null).map((figure) => figure.id))
  verify(4, 'viewBox do corpo nas looks de corpo', [BODY_VIEWBOX], [...new Set(LOOKS.map((look) => byId[look].viewBox))])

  for (const item of CASES) {
    const parts = partsOf(byId[item.id])
    const expected = EXPECTED_PARTS[item.id] ?? []
    verify('partes', `data-part de ${item.id}`, expected, parts)
  }
  verify('partes', 'pausado sem pupilas (olhos fechados)', 0, byId.pausado.shapes.filter((shape) => shape.tag === 'circle' && shape.fillAttr === '#1c1c21').length)
  verify('partes', 'controle: feliz tem 2 pupilas (olhos abertos)', 2, byId.feliz.shapes.filter((shape) => shape.tag === 'circle' && shape.fillAttr === '#1c1c21').length)

  await capture(outDir, `mascote-${theme.nome}.png`, await call(regionOf, MOUNT_ID, 'grade', CAPTURE_PADDING_PX), 1)
  await capture(outDir, `cabecas-${theme.nome}.png`, await call(regionOf, MOUNT_ID, 'cabecas', CAPTURE_PADDING_PX), HEAD_ZOOM_SCALE)
  writeFileSync(join(outDir, `inspecao-${theme.nome}.json`), JSON.stringify(figures, null, 2))
}

function renderResult(startedAt, browserVersion, failed) {
  const lines = [
    '# Resultado · Etapa 4 · Mascote da Vokia (031)',
    '',
    `Gerado por \`e2e/mascote.cdp.mjs\` em ${startedAt}. Ambiente: Vite dev em \`${APP_URL}\` e ${browserVersion} via CDP, viewport ${VIEWPORT.width}x${VIEWPORT.height}. Temas: \`data-theme\` claro e escuro.`,
    '',
    '## Critérios de aceite',
    '',
    '| # | Critério | Verificações | Resultado | Evidência |',
    '|---|---|---|---|---|',
  ]
  for (const [criterio, texto] of Object.entries(CRITERIOS)) {
    const rows = results.filter((result) => String(result.criterio) === criterio)
    const passed = rows.filter((result) => result.passed).length
    lines.push(`| ${criterio} | ${texto} | ${passed} de ${rows.length} | ${passed === rows.length ? 'PASSOU' : 'FALHOU'} | ${EVIDENCIA[criterio]} |`)
  }
  for (const [title, key] of [
    ['Partes obrigatórias (data-part)', 'partes'],
    ['Formas de falha (Tester)', 'formas'],
  ]) {
    const rows = results.filter((result) => result.criterio === key)
    lines.push('', `## ${title}`, '')
    for (const row of rows) lines.push(`- ${row.passed ? 'PASSOU' : 'FALHOU'} · ${row.nome} · esperado ${JSON.stringify(row.esperado)} · obtido ${JSON.stringify(row.obtido)}`)
  }
  lines.push('', '## Observações (não entram no veredito)', '')
  for (const observation of observations) lines.push(`- ${observation}`)
  lines.push('', '## Falhas', '')
  if (failed.length === 0) lines.push('Nenhuma.')
  for (const result of failed) {
    lines.push(`- c${result.criterio} · ${result.nome}`)
    lines.push(`  - esperado: ${JSON.stringify(result.esperado).slice(0, 300)}`)
    lines.push(`  - obtido: ${JSON.stringify(result.obtido).slice(0, 300)}`)
  }
  lines.push('', `Total: ${results.length - failed.length} de ${results.length} verificações PASSOU.`, '')
  return lines.join('\n')
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const { Browser: browserVersion } = await (await fetch(DEBUG_VERSION_URL)).json()
  const startedAt = new Date().toISOString()
  const statics = staticChecks()
  check(5, 'VokiaMascot ausente de src/features/team', [], statics.teamHits)
  check('formas', 'sem @keyframes em src/features/brand (animações fora desta etapa)', [], statics.keyframes)
  const socket = await connect()
  send = createClient(socket)
  try {
    await openApp()
    const mounted = await call(mountMascots, MOUNT_ID, CASES)
    check(4, 'cases montados = 10 looks + 3 cabeças', CASES.length, mounted)
    const { gradient } = await call(readData)
    for (const theme of THEMES) await runTheme(theme, OUT_DIR, gradient)
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed)
  writeFileSync(RESULT_PATH, renderResult(startedAt, browserVersion, failed))
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
