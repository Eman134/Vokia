// Responsividade com o trilho empurrando o conteúdo: rolagem horizontal, elementos fora da janela e sobreposição ao trilho,
// por medição de getBoundingClientRect, em cada tela do trilho. Uso (via trilho-responsivo-rodar.sh): node e2e/trilho-responsivo.cdp.mjs <pre|run|post|report> <fake>
import { mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-trilho-responsivo'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2etrilhoresp'
const RESULT_PATH = process.env.E2E_RESULT || 'e2e/evidencias-trilho-responsivo/RESULTADO.md'

const SETTLE_MS = 450
const TOLERANCE_PX = 1
const THEMES = (process.env.RESP_THEMES ?? 'light').split(',')
const HEIGHTS = (process.env.RESP_HEIGHTS ?? '800').split(',').map(Number)
const SEED = process.env.RESP_SEED === '1'
const SEED_PROJECTS = 14
const SEED_ITEMS = 30
const SEED_MESSAGES = 80
const SEED_FOLDER = join(tmpdir(), 'vokia-e2e-responsivo-projetos')
const LONG_WORD = 'palavra'.repeat(14)
const WIDTHS = [390, 768, 1024, 1280]
const PAGES = ['conversas', 'backlog', 'agentes', 'config', 'projetos', 'estatisticas', 'skills', 'mapa', 'plano', 'canvas', 'diff', 'memoria', 'novo-projeto']
const MAX_OFFENDERS = 4

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: RESULT_PATH,
  title: 'Responsividade do trilho que empurra o conteúdo',
  scriptName: 'trilho-responsivo.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/trilho-responsivo-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const PROJECTS = STORE('projects')
const FEED = STORE('feed')
const BACKLOG = STORE('backlog')
const NAVIGATION = STORE('navigation')
const RAIL = STORE('rail')

const PROBE_JS = `(() => {
  const width = window.innerWidth
  const rail = document.querySelector('nav[aria-label="Workspace"]')?.parentElement
  if (!rail) return { noRail: true }
  const railBox = rail.getBoundingClientRect()
  const roots = [...rail.parentElement.children].filter((el) => el !== rail && getComputedStyle(el).position !== 'fixed')
  const visible = (el) => {
    const style = getComputedStyle(el)
    const box = el.getBoundingClientRect()
    return style.display !== 'none' && style.visibility !== 'hidden' && box.width > 0 && box.height > 0
  }
  const clipped = (el, stop) => {
    for (let node = el.parentElement; node && node !== stop.parentElement; node = node.parentElement) {
      const style = getComputedStyle(node)
      if (style.overflowX !== 'visible' && node.getBoundingClientRect().right <= width + ${TOLERANCE_PX}) return true
    }
    return false
  }
  const clippedBy = (el, root, rootRight) => {
    for (let node = el.parentElement; node && node !== root; node = node.parentElement) {
      if (getComputedStyle(node).overflowX !== 'visible' && node.getBoundingClientRect().right <= rootRight + ${TOLERANCE_PX}) return true
    }
    return false
  }
  const describe = (el) => el.tagName.toLowerCase() + (el.getAttribute('aria-label') ? '[' + el.getAttribute('aria-label') + ']' : '') + '.' + String(el.className).split(/\\s+/).slice(0, 4).join('.')
  const offenders = []
  for (const root of roots) {
    for (const el of [root, ...root.querySelectorAll('*')]) {
      if (offenders.length >= ${MAX_OFFENDERS}) break
      if (!visible(el) || el.closest('.sr-only')) continue
      const box = el.getBoundingClientRect()
      if (box.right > width + ${TOLERANCE_PX} && !clipped(el, root)) offenders.push({ el: describe(el), right: Math.round(box.right), left: Math.round(box.left), width: Math.round(box.width) })
    }
  }
  const overflowing = []
  for (const root of roots) {
    const rootRight = root.getBoundingClientRect().right
    const pastRoot = new Set()
    for (const el of root.querySelectorAll('*')) {
      if (overflowing.length >= ${MAX_OFFENDERS} || !visible(el) || el.closest('.sr-only')) continue
      const right = el.getBoundingClientRect().right
      if (right > rootRight + ${TOLERANCE_PX} && !pastRoot.has(el.parentElement) && !clippedBy(el, root, rootRight)) {
        pastRoot.add(el)
        overflowing.push({ el: describe(el), right: Math.round(right), rootRight: Math.round(rootRight) })
      }
    }
  }
  const rootBoxes = roots.map((root) => root.getBoundingClientRect())
  const bar = document.querySelector('form')?.closest('.fixed')
  const barBox = bar ? bar.getBoundingClientRect() : null
  const doc = document.documentElement
  return {
    width,
    rail: { left: railBox.left, right: railBox.right, width: railBox.width },
    pageLeft: Math.min(...rootBoxes.map((box) => box.left)),
    pageWidth: Math.round(Math.max(...rootBoxes.map((box) => box.width))),
    docOverflow: doc.scrollWidth - width,
    bodyOverflow: document.body.scrollWidth - width,
    rootOverflow: Math.max(...roots.map((root) => root.scrollWidth - root.clientWidth)),
    barLeft: barBox ? barBox.left : null,
    barRight: barBox ? barBox.right : null,
    offenders,
    overflowing,
  }
})()`

const viewportOf = (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })

async function setExpanded(expanded) {
  await evaluate(`${RAIL}.expanded = ${expanded}`)
  await sleep(SETTLE_MS)
}

async function goTo(page) {
  await evaluate(`${NAVIGATION}.goTo('${page}')`)
  await sleep(SETTLE_MS)
}

function problemsOf(m) {
  const problems = []
  if (m.docOverflow > TOLERANCE_PX || m.bodyOverflow > TOLERANCE_PX) problems.push(`rolagem horizontal da página (+${Math.max(m.docOverflow, m.bodyOverflow)}px)`)
  if (m.rootOverflow > TOLERANCE_PX) problems.push(`conteúdo da tela estoura o próprio contêiner (+${m.rootOverflow}px)`)
  if (m.offenders.length > 0) problems.push(`${m.offenders.length}+ elementos fora da janela sem corte`)
  if (m.pageLeft < m.rail.right - TOLERANCE_PX) problems.push(`tela começa em ${Math.round(m.pageLeft)} sob o trilho (${Math.round(m.rail.right)})`)
  if (m.barLeft !== null && m.barLeft < m.rail.right - TOLERANCE_PX) problems.push(`barra de ação entra no trilho (${Math.round(m.barLeft)} < ${Math.round(m.rail.right)})`)
  if (m.barRight !== null && m.barRight > m.width + TOLERANCE_PX) problems.push(`barra de ação passa da janela (${Math.round(m.barRight)} > ${m.width})`)
  return problems
}

async function seedData(baseProjectId) {
  for (let index = 1; index <= SEED_PROJECTS; index += 1) {
    const path = join(SEED_FOLDER, `projeto-${index}`)
    mkdirSync(path, { recursive: true })
    const name = index === 1 ? `Projeto com nome muito comprido ${LONG_WORD}` : `Projeto de volume ${index} com um nome razoavelmente longo`
    const created = await invoke('create_project', { input: { name, symbol: 'folder', description: 'Descrição longa '.repeat(8), origin: { kind: 'folder', path } } })
    if (created.err !== undefined) throw new Error(`create_project falhou: ${JSON.stringify(created.err)}`)
  }
  for (let index = 1; index <= SEED_ITEMS; index += 1) {
    const request = { title: index === 1 ? `Item ${LONG_WORD}` : `Item de volume ${index} com um título longo para forçar quebra de linha`, description: 'Descrição longa '.repeat(12), origin: 'usuario', links: [] }
    const created = await invoke('create_backlog_item', { projectId: baseProjectId, request })
    if (created.err !== undefined) throw new Error(`create_backlog_item falhou: ${JSON.stringify(created.err)}`)
  }
  await evaluate(`${PROJECTS}.load()`)
  await evaluate(`${BACKLOG}.load(${baseProjectId})`)
  await evaluate(`(() => { const feed = ${FEED}; for (let i = 0; i < ${SEED_MESSAGES}; i += 1) feed.feed.push({ type: 'message', from: i % 2 ? 'ember' : 'user', to: i % 2 ? 'user' : 'ember', text: i === 0 ? '${LONG_WORD}' : 'mensagem de volume ' + i + ' com texto longo '.repeat(6), time: Date.now() + i, projectId: null }) })()`)
  await sleep(SETTLE_MS)
}

async function run() {
  mkdirSync(OUT_DIR, { recursive: true })
  let base
  try {
    base = await selectBaseProject(evaluate)
  } catch (error) {
    const state = await evaluate(`({ forms: document.querySelectorAll('form').length, inputs: document.querySelectorAll('input').length, online: ${STORE('connection')}.online, page: ${NAVIGATION}.page, startupError: ${STORE('connection')}.startupError, body: document.body.innerText.slice(0, 300) })`)
    throw new Error(`${error.message} :: ${JSON.stringify(state)}`)
  }
  const dismiss = `[...document.querySelectorAll('[data-testid="profile-dialog"] button')].find((button) => button.textContent.trim() === 'Agora não')`
  if (await evaluate(`Boolean(${dismiss})`)) await clickElement(dismiss)
  if (SEED) await seedData(base.id)
  for (const theme of THEMES) for (const height of HEIGHTS) for (const width of WIDTHS) {
    await evaluate(`document.documentElement.dataset.theme = '${theme}'`)
    await viewportOf(width, height)
    for (const page of PAGES) {
      await goTo(page)
      const rows = []
      for (const expanded of [false, true]) {
        await setExpanded(expanded)
        const m = await evaluate(PROBE_JS)
        rows.push({ expanded, problems: m.noRail ? ['sem trilho na tela'] : problemsOf(m), pageWidth: m.pageWidth, offenders: m.offenders, overflowing: m.overflowing })
      }
      check(`${page} em ${width}x${height} ${theme}, trilho recolhido e expandido`, rows.every((row) => row.problems.length === 0), rows)
    }
  }
  await setExpanded(false)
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
  console.error(error)
  process.exit(1)
})
