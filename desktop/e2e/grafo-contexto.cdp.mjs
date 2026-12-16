// E2E do grafo de contexto. Uso (via grafo-contexto-rodar.sh): node e2e/grafo-contexto.cdp.mjs
import { rmSync } from 'node:fs'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const LOAD_TIMEOUT_MS = 10000
const PROJECT_NAME = 'Grafo E2E'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const NODES = `[...document.querySelectorAll('[data-graph-node]')]`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-grafo-contexto.md',
  title: 'Grafo de contexto · zoom, filtro, seleção e idioma',
  scriptName: 'grafo-contexto.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/grafo-contexto-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, clickElement } = cdp
const exists = (js) => evaluate(`Boolean(${js})`)
const translate = (key, params = {}) => evaluate(`${GLOBALS_JS}.$t(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const nodeCount = () => evaluate(`${NODES}.length`)
const zoomPercent = async () => Number.parseInt(await evaluate(`${TESTID('context-graph-zoom-level')}.textContent`), 10)
const KIND_BUTTONS = `[...${TESTID('context-graph-kind-filter')}.querySelectorAll('button[data-kind]:not([data-kind=all])')]`

async function checkGraphLoads() {
  await navigate('memoria')
  await clickElement(TESTID('context-graph-refresh'))
  const loaded = await waitUntil(async () => (await nodeCount()) > 0, LOAD_TIMEOUT_MS)
  check('atualizar desenha os nós do projeto', loaded, await nodeCount())
  check('nenhum nó vem selecionado', !(await exists(TESTID('context-graph-node-details'))))
  await screenshot('grafo-inicial')
}

async function checkZoom() {
  const start = await zoomPercent()
  await clickElement(TESTID('context-graph-zoom-in'))
  const zoomedIn = await zoomPercent()
  check('+ aumenta o zoom', zoomedIn > start, { start, zoomedIn })
  await clickElement(TESTID('context-graph-zoom-out'))
  await clickElement(TESTID('context-graph-zoom-out'))
  const zoomedOut = await zoomPercent()
  check('− diminui o zoom', zoomedOut < start, { start, zoomedOut })
  await clickElement(TESTID('context-graph-reset'))
  check('redefinir volta ao zoom inicial', (await zoomPercent()) === start, await zoomPercent())
}

async function checkKindFilter() {
  const total = await nodeCount()
  const picked = await evaluate(`(() => { for (const button of ${KIND_BUTTONS}) { const count = Number(button.textContent.match(/\\((\\d+)\\)/)?.[1] ?? 0); if (count > 0) return { kind: button.dataset.kind, count } } return null })()`)
  check('há um tipo de nó com itens para filtrar', picked !== null, picked)
  await clickElement(`document.querySelector('[data-kind=${picked.kind}]')`)
  await waitUntil(async () => (await nodeCount()) === picked.count, LOAD_TIMEOUT_MS)
  check('filtrar por tipo deixa só os nós dele', (await nodeCount()) === picked.count, { picked, shown: await nodeCount() })
  check('o botão do tipo fica pressionado', await evaluate(`document.querySelector('[data-kind=${picked.kind}]').getAttribute('aria-pressed') === 'true'`))
  await clickElement(`document.querySelector('[data-kind=all]')`)
  await waitUntil(async () => (await nodeCount()) === total, LOAD_TIMEOUT_MS)
  check('"todos" devolve todos os nós', (await nodeCount()) === total, { total, shown: await nodeCount() })
}

async function checkSelection() {
  await clickElement(`${NODES}[0].querySelector('path')`)
  const opened = await waitUntil(() => exists(TESTID('context-graph-node-details')), LOAD_TIMEOUT_MS)
  check('clicar num nó abre os detalhes', opened)
  const label = await evaluate(`${TESTID('context-graph-node-details')}.querySelector('h3').textContent.trim()`)
  const nodeText = await evaluate(`${NODES}[0].textContent.replace(/\s+/g, ' ').trim()`)
  check('os detalhes mostram o nó clicado', label !== '' && nodeText.startsWith(label.slice(0, 3)), { label, nodeText })
  await screenshot('grafo-no-selecionado')
  await clickElement(TESTID('context-graph-node-close'))
  check('fechar esconde os detalhes', !(await exists(TESTID('context-graph-node-details'))))
}

async function checkLanguage() {
  const ptLabel = await evaluate(`${TESTID('context-graph-zoom-in')}.title`)
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const enLabel = await evaluate(`${TESTID('context-graph-zoom-in')}.title`)
  check('os controles do grafo trocam de idioma', enLabel === (await translate('memory.graphPanel.zoomIn')) && enLabel !== ptLabel, { ptLabel, enLabel })
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}


const folder = createGitRepo('vokia-e2e-grafo-', { 'README.md': '# e2e\n', 'src/app.ts': 'export const a = 1\n' }, {})
info('repositório', folder)
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await dismissCornerOverlays(evaluate)
  await viewport(1600, 1000)
  await sleep(SETTLE_MS)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
  await selectFolderProject(evaluate, { name: PROJECT_NAME, folder, storeJs: STORE_JS })
  await checkGraphLoads()
  await checkZoom()
  await checkKindFilter()
  await checkSelection()
  await checkLanguage()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
