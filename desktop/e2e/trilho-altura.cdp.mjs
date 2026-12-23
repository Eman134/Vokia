// RL-2: trilho em altura total que empurra o conteúdo. Uso (via trilho-altura-rodar.sh): node e2e/trilho-altura.cdp.mjs <pre|run|post|report> <fake>
// Tudo por medição de getBoundingClientRect/elementFromPoint, nunca por cor.
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-trilho-altura'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2etrilhoaltura'
const RESULT_PATH = process.env.E2E_RESULT || 'e2e/RESULTADO-trilho.md'

const COLLAPSED_WIDTH = 88
const EXPANDED_WIDTH = 232
const SETTLE_MS = 450
const TOLERANCE_PX = 1
const FOOT_MAX_GAP_PX = 24
const TOGGLE_CYCLES = 3
const MANY_PROJECTS = 12
const SHORT_VIEWPORT = { width: 1280, height: 600 }
const MAIN_VIEWPORTS = [
  { width: 1280, height: 800 },
  { width: 1440, height: 900 },
]
const SCROLL_WIDTHS = [900, 1024, 1280]
const SCROLL_PAGES = ['conversas', 'backlog', 'mapa']
const THEMES = ['light', 'dark']
const PROJECTS_FOLDER = join(tmpdir(), 'vokia-e2e-trilho-projetos')
const EVIDENCE_NAME = 'trilho-expandido-600.png'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: RESULT_PATH,
  title: 'Trilho lateral em altura total (RL-2)',
  scriptName: 'trilho-altura.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/trilho-altura-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const NAVIGATION = STORE('navigation')
const PROJECTS = STORE('projects')
const RAIL = STORE('rail')

const MEASURE_JS = `(() => {
  const rail = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const box = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height } }
  const config = rail.querySelector('button[aria-label="Configurações"]')
  const foot = config.parentElement
  const page = rail.nextElementSibling
  const pageBox = box(page)
  const probe = document.elementFromPoint(pageBox.left + pageBox.width / 2, pageBox.top + pageBox.height / 2)
  const list = [...rail.querySelectorAll('nav')].find((nav) => getComputedStyle(nav).overflowY === 'auto')
  const bar = document.querySelector('form')?.closest('.fixed')
  const root = document.documentElement
  const toggle = foot.querySelector('button[aria-expanded]')
  return {
    inner: { width: window.innerWidth, height: window.innerHeight },
    rail: box(rail),
    page: pageBox,
    pageUnderRail: probe === null || rail.contains(probe),
    config: box(config),
    toggle: box(toggle),
    avatar: box(foot.lastElementChild),
    toggleLabel: toggle.getAttribute('aria-label'),
    list: list ? { ...box(list), scrollHeight: list.scrollHeight, clientHeight: list.clientHeight } : null,
    barLeft: bar ? bar.getBoundingClientRect().left : null,
    scrollWidth: root.scrollWidth,
    bodyScrollWidth: document.body.scrollWidth,
    railVar: getComputedStyle(rail.parentElement).getPropertyValue('--rail-w').trim(),
  }
})()`

const near = (a, b, tolerance = TOLERANCE_PX) => Math.abs(a - b) <= tolerance
const viewportOf = ({ width, height }) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
const measure = () => evaluate(MEASURE_JS)
const label = (viewport, theme) => `${viewport.width}x${viewport.height} ${theme}`

async function setExpanded(expanded) {
  await evaluate(`${RAIL}.expanded = ${expanded}`)
  await sleep(SETTLE_MS)
}

async function goTo(page) {
  await evaluate(`${NAVIGATION}.goTo('${page}')`)
  await sleep(SETTLE_MS)
}

async function checkHeightAndPush(viewport, theme) {
  await evaluate(`document.documentElement.dataset.theme = '${theme}'`)
  await goTo('conversas')
  await setExpanded(false)
  const collapsed = await measure()
  await setExpanded(true)
  const expanded = await measure()
  const tag = label(viewport, theme)
  const fullHeight = (m) => near(m.rail.top, 0) && near(m.rail.bottom, m.inner.height)
  check(`(a) altura total, ${tag}: top=0 e bottom=innerHeight recolhido e expandido`, fullHeight(collapsed) && fullHeight(expanded), { collapsed: collapsed.rail, expanded: expanded.rail, innerHeight: collapsed.inner.height })
  check(`(b) empurra, ${tag}: expandido, a página começa em ≥232 e o centro dela não está sob o trilho`, near(expanded.rail.width, EXPANDED_WIDTH) && expanded.page.left >= EXPANDED_WIDTH - TOLERANCE_PX && !expanded.pageUnderRail, { rail: expanded.rail, page: expanded.page, pageUnderRail: expanded.pageUnderRail })
  check(`(c) volta, ${tag}: recolhido, a página começa em 88 e --rail-w acompanha (88/232)`, near(collapsed.rail.width, COLLAPSED_WIDTH) && near(collapsed.page.left, COLLAPSED_WIDTH) && collapsed.railVar === `${COLLAPSED_WIDTH}px` && expanded.railVar === `${EXPANDED_WIDTH}px`, { collapsedPageLeft: collapsed.page.left, railVars: [collapsed.railVar, expanded.railVar] })
  const foot = (m) => near(m.inner.height - m.avatar.bottom, 0, FOOT_MAX_GAP_PX) && m.config.bottom <= m.toggle.top + TOLERANCE_PX && m.toggle.bottom <= m.avatar.top + TOLERANCE_PX
  check(`(d) pé, ${tag}: Configurações, Recolher e avatar em ordem, avatar a ≤${FOOT_MAX_GAP_PX}px do fim da janela`, foot(collapsed) && foot(expanded), { collapsedGap: collapsed.inner.height - collapsed.avatar.bottom, expandedGap: expanded.inner.height - expanded.avatar.bottom })
  const clear = (m) => m.barLeft === null || m.barLeft >= m.rail.right - TOLERANCE_PX
  check(`(f) barra de ação, ${tag}: a borda esquerda não entra no trilho nos dois estados`, clear(collapsed) && clear(expanded) && collapsed.barLeft !== null, { collapsedBar: collapsed.barLeft, collapsedRail: collapsed.rail.right, expandedBar: expanded.barLeft, expandedRail: expanded.rail.right })
}

const TOGGLE_JS = `document.querySelector('button[aria-label="Configurações"]').parentElement.querySelector('button[aria-expanded]')`

async function clickToggle() {
  const before = await evaluate(`${TOGGLE_JS}.getAttribute('aria-label')`)
  const point = await evaluate(`(() => { const r = ${TOGGLE_JS}.getBoundingClientRect(); const x = r.left + r.width / 2; const y = r.top + r.height / 2; return { x, y, hit: document.elementFromPoint(x, y)?.outerHTML.slice(0, 120) } })()`)
  await clickElement(TOGGLE_JS)
  await sleep(SETTLE_MS)
  const after = await evaluate(`${TOGGLE_JS}.getAttribute('aria-label')`)
  return { before, after, point }
}

async function checkToggleCycles() {
  const rows = []
  for (let cycle = 0; cycle < TOGGLE_CYCLES; cycle += 1) {
    const opening = await clickToggle()
    const open = await measure()
    const closing = await clickToggle()
    const closed = await measure()
    if (opening.before === opening.after || closing.before === closing.after) throw new Error(`o clique no botão não alternou: ${JSON.stringify({ opening, closing })}`)
    rows.push([open.rail.width, open.page.left, closed.rail.width, closed.page.left].map(Math.round))
  }
  const expected = Array.from({ length: TOGGLE_CYCLES }, () => [EXPANDED_WIDTH, EXPANDED_WIDTH, COLLAPSED_WIDTH, COLLAPSED_WIDTH])
  check(`expandir e recolher ${TOGGLE_CYCLES} vezes pelo botão: trilho e página voltam a 232/232 e 88/88`, JSON.stringify(rows) === JSON.stringify(expected), rows)
  await clickElement(TOGGLE_JS)
  await clickElement(TOGGLE_JS)
  await sleep(SETTLE_MS)
  const after = await measure()
  check('dois cliques rápidos (expandir e recolher): termina recolhido, trilho 88 e página em 88', near(after.rail.width, COLLAPSED_WIDTH) && near(after.page.left, COLLAPSED_WIDTH) && after.toggleLabel === 'Expandir menu', { rail: after.rail.width, page: after.page.left, label: after.toggleLabel })
}

async function checkManyProjects() {
  for (let index = 1; index <= MANY_PROJECTS; index += 1) {
    const path = join(PROJECTS_FOLDER, `projeto-${index}`)
    mkdirSync(path, { recursive: true })
    const input = { name: `Projeto trilho ${index}`, symbol: 'folder', description: '', origin: { kind: 'folder', path } }
    const created = await invoke('create_project', { input })
    if (created.err !== undefined) throw new Error(`create_project falhou: ${JSON.stringify(created.err)}`)
  }
  await evaluate(`${PROJECTS}.load()`)
  await viewportOf(SHORT_VIEWPORT)
  await goTo('conversas')
  for (const expanded of [false, true]) {
    await setExpanded(expanded)
    const m = await measure()
    const scrolls = m.list !== null && m.list.scrollHeight > m.list.clientHeight
    const footInside = m.list !== null && m.avatar.bottom <= m.inner.height + TOLERANCE_PX && m.config.top >= m.list.bottom - TOLERANCE_PX
    check(`(e) ${MANY_PROJECTS} projetos em ${SHORT_VIEWPORT.height}px, ${expanded ? 'expandido' : 'recolhido'}: a lista rola por dentro, o pé fica na janela e o trilho mantém a altura`, scrolls && footInside && near(m.rail.height, m.inner.height), { list: m.list, avatarBottom: m.avatar.bottom, configTop: m.config.top, rail: m.rail })
  }
}

async function checkNoHorizontalScroll() {
  for (const width of SCROLL_WIDTHS) {
    await viewportOf({ width, height: 800 })
    for (const page of SCROLL_PAGES) {
      await goTo(page)
      const rows = []
      for (const expanded of [false, true]) {
        await setExpanded(expanded)
        const m = await measure()
        rows.push({ expanded, scrollWidth: m.scrollWidth, bodyScrollWidth: m.bodyScrollWidth, innerWidth: m.inner.width })
      }
      check(`(g) sem rolagem horizontal da página, ${width}px, ${page}, trilho recolhido e expandido`, rows.every((row) => row.scrollWidth <= row.innerWidth && row.bodyScrollWidth <= row.innerWidth), rows)
    }
  }
}

const DISMISS_PROFILE_JS = `[...document.querySelectorAll('[data-testid="profile-dialog"] button')].find((button) => button.textContent.trim() === 'Agora não')`

async function run() {
  mkdirSync(OUT_DIR, { recursive: true })
  await selectBaseProject(evaluate)
  if (await evaluate(`Boolean(${DISMISS_PROFILE_JS})`)) await clickElement(DISMISS_PROFILE_JS)
  await sleep(SETTLE_MS)
  if (await evaluate(`Boolean(document.querySelector('[data-testid="profile-dialog"]'))`)) throw new Error('o diálogo de perfil continua aberto e cobriria as medições')
  for (const viewport of MAIN_VIEWPORTS) {
    await viewportOf(viewport)
    for (const theme of THEMES) await checkHeightAndPush(viewport, theme)
  }
  await evaluate(`document.documentElement.dataset.theme = 'light'`)
  await viewportOf(MAIN_VIEWPORTS[0])
  await goTo('conversas')
  await setExpanded(false)
  await checkToggleCycles()
  await checkManyProjects()
  await setExpanded(true)
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, EVIDENCE_NAME), Buffer.from(data, 'base64'))
  await checkNoHorizontalScroll()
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
