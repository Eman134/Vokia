// E2E do canvas de tarefas ao vivo. Uso (via canvas-tarefas-rodar.sh): node e2e/canvas-tarefas.cdp.mjs
// App Tauri real e banco isolado: só tarefas em andamento aparecem, busca, expandir terminais, conexões,
// zoom por botão e roda, arrasto do fundo e do cartão, organizar e troca de idioma. Mouse real do CDP.
import { createInvoke, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 400
const LOAD_TIMEOUT_MS = 10000
const CANVAS_PAGE = 'live-canvas'
const READY_TITLE = 'Canvas pronto E2E'
const DOING_TITLE = 'Canvas fazendo E2E'
const HIDDEN_TITLE = 'Canvas backlog E2E'
const MISSING_QUERY = 'nada-casa-e2e'
const PAN_DELTA_PX = 120
const CARD_DRAG_PX = 200
const WHEEL_DELTA = -120
// O padding do cartão (p-4) é o próprio cartão: agarrar ali não cai em botão.
const CARD_PADDING_GRAB_PX = 8
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const CANVAS_JS = STORE('terminalCanvas')
const BY_TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const PAGE = BY_TESTID('live-canvas-page')
const WORLD = BY_TESTID('live-canvas-world')
const SEARCH = BY_TESTID('live-canvas-search')
const CARDS = `[...document.querySelectorAll('[data-canvas-task-id]')]`
const CARD = (id) => `document.querySelector('[data-canvas-task-id="${id}"]')`
const TERMINALS = `document.querySelectorAll('[data-canvas-terminal-key]').length`
// As conexões são os únicos caminhos tracejados; os demais são ícones dos cartões.
const EDGES = `(${WORLD}?.querySelectorAll('svg path[stroke-dasharray]').length ?? 0)`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-canvas-tarefas.md',
  title: 'Canvas de tarefas · busca, terminais, câmera e arrasto',
  scriptName: 'canvas-tarefas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/canvas-tarefas-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp
const invoke = createInvoke(evaluate)

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const worldTransform = () => evaluate(`${WORLD}?.style.transform ?? null`)
const zoomLevel = () => evaluate(`${BY_TESTID('live-canvas-zoom-level')}?.textContent.trim() ?? null`)
const subtitle = () => evaluate(`${BY_TESTID('live-canvas-subtitle')}?.textContent.trim() ?? null`)
const cardIds = () => evaluate(`${CARDS}.map((card) => card.dataset.canvasTaskId)`)

const item = (id, title, column) => ({
  id,
  title,
  type: 'task',
  state: 'vazio',
  column,
  tags: [],
  who: 'voce',
  by: 'E2E',
  origin: 'usuario',
  questions: [],
  micro: [],
  criteria: [],
  activity: [],
  links: [],
})

async function mouseDrag(from, to) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: from.x, y: from.y, button: 'left', buttons: 1, clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: (from.x + to.x) / 2, y: (from.y + to.y) / 2, button: 'left', buttons: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: to.x, y: to.y, button: 'left', buttons: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: to.x, y: to.y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS)
}

async function typeInSearch(text) {
  await evaluate(`${SEARCH}.focus()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}

async function pressKey(key, code, keyCode, text) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, text })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode })
  await sleep(SETTLE_MS)
}

async function seedTasks(projectId) {
  const items = [item('CV-1', READY_TITLE, 'Ready'), item('CV-2', DOING_TITLE, 'In progress'), item('CV-3', HIDDEN_TITLE, 'Backlog')]
  for (const entry of items) {
    const saved = await invoke('save_backlog_item', { projectId, item: entry })
    if (saved.err !== undefined) throw new Error(`save_backlog_item(${entry.id}) falhou: ${JSON.stringify(saved.err)}`)
  }
  await evaluate(`${STORE('backlog')}.load(${projectId})`)
}

async function checkVisibleTasks() {
  await waitUntil(async () => (await cardIds()).length === 2, LOAD_TIMEOUT_MS)
  const ids = await cardIds()
  check('só as tarefas prontas e em andamento aparecem no canvas', ids.length === 2 && ids.includes('CV-1') && ids.includes('CV-2'), ids)
  const text = await subtitle()
  check('o subtítulo conta as tarefas', text === (await evaluate(`${T_JS}('liveCanvas.subtitle', { total: 2 }, 2)`)), text)
  await screenshot('canvas-inicial')
}

async function checkSearch() {
  const before = await worldTransform()
  await typeInSearch(DOING_TITLE)
  check('a busca deixa só a tarefa que casa', JSON.stringify(await cardIds()) === JSON.stringify(['CV-2']))
  await pressKey('Enter', 'Enter', 13, '\r')
  check('Enter centraliza a câmera na primeira tarefa encontrada', (await worldTransform()) !== before, { before, after: await worldTransform() })
  await pressKey('Escape', 'Escape', 27)
  check('Esc na busca limpa o texto e volta as duas tarefas', (await evaluate(`${SEARCH}.value`)) === '' && (await cardIds()).length === 2)
  await typeInSearch(MISSING_QUERY)
  const empty = await evaluate(`${PAGE}.textContent.includes(${T_JS}('liveCanvas.search.emptyTitle'))`)
  check('busca sem resultado mostra o estado vazio da busca', empty && !(await exists(WORLD)))
  await clickElement(`${SEARCH}.parentElement.querySelector('button')`)
  check('o botão de limpar volta as tarefas', (await cardIds()).length === 2)
}

async function checkExpandAndConnections() {
  await clickElement(`${CARD('CV-1')}.querySelector('[data-testid=canvas-task-toggle]')`)
  await waitUntil(() => evaluate(`${TERMINALS} > 0`), LOAD_TIMEOUT_MS)
  const terminals = await evaluate(TERMINALS)
  check('expandir a tarefa abre o terminal do agente', terminals > 0, terminals)
  const text = await subtitle()
  check('o subtítulo passa a contar as expandidas', text === (await translate('liveCanvas.subtitleExpanded', { total: 2, expanded: 1 })), text)
  const shown = await evaluate(EDGES)
  await clickElement(BY_TESTID('live-canvas-connections'))
  const hidden = await evaluate(EDGES)
  check('o botão de conexões alterna as linhas entre tarefa e terminal', shown === terminals && hidden === 0, { shown, hidden })
  await clickElement(BY_TESTID('live-canvas-connections'))
  await screenshot('canvas-expandido')
  await clickElement(BY_TESTID('live-canvas-collapse-all'))
  check('recolher tudo fecha os terminais', (await evaluate(TERMINALS)) === 0)
}

async function checkZoom() {
  const start = await zoomLevel()
  await clickElement(BY_TESTID('live-canvas-zoom-in'))
  const zoomedIn = await zoomLevel()
  await clickElement(BY_TESTID('live-canvas-zoom-out'))
  check('os botões de zoom aproximam e afastam em 10%', parseInt(zoomedIn, 10) - parseInt(start, 10) === 10 && (await zoomLevel()) === start, { start, zoomedIn })
  const box = await evaluate(`(() => { const b = ${PAGE}.getBoundingClientRect(); return { x: b.left + 40, y: b.bottom - 120 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: box.x, y: box.y, deltaX: 0, deltaY: WHEEL_DELTA })
  await sleep(SETTLE_MS)
  const wheeled = await zoomLevel()
  check('a roda do mouse no fundo dá zoom', wheeled !== start, { start, wheeled })
}

async function checkPanAndCardDrag() {
  const box = await evaluate(`(() => { const b = ${PAGE}.getBoundingClientRect(); return { x: b.left + 40, y: b.bottom - 120 } })()`)
  const before = await worldTransform()
  await mouseDrag(box, { x: box.x + PAN_DELTA_PX, y: box.y })
  check('arrastar o fundo move a câmera', (await worldTransform()) !== before, { before, after: await worldTransform() })
  const position = () => evaluate(`JSON.parse(JSON.stringify(${CANVAS_JS}.taskPositions['CV-1'] ?? null))`)
  const grab = await evaluate(`(() => { const b = ${CARD('CV-1')}.getBoundingClientRect(); return { x: b.left + ${CARD_PADDING_GRAB_PX}, y: b.top + b.height / 2 } })()`)
  const startPos = await evaluate(`(() => { const c = ${CARD('CV-1')}; return { x: parseFloat(c.style.left), y: parseFloat(c.style.top) } })()`)
  await mouseDrag(grab, { x: grab.x + CARD_DRAG_PX, y: grab.y })
  const moved = await position()
  check('arrastar o cartão grava a nova posição da tarefa', moved !== null && moved.x > startPos.x, { startPos, moved })
  await clickElement(BY_TESTID('live-canvas-organize'))
  check('organizar descarta as posições manuais', (await position()) === null)
}

async function checkLanguage() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const aria = await evaluate(`document.querySelector('[role=toolbar][data-canvas-chrome]')?.getAttribute('aria-label') ?? null`)
  check('a barra do canvas troca de idioma sem recarregar', aria === (await translate('liveCanvas.toolbarAria')) && aria !== null, aria)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1600, 1000)
await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
const project = await selectBaseProject(evaluate, { composer: false })
await seedTasks(project.id)
await navigate(CANVAS_PAGE)
await waitUntil(() => exists(PAGE), LOAD_TIMEOUT_MS)
info('canvas montado', { page: await exists(PAGE), cards: await cardIds() })
await checkVisibleTasks()
await checkSearch()
await checkExpandAndConnections()
await checkZoom()
await checkPanAndCardDrag()
await checkLanguage()
const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
