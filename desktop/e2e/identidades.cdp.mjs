import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const CDP_PORT = process.env.IDENTIDADES_CDP_PORT ?? '9222'
const APP_URL = process.env.IDENTIDADES_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-identidades'
const RESULT_PATH = process.argv[3] ?? 'e2e/RESULTADO-identidades.md'
const DEBUG_VERSION_URL = `http://127.0.0.1:${CDP_PORT}/json/version`
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const MOUNT_ID = 'identidades-e2e'
const ALL = 'todos'
const READY_ATTEMPTS = 100
const READY_POLL_MS = 200
const RENDER_WAIT_MS = 80
const CAPTURE_PADDING_PX = 12
const SIZE_SCALE_ZOOM = 4
const COMPARE_SIZES = [64, 32, 20, 16]
const ZOOM_SIZE_PX = 16
const FILTER_LABELS = { recurso: 'Recurso', estilo: 'Estilo', paleta: 'Paleta' }
const FILTER_KEYS = Object.keys(FILTER_LABELS)
const EXPECTED_FAMILIES = [
  'Gotas',
  'Cristais',
  'Autômatos',
  'Máscaras',
  'Espíritos',
  'Formas',
  'Elementos',
  'Objetos vivos',
  'Pixel e low-poly',
  'Minerais e joias',
]
const EXPECTED_STATES = ['executando', 'esperando', 'concluido', 'falha', 'pausado']
const EXPECTED_MARKS = { executando: '▶', esperando: '⋯', concluido: '✓', falha: '✕', pausado: '❚❚' }
const STATE_TOKEN = { executando: 'ok', esperando: 'warn', concluido: 'ok', falha: 'danger', pausado: 'muted' }
const BACKGROUND_NAMES = ['claro', 'escuro']
const THEMES = [
  {
    id: 'light',
    nome: 'claro',
    tokens: {
      surface: 'rgb(255, 255, 255)',
      ink: 'rgb(28, 28, 33)',
      'accent-ink': 'rgb(255, 255, 255)',
      ok: 'rgb(47, 158, 91)',
      warn: 'rgb(224, 123, 36)',
      danger: 'rgb(207, 74, 60)',
      muted: 'rgb(107, 107, 118)',
    },
  },
  {
    id: 'dark',
    nome: 'escuro',
    tokens: {
      surface: 'rgb(26, 26, 30)',
      ink: 'rgb(236, 236, 240)',
      'accent-ink': 'rgb(18, 18, 20)',
      ok: 'rgb(95, 208, 142)',
      warn: 'rgb(255, 162, 87)',
      danger: 'rgb(255, 127, 112)',
      muted: 'rgb(161, 161, 172)',
    },
  },
]
const CRITERIOS = {
  1: 'Lista as 10 famílias do critério 1 da 032, nessa ordem',
  2: 'Cada conceito mostra os 5 estados',
  3: 'Filtros Recurso, Estilo e Paleta aparecem, filtram em E e "Limpar" restaura',
  4: 'Comparação mostra 64, 32, 20 e 16 em fundo claro e escuro',
  5: 'Estado "falha" aparece também em marca além da cor',
}
const EVIDENCIA = {
  1: 'inspecao-claro.json, inspecao-escuro.json',
  2: 'inspecao-claro.json, inspecao-escuro.json',
  3: 'inspecao-claro.json, inspecao-escuro.json, claro-biblioteca.png, escuro-biblioteca.png',
  4: 'claro-comparacao.png, escuro-comparacao.png, claro-16px-fundo-*.png, escuro-16px-fundo-*.png',
  5: 'inspecao-*.json (marcas), claro-16px-fundo-*.png, escuro-16px-fundo-*.png',
}

const MARK_MIN_SIZE_PX = 8
const MARK_MIN_FONT_PX = 7
const CONTRAST_MIN = 3
const SIZE_TOLERANCE_PX = 0.5
const results = []
const observations = []
const pendencias = []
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

async function mountLibrary(mountId) {
  const vueUrl = performance
    .getEntriesByType('resource')
    .map((entry) => entry.name)
    .find((name) => /\/node_modules\/\.vite\/deps\/vue\.js/.test(name))
  if (!vueUrl) throw new Error('módulo vue pré-empacotado pelo Vite não encontrado')
  const { createApp, h } = await import(vueUrl)
  const { default: IdentityLibrary } = await import('/src/features/identities/IdentityLibrary.vue')
  document.querySelector('#app').style.display = 'none'
  const host = document.createElement('main')
  host.id = mountId
  document.body.append(host)
  createApp({ render: () => h(IdentityLibrary) }).mount(host)
  return host.children.length
}

async function readData() {
  const families = await import('/src/features/identities/identityFamilies.ts')
  const states = await import('/src/features/identities/identityState.ts')
  return {
    families: families.IDENTITY_FAMILIES.map((family) => ({
      label: family.label,
      concepts: family.concepts.map(({ label, recurso, estilo, paleta }) => ({ label, recurso, estilo, paleta })),
    })),
    options: { recurso: families.IDENTITY_RECURSOS, estilo: families.IDENTITY_ESTILOS, paleta: families.IDENTITY_PALETAS },
    states: states.IDENTITY_STATES,
    marks: states.STATE_MARKS,
    compareSizes: states.COMPARE_SIZES,
  }
}

function readLibrary(mountId) {
  const root = document.querySelector(`#${mountId}`).firstElementChild
  const glyphInfo = (el) => {
    const mark = el.lastElementChild
    const style = getComputedStyle(mark)
    return {
      state: el.getAttribute('aria-label'),
      width: el.getBoundingClientRect().width,
      mark: {
        text: mark.textContent.trim(),
        bg: style.backgroundColor,
        color: style.color,
        width: mark.getBoundingClientRect().width,
        fontSize: parseFloat(style.fontSize),
      },
    }
  }
  const families = [...root.children]
    .filter((el) => el.tagName === 'SECTION' && el.querySelector(':scope > ul'))
    .map((section) => ({
      label: section.querySelector(':scope > h2').textContent.trim(),
      concepts: [...section.querySelectorAll(':scope > ul > li > button')].map((button) => ({
        label: button.querySelector('span.w-40').textContent.trim(),
        pressed: button.getAttribute('aria-pressed'),
        states: [...button.querySelectorAll('span.text-caption')].map((el) => el.textContent.trim()),
        glyphs: [...button.querySelectorAll('span[role="img"]')].map(glyphInfo),
      })),
    }))
  const compareSection = [...root.children].find(
    (el) => el.tagName === 'SECTION' && el.querySelector(':scope > div > h2')?.textContent.trim() === 'Comparar',
  )
  const compare = compareSection
    ? [...compareSection.lastElementChild.children].map((container) => ({
        background: getComputedStyle(container).backgroundColor,
        items: [...container.children].map((item) => ({
          label: item.firstElementChild.textContent.trim(),
          rows: [...item.children].slice(1).map((row) => [...row.children].map(glyphInfo)),
        })),
      }))
    : null
  const filters = [...root.querySelectorAll('label')]
    .filter((item) => item.querySelector('select'))
    .map((item) => {
      const select = item.querySelector('select')
      return {
        label: [...item.childNodes].find((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim()).textContent.trim(),
        value: select.value,
        options: [...select.options].map((option) => ({ value: option.value, text: option.textContent.trim() })),
      }
    })
  return { families, compare, filters, idCount: document.querySelectorAll(`#${mountId} [id]`).length }
}

function readVarAttributes(mountId) {
  const root = document.querySelector(`#${mountId}`).firstElementChild
  return [...root.children]
    .filter((el) => el.tagName === 'SECTION' && el.querySelector(':scope > ul'))
    .flatMap((section) => {
      const family = section.querySelector(':scope > h2').textContent.trim()
      return [...section.querySelectorAll(':scope > ul > li > button')].flatMap((button) => {
        const concept = button.querySelector('span.w-40').textContent.trim()
        return [...button.querySelector('svg').querySelectorAll('*')].flatMap((el) =>
          ['fill', 'stroke']
            .filter((name) => el.getAttribute(name)?.includes('var('))
            .map((name) => ({
              family,
              concept,
              tag: el.tagName,
              name,
              value: el.getAttribute(name),
              computed: getComputedStyle(el)[name],
            })),
        )
      })
    })
}

function setFilter(mountId, label, value) {
  const item = [...document.querySelectorAll(`#${mountId} label`)].find(
    (el) => el.querySelector('select') && [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim() === label),
  )
  if (!item) throw new Error(`filtro não encontrado: ${label}`)
  const select = item.querySelector('select')
  select.value = value
  select.dispatchEvent(new Event('change', { bubbles: true }))
}

function centerOf(mountId, kind, value) {
  const buttons = [...document.querySelectorAll(`#${mountId} button`)]
  const target =
    kind === 'concept' ? buttons.filter((button) => button.closest('ul')).at(value) : buttons.find((button) => button.textContent.trim() === value)
  if (!target) return null
  target.scrollIntoView({ block: 'center' })
  const box = target.getBoundingClientRect()
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
}

function regionOf(mountId, kind, containerIndex, size, padding) {
  const root = document.querySelector(`#${mountId}`).firstElementChild
  const compare = [...document.querySelectorAll(`#${mountId} h2`)].find((h) => h.textContent.trim() === 'Comparar')?.parentElement
    .parentElement
  const elements =
    kind === 'biblioteca'
      ? [root]
      : kind === 'comparacao'
        ? [compare]
        : [...compare.lastElementChild.children[containerIndex].querySelectorAll('span[role="img"]')].filter(
            (el) => Math.round(el.getBoundingClientRect().width) === size,
          )
  const boxes = elements.map((el) => el.getBoundingClientRect())
  const left = Math.min(...boxes.map((box) => box.left)) - padding
  const top = Math.min(...boxes.map((box) => box.top)) - padding
  const right = Math.max(...boxes.map((box) => box.right)) + padding
  const bottom = Math.max(...boxes.map((box) => box.bottom)) + padding
  return { x: left + window.scrollX, y: top + window.scrollY, width: right - left, height: bottom - top }
}

async function clickAt(point) {
  if (point === null) throw new Error('elemento para clique não encontrado')
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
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

const matches = (filters) => (concept) => Object.entries(filters).every(([key, value]) => value === ALL || concept[key] === value)

const expectedView = (data, filters) =>
  data.families
    .map((family) => ({ label: family.label, concepts: family.concepts.filter(matches(filters)).map((concept) => concept.label) }))
    .filter((family) => family.concepts.length > 0)

const observedView = (families) => families.map((family) => ({ label: family.label, concepts: family.concepts.map((concept) => concept.label) }))

const allGlyphs = (families) => families.flatMap((family) => family.concepts.flatMap((concept) => concept.glyphs))

function markMismatches(glyphs, theme) {
  return glyphs.flatMap((glyph) => {
    const problems = []
    if (glyph.mark.text !== EXPECTED_MARKS[glyph.state]) problems.push(`${glyph.state}: marca "${glyph.mark.text}"`)
    if (glyph.mark.bg !== theme.tokens[STATE_TOKEN[glyph.state]]) problems.push(`${glyph.state}: fundo ${glyph.mark.bg}`)
    return problems
  })
}

function markBelowMinimum(glyphs) {
  return glyphs.flatMap((glyph) => {
    const problems = []
    if (glyph.mark.width < MARK_MIN_SIZE_PX - SIZE_TOLERANCE_PX) problems.push(`${glyph.state} em ${Math.round(glyph.width)} px: marca ${glyph.mark.width.toFixed(2)} px`)
    if (glyph.mark.fontSize < MARK_MIN_FONT_PX) problems.push(`${glyph.state} em ${Math.round(glyph.width)} px: fonte ${glyph.mark.fontSize.toFixed(2)} px`)
    return problems
  })
}

function sizeMismatches(compare) {
  return compare.flatMap((container, containerIndex) =>
    container.items.flatMap((item, itemIndex) =>
      item.rows.flatMap((row, rowIndex) =>
        row.flatMap((glyph) => {
          const size = COMPARE_SIZES[rowIndex]
          return Math.abs(glyph.width - size) > 0.5 ? [`fundo ${containerIndex} item ${itemIndex} linha ${size}: ${glyph.width}px`] : []
        }),
      ),
    ),
  )
}

async function runTheme(theme, data, outDir) {
  const verify = (criterio, nome, esperado, obtido) => check(criterio, `${theme.nome} · ${nome}`, esperado, obtido)
  await evaluate(`document.documentElement.dataset.theme = ${JSON.stringify(theme.id)}`)
  await wait(RENDER_WAIT_MS)

  let view = await call(readLibrary, MOUNT_ID)
  const fullView = data.families.map((family) => ({ label: family.label, concepts: family.concepts.map((concept) => concept.label) }))
  const total = data.families.reduce((count, family) => count + family.concepts.length, 0)
  verify(1, 'famílias na ordem do critério 1', EXPECTED_FAMILIES, observedView(view.families).map((family) => family.label))
  verify(1, 'conceitos exibidos = conceitos dos dados', fullView, observedView(view.families))
  verify(2, 'cada conceito mostra os 5 estados na ordem', Array(total).fill(EXPECTED_STATES), view.families.flatMap((family) => family.concepts.map((concept) => concept.states)))
  verify(2, 'marcas de estado renderizadas = conceitos × 5', total * EXPECTED_STATES.length, allGlyphs(view.families).length)

  const varAttributes = await call(readVarAttributes, MOUNT_ID)
  const tokenFor = { 'var(--color-ink)': theme.tokens.ink, 'var(--color-surface)': theme.tokens.surface }
  verify('cores', 'Formas tem stroke com var(--color-ink) no glifo', true, varAttributes.some((entry) => entry.family === 'Formas' && entry.name === 'stroke' && entry.value === 'var(--color-ink)'))
  verify('cores', 'Objetos vivos tem fill com var(--color-surface) no glifo', true, varAttributes.some((entry) => entry.family === 'Objetos vivos' && entry.name === 'fill' && entry.value === 'var(--color-surface)'))
  for (const entry of varAttributes) {
    verify('cores', `${entry.family}/${entry.concept} ${entry.tag} ${entry.name}="${entry.value}" resolvido`, tokenFor[entry.value], entry.computed)
  }

  verify(3, 'filtros com rótulos Recurso, Estilo e Paleta', Object.values(FILTER_LABELS), view.filters.map((filter) => filter.label))
  const expectedOptions = FILTER_KEYS.map((key) => [
    { value: ALL, text: 'Todos' },
    ...Object.entries(data.options[key]).map(([value, text]) => ({ value, text })),
  ])
  verify(3, 'opções de cada filtro = Todos + valores dos dados', expectedOptions, view.filters.map((filter) => filter.options))

  for (const key of FILTER_KEYS) {
    for (const value of Object.keys(data.options[key])) {
      await call(setFilter, MOUNT_ID, FILTER_LABELS[key], value)
      await wait(RENDER_WAIT_MS)
      view = await call(readLibrary, MOUNT_ID)
      verify(3, `filtro ${FILTER_LABELS[key]}=${value} lista só os conceitos correspondentes`, expectedView(data, { [key]: value }), observedView(view.families))
      await call(setFilter, MOUNT_ID, FILTER_LABELS[key], ALL)
      await wait(RENDER_WAIT_MS)
    }
  }

  const combos = [data.families[0].concepts[0], data.families.at(-1).concepts.at(-1)]
  for (const concept of combos) {
    const filters = { recurso: concept.recurso, estilo: concept.estilo, paleta: concept.paleta }
    for (const key of FILTER_KEYS) await call(setFilter, MOUNT_ID, FILTER_LABELS[key], filters[key])
    await wait(RENDER_WAIT_MS)
    view = await call(readLibrary, MOUNT_ID)
    verify(3, `combinação dos 3 filtros (E) = ${JSON.stringify(filters)}`, expectedView(data, filters), observedView(view.families))
    for (const key of FILTER_KEYS) await call(setFilter, MOUNT_ID, FILTER_LABELS[key], ALL)
    await wait(RENDER_WAIT_MS)
  }

  for (const index of [0, 1]) {
    await clickAt(await call(centerOf, MOUNT_ID, 'concept', index))
    await wait(RENDER_WAIT_MS)
  }
  view = await call(readLibrary, MOUNT_ID)
  const compare = view.compare
  const compareLabels = [data.families[0].concepts[0].label, data.families[0].concepts[1].label]
  verify(4, 'comparação ativa com os 2 conceitos escolhidos', [compareLabels, compareLabels], compare?.map((container) => container.items.map((item) => item.label)))
  verify(4, 'comparação em fundo claro (bg-surface) e escuro (bg-ink)', [theme.tokens.surface, theme.tokens.ink], compare?.map((container) => container.background))
  verify(
    4,
    'tamanhos 64, 32, 20 e 16 em cada item e fundo',
    Array.from({ length: 2 }, () => Array.from({ length: 2 }, () => COMPARE_SIZES)),
    compare?.map((container) => container.items.map((item) => item.rows.map((row) => Math.round(row[0].width)))),
  )
  verify(4, 'glifos com a largura exata do tamanho da linha', [], sizeMismatches(compare))
  verify(
    4,
    'cada linha da comparação tem os 5 estados',
    Array.from({ length: 2 }, () => Array.from({ length: 2 }, () => Array.from({ length: COMPARE_SIZES.length }, () => EXPECTED_STATES))),
    compare.map((container) => container.items.map((item) => item.rows.map((row) => row.map((glyph) => glyph.state)))),
  )
  const compareGlyphs = compare.flatMap((container) => container.items.flatMap((item) => item.rows.flat()))
  verify(5, 'marcas da comparação: texto e cor por estado', [], markMismatches(compareGlyphs, theme))
  verify(5, 'marcas da comparação com mínimo de 8 px e fonte de 7 px, em todos os tamanhos', [], markBelowMinimum(compareGlyphs))
  const falha16 = compare[0].items[0].rows[COMPARE_SIZES.indexOf(ZOOM_SIZE_PX)][EXPECTED_STATES.indexOf('falha')]
  verify(5, 'falha a 16 px: ✕ na marca de tamanho mínimo', [EXPECTED_MARKS.falha, true], [falha16.mark.text, falha16.mark.width >= MARK_MIN_SIZE_PX - SIZE_TOLERANCE_PX])

  await capture(outDir, `${theme.nome}-comparacao.png`, await call(regionOf, MOUNT_ID, 'comparacao', 0, 0, CAPTURE_PADDING_PX), 1)
  for (const [containerIndex, container] of compare.entries()) {
    const fundo = BACKGROUND_NAMES[containerIndex]
    await capture(outDir, `${theme.nome}-16px-fundo-${fundo}.png`, await call(regionOf, MOUNT_ID, 'glifos', containerIndex, ZOOM_SIZE_PX, CAPTURE_PADDING_PX), SIZE_SCALE_ZOOM)
    const zoom = container.items[0].rows[COMPARE_SIZES.indexOf(ZOOM_SIZE_PX)][EXPECTED_STATES.indexOf('falha')]
    observations.push(`${theme.nome}, fundo ${fundo}, 16 px, falha: marca ${zoom.mark.width.toFixed(2)} px, "${zoom.mark.text}" com fonte ${zoom.mark.fontSize.toFixed(2)} px`)
  }

  const combinedFilters = { recurso: combos[0].recurso, estilo: combos[0].estilo, paleta: combos[0].paleta }
  for (const key of FILTER_KEYS) await call(setFilter, MOUNT_ID, FILTER_LABELS[key], combinedFilters[key])
  await wait(RENDER_WAIT_MS)
  await clickAt(await call(centerOf, MOUNT_ID, 'texto', 'Limpar'))
  await wait(RENDER_WAIT_MS)
  view = await call(readLibrary, MOUNT_ID)
  verify(3, 'Limpar restaura os 3 filtros para Todos', FILTER_KEYS.map(() => ALL), view.filters.map((filter) => filter.value))
  verify(3, 'Limpar restaura a lista completa', fullView, observedView(view.families))
  verify(3, 'Limpar esvazia a comparação', null, view.compare)
  verify(3, 'Limpar desmarca todos os conceitos', Array(total).fill('false'), view.families.flatMap((family) => family.concepts.map((concept) => concept.pressed)))

  const glyphs = allGlyphs(view.families)
  verify(5, 'marcas da biblioteca: texto e cor por estado', [], markMismatches(glyphs, theme))
  verify(5, 'marcas da biblioteca com mínimo de 8 px e fonte de 7 px', [], markBelowMinimum(glyphs))
  verify(5, 'falha mostra ✕ na marca', EXPECTED_MARKS.falha, glyphs.find((glyph) => glyph.state === 'falha').mark.text)
  verify(5, 'cinco marcas distintas (não só cor)', EXPECTED_STATES.length, new Set(glyphs.map((glyph) => glyph.mark.text)).size)
  verify('formas', 'nenhum id duplicado ou ausente nas artes (sem gradiente/clipPath repetido)', 0, view.idCount)

  for (const state of EXPECTED_STATES) {
    const glyph = glyphs.find((item) => item.state === state)
    const ratio = contrast(glyph.mark.color, glyph.mark.bg)
    observations.push(`${theme.nome}, ${state}: contraste marca ${ratio.toFixed(2)}:1`)
    if (ratio < CONTRAST_MIN) pendencias.push(`${theme.nome}, ${state}: contraste da marca ${ratio.toFixed(2)}:1, abaixo de ${CONTRAST_MIN}:1 (WCAG 1.4.11). Fora do veredito.`)
  }
  writeFileSync(join(outDir, `inspecao-${theme.nome}.json`), JSON.stringify(view, null, 2))
  await capture(outDir, `${theme.nome}-biblioteca.png`, await call(regionOf, MOUNT_ID, 'biblioteca', 0, 0, CAPTURE_PADDING_PX), 1)
}

function renderResult(startedAt, browserVersion, failed) {
  const lines = [
    '# Resultado · Etapa 5 · Biblioteca de identidades visuais (032)',
    '',
    `Gerado por \`e2e/identidades.cdp.mjs\` em ${startedAt}. Ambiente: Vite dev em \`${APP_URL}\` e ${browserVersion} via CDP, viewport ${VIEWPORT.width}x${VIEWPORT.height}. Temas: \`data-theme\` claro e escuro.`,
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
  const cores = results.filter((result) => result.criterio === 'cores')
  lines.push('', '## Cores resolvidas (getComputedStyle sobre o SVG)', '')
  for (const result of cores) lines.push(`- ${result.passed ? 'PASSOU' : 'FALHOU'} · ${result.nome} · esperado ${JSON.stringify(result.esperado)} · obtido ${JSON.stringify(result.obtido)}`)
  const formas = results.filter((result) => result.criterio === 'formas')
  lines.push('', '## Formas de falha (Tester)', '')
  lines.push('- Família ou conceito faltando: coberto pelas verificações do critério 1 e 2.')
  lines.push('- Filtro em OU ou sem "Limpar": coberto pelas combinações E e pelo "Limpar" do critério 3.')
  lines.push(`- Marca invisível em 16 px: verificada com mínimo de ${MARK_MIN_SIZE_PX} px de diâmetro e ${MARK_MIN_FONT_PX} px de fonte (decisão do Maestro).`)
  lines.push('- Fundo escuro com glifo ilegível: contraste da marca em Observações e capturas dos dois fundos.')
  lines.push('- Mesmo ID de gradiente/clipPath: verificação abaixo.')
  for (const result of formas) lines.push(`- ${result.passed ? 'PASSOU' : 'FALHOU'}: ${result.nome}`)
  lines.push('', '## Observações (não entram no veredito)', '')
  for (const observation of observations) lines.push(`- ${observation}`)
  lines.push('', '## Falhas', '')
  if (failed.length === 0) lines.push('Nenhuma.')
  for (const result of failed) {
    lines.push(`- c${result.criterio} · ${result.nome}`)
    lines.push(`  - esperado: ${JSON.stringify(result.esperado).slice(0, 300)}`)
    lines.push(`  - obtido: ${JSON.stringify(result.obtido).slice(0, 300)}`)
  }
  lines.push('', '## Pendências (fora do veredito)', '')
  if (pendencias.length === 0) lines.push('Nenhuma.')
  for (const pendencia of pendencias) lines.push(`- ${pendencia}`)
  lines.push('', `Total: ${results.length - failed.length} de ${results.length} verificações PASSOU.`, '')
  return lines.join('\n')
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const { Browser: browserVersion } = await (await fetch(DEBUG_VERSION_URL)).json()
  const startedAt = new Date().toISOString()
  const socket = await connect()
  send = createClient(socket)
  try {
    await openApp()
    await call(mountLibrary, MOUNT_ID)
    const data = await call(readData)
    check(2, 'estados da especificação (executando … pausado)', EXPECTED_STATES, data.states)
    check(4, 'tamanhos da comparação da especificação', COMPARE_SIZES, data.compareSizes)
    check(5, 'marcas da especificação (STATE_MARKS)', EXPECTED_MARKS, data.marks)
    check(1, 'famílias dos dados na ordem do critério 1', EXPECTED_FAMILIES, data.families.map((family) => family.label))
    for (const theme of THEMES) await runTheme(theme, data, OUT_DIR)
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
