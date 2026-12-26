// E2E do quadro de tarefas: colunas, busca, filtros, ordenação, coluna Done, arrasto com ponteiro, seleção e atalhos.
// Uso (via quadro-rodar.sh): node e2e/quadro.cdp.mjs <pre|run|post|report> <fase>
// Fase única "quadro": cria dois projetos pelo backend real, semeia cards no primeiro e confere a tela em pt-BR e en-US.
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { applyLanguage, createCdp, dismissCornerOverlays, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-quadro'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2equadro'
const POLL_MS = 150
const WAIT_MS = 15000
const SETTLE_MS = 300
const DAY_MS = 86_400_000
const OLD_DONE_DAYS = 40
const DRAG_STEPS = 8
// O ícone precisa existir no catálogo de ícones do projeto.
const PROJECT_SYMBOL = 'folder'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const T_JS = `${GLOBALS_JS}.$t`
const BACKLOG = STORE('backlog')
const DONE_STORAGE_KEY = (projectId) => `vokia.tasks.doneCollapsed.${projectId}`
const COLUMN = (name) => `document.querySelector('[data-drop-column="${name}"]')`
const CARD = (id) => `document.querySelector('[data-card-id="${id}"]')`
const TESTID = (id) => `document.querySelector('[data-testid="${id}"]')`
const GRID = TESTID('board-grid')
const GROUP_LABELS = `[...${COLUMN('Done')}.querySelectorAll(':scope > .uppercase')].map((element) => element.textContent.replace(/\\s+/g, ' ').trim())`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-quadro.md',
  title: 'Quadro de tarefas · colunas, filtros, Done e arrasto',
  scriptName: 'quadro.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/quadro-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, clickElement, send } = cdp

const item = (id, title, extra = {}) => ({
  id,
  title,
  type: 'task',
  state: 'vazio',
  tags: [],
  who: 'voce',
  by: 'e2e',
  origin: 'usuario',
  questions: [],
  micro: [],
  criteria: [],
  activity: [],
  links: [],
  ...extra,
})

const NOW = Date.now()
const ITEMS = [
  item('Q-1', 'Alfa', { column: 'Backlog', tags: ['ui'] }),
  item('Q-2', 'Beta', { column: 'Backlog', type: 'feature' }),
  item('Q-3', 'Gama', { column: 'Backlog' }),
  item('Q-4', 'Delta', { column: 'Ready' }),
  item('Q-5', 'Épsilon', { column: 'Done', closedAt: NOW }),
  item('Q-6', 'Zeta', { column: 'Done', closedAt: NOW - OLD_DONE_DAYS * DAY_MS }),
]

async function waitUntilTrue(read, description) {
  const deadline = Date.now() + WAIT_MS
  let last
  while (Date.now() < deadline) {
    last = await read()
    if (last) return last
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | último=${JSON.stringify(last)}`)
}

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const columnCards = (name) => evaluate(`[...${COLUMN(name)}.querySelectorAll('[data-card-id]')].map((card) => card.dataset.cardId)`)
const storeColumn = (id) => evaluate(`${BACKLOG}.items.find((entry) => entry.id === ${JSON.stringify(id)})?.column ?? null`)
const exists = (js) => evaluate(`Boolean(${js})`)
const activeTestId = () => evaluate('document.activeElement?.dataset?.testid ?? null')

async function press(key, code = key) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, text: key.length === 1 ? key : undefined })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code })
  await sleep(SETTLE_MS)
}

async function centerOf(elementJs) {
  const point = await evaluate(`(() => {
    const element = ${elementJs}
    if (!element) return null
    element.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    const box = element.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2, top: box.top + 4, bottom: box.bottom - 4 }
  })()`)
  if (point === null) throw new Error(`elemento não encontrado: ${elementJs}`)
  return point
}

const mouse = (type, { x, y }, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', ...extra })

// Arrasta com eventos reais de ponteiro: o quadro só ergue o card depois do limiar de distância.
async function dragTo(fromJs, to, { beforeDrop } = {}) {
  const from = await centerOf(fromJs)
  await mouse('mouseMoved', from, { button: 'none' })
  await mouse('mousePressed', from, { buttons: 1, clickCount: 1 })
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    const ratio = step / DRAG_STEPS
    await mouse('mouseMoved', { x: from.x + (to.x - from.x) * ratio, y: from.y + (to.y - from.y) * ratio }, { buttons: 1 })
    await sleep(30)
  }
  const during = beforeDrop ? await beforeDrop() : null
  await mouse('mouseReleased', to, { buttons: 0, clickCount: 1 })
  await sleep(SETTLE_MS)
  return during
}

async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  await evaluate(`${STORE('projects')}.load()`)
}

async function addProject(name, folder) {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

async function seed(projectId) {
  for (const entry of ITEMS) {
    const saved = await invoke('save_backlog_item', { projectId, item: entry })
    if (saved.err !== undefined) throw new Error(`save_backlog_item(${entry.id}) falhou: ${JSON.stringify(saved.err)}`)
  }
}

async function openBoard(projectId) {
  await selectProject(projectId)
  await evaluate(`${STORE('navigation')}.goTo('backlog')`)
  await waitUntilTrue(() => exists(GRID), 'quadro montado')
  await evaluate(`${BACKLOG}.load(${projectId})`)
  await waitUntilTrue(async () => (await evaluate(`${BACKLOG}.loading`)) === false, 'carga do backlog')
  await sleep(SETTLE_MS)
}

async function screenshot(name) {
  const shot = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(shot.data, 'base64'))
}

// O aviso de atualização dos CLIs cobre a coluna Done e só dá para dispensar depois que a consulta responde.
async function closeCornerOverlays() {
  await evaluate(`${STORE('providers')}.checkUpdates().then(() => null)`)
  await dismissCornerOverlays(evaluate)
}

async function checkColumns() {
  const layout = {}
  for (const name of ['Backlog', 'Ready', 'In progress', 'In review']) layout[name] = await columnCards(name)
  check('cada card semeado aparece na sua coluna', JSON.stringify(layout) === JSON.stringify({ Backlog: ['Q-1', 'Q-2', 'Q-3'], Ready: ['Q-4'], 'In progress': [], 'In review': [] }), layout)
  const emptyHint = await translate('backlog.emptyColumn')
  check('coluna vazia mostra a dica "Nada aqui"', (await evaluate(`${COLUMN('In progress')}.innerText`)).includes(emptyHint))
  const count = await translate('backlog.page.countOf', { visible: 6, total: 6 })
  check('contador mostra visíveis de total', (await evaluate('document.body.innerText')).includes(count), count)
}

async function checkSearch() {
  await evaluate(`(() => { const input = ${TESTID('backlog-search')}; input.value = 'gama'; input.dispatchEvent(new Event('input')) })()`)
  await sleep(SETTLE_MS)
  check('busca por título filtra o quadro', JSON.stringify(await columnCards('Backlog')) === JSON.stringify(['Q-3']), await columnCards('Backlog'))
  await clickElement(TESTID('backlog-clear-filters'))
  await sleep(SETTLE_MS)
  check('"Limpar" desfaz a busca', (await columnCards('Backlog')).length === 3, await columnCards('Backlog'))
}

async function checkFiltersPopover() {
  await clickElement(TESTID('backlog-filters-toggle'))
  await waitUntilTrue(() => exists(TESTID('filter-type')), 'popover de filtros aberto')
  await evaluate(`(() => { const select = ${TESTID('filter-type')}; select.value = 'feature'; select.dispatchEvent(new Event('change')) })()`)
  await sleep(SETTLE_MS)
  check('filtro de tipo "feature" deixa só Q-2', JSON.stringify(await columnCards('Backlog')) === JSON.stringify(['Q-2']) && (await columnCards('Ready')).length === 0, await columnCards('Backlog'))
  const badge = await evaluate(`${TESTID('backlog-filters-toggle')}.innerText.replace(/\\s+/g, ' ').trim()`)
  check('o botão de filtros mostra 1 filtro ativo', badge.endsWith('1'), badge)
  await evaluate(`${TESTID('filter-type')}.focus()`)
  await press('Escape')
  check('Escape com o foco no popover fecha só o popover e devolve o foco ao botão', !(await exists(TESTID('filter-type'))) && (await activeTestId()) === 'backlog-filters-toggle', await activeTestId())
  await clickElement(TESTID('backlog-filters-toggle'))
  await waitUntilTrue(() => exists(TESTID('filter-type')), 'popover reaberto')
  const outside = await centerOf(COLUMN('In review'))
  await mouse('mousePressed', outside, { buttons: 1, clickCount: 1 })
  await mouse('mouseReleased', outside, { buttons: 0, clickCount: 1 })
  await sleep(SETTLE_MS)
  check('clique fora fecha o popover de filtros', !(await exists(TESTID('filter-type'))))
  await clickElement(TESTID('backlog-clear-filters'))
  await sleep(SETTLE_MS)
  check('limpar filtros volta a mostrar os três cards do Backlog', (await columnCards('Backlog')).length === 3, await columnCards('Backlog'))
}

async function checkSortMenu() {
  await clickElement(TESTID('sort-Backlog'))
  const option = await translate('backlog.page.sortTitleDesc')
  await waitUntilTrue(() => exists(`${COLUMN('Backlog')}.querySelector('[role="menu"]')`), 'menu de ordenação aberto')
  await clickElement(`[...${COLUMN('Backlog')}.querySelectorAll('[role="menuitem"]')].find((button) => button.textContent.trim() === ${JSON.stringify(option)})`)
  await sleep(SETTLE_MS)
  check('ordenar por título (Z–A) reordena a coluna', JSON.stringify(await columnCards('Backlog')) === JSON.stringify(['Q-3', 'Q-2', 'Q-1']), await columnCards('Backlog'))
  check('o menu fecha depois da escolha', !(await exists(`${COLUMN('Backlog')}.querySelector('[role="menu"]')`)))
  const title = await evaluate(`${TESTID('sort-Backlog')}.title`)
  check('o título do botão cita a ordenação atual', title.includes(option), title)
  await clickElement(TESTID('sort-Backlog'))
  await clickElement(`${COLUMN('Backlog')}.querySelector('[role="menuitem"]')`)
  await sleep(SETTLE_MS)
}

async function checkDoneColumn() {
  const labels = await evaluate(GROUP_LABELS)
  const expected = [await translate('backlog.page.doneGroupToday'), await translate('backlog.page.doneGroupOlder', { count: 1 })]
  check('a Done agrupa por período com rótulos traduzidos', JSON.stringify(labels) === JSON.stringify(expected), { labels, expected })
  check('o grupo "anteriores" começa fechado', JSON.stringify(await columnCards('Done')) === JSON.stringify(['Q-5']), await columnCards('Done'))
  await clickElement(TESTID('done-older-toggle'))
  await sleep(SETTLE_MS)
  check('abrir "anteriores" mostra o card antigo', JSON.stringify(await columnCards('Done')) === JSON.stringify(['Q-5', 'Q-6']), await columnCards('Done'))
  await clickElement(TESTID('done-collapse-btn'))
  await waitUntilTrue(() => exists(TESTID('done-collapsed-strip')), 'Done recolhida')
  const expandLabel = await evaluate(`${TESTID('done-collapsed-strip')}.querySelector('button').getAttribute('aria-label')`)
  check('a faixa recolhida oferece "Expandir Done" no idioma ativo', expandLabel === (await translate('backlog.page.expandColumn', { column: await translate('backlog.columns.done') })), expandLabel)
  const projectId = await evaluate(`${STORE('projects')}.selected.id`)
  const stored = await evaluate(`localStorage.getItem(${JSON.stringify(DONE_STORAGE_KEY(projectId))})`)
  check('o estado recolhido fica guardado por projeto', stored === 'true', stored)
  await clickElement(`${TESTID('done-collapsed-strip')}.querySelector('button')`)
  await waitUntilTrue(() => exists(TESTID('done-collapse-btn')), 'Done expandida')
}

async function checkDragAcrossColumns() {
  const target = await centerOf(COLUMN('Ready'))
  const during = await dragTo(CARD('Q-1'), { x: target.x, y: target.bottom - 20 }, {
    beforeDrop: () => evaluate(`({ ghost: Boolean(${COLUMN('Ready')}.querySelector('[data-testid="drop-ghost"]')), floating: [...document.querySelectorAll('body > div.fixed [data-card-id]')].length })`),
  })
  check('durante o arrasto aparecem a vaga fantasma e o card flutuante', during.ghost === true && during.floating === 1, during)
  await waitUntilTrue(async () => (await storeColumn('Q-1')) === 'Ready', 'Q-1 em Ready')
  check('soltar em Ready move o card na tela e na store', (await columnCards('Ready')).includes('Q-1') && !(await columnCards('Backlog')).includes('Q-1'), await columnCards('Ready'))
  const listed = await invoke('list_backlog', { projectId: await evaluate(`${STORE('projects')}.selected.id`) })
  const persisted = listed.ok?.items.find((entry) => entry.id === 'Q-1')?.column
  check('o movimento foi gravado no banco', persisted === 'Ready', persisted)
  check('o cursor de arrasto foi limpo', (await evaluate('document.body.style.cursor')) === '')
}

async function checkReorderWithinColumn() {
  const first = await centerOf(CARD('Q-2'))
  await dragTo(CARD('Q-3'), { x: first.x, y: first.top })
  await waitUntilTrue(async () => JSON.stringify(await columnCards('Backlog')) === JSON.stringify(['Q-3', 'Q-2']), 'reordenação no Backlog')
  check('arrastar dentro da coluna reordena (Q-3 antes de Q-2)', true)
}

async function checkBatchBarAboveActionBar() {
  const geometry = await evaluate(`(() => {
    const submit = ${TESTID('batch-triage-submit')}
    const bar = ${TESTID('batch-triage-bar')}.getBoundingClientRect()
    const pill = ${TESTID('action-bar-popups')}.parentElement.querySelector(':scope > form').getBoundingClientRect()
    const box = submit.getBoundingClientRect()
    const at = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
    return { barBottom: bar.bottom, pillTop: pill.top, submitReachable: submit.contains(at) }
  })()`)
  check('a barra de triagem fica acima da ActionBar, sem sobreposição', geometry.barBottom <= geometry.pillTop && geometry.submitReachable, geometry)
  await screenshot('quadro-selecao')
}

async function checkSelectionAndShortcuts() {
  // A caixa de seleção desmarcada só aparece com o mouse sobre o card, como para o usuário.
  await mouse('mouseMoved', await centerOf(CARD('Q-2')), { button: 'none' })
  await sleep(SETTLE_MS)
  const checkbox = `${CARD('Q-2')}.querySelector('[data-testid="card-select"]')`
  const hit = await evaluate(`(() => { const box = ${checkbox}.getBoundingClientRect(); const at = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2); return at?.closest('[data-testid]')?.dataset.testid ?? at?.tagName ?? null })()`)
  await clickElement(checkbox)
  await sleep(SETTLE_MS)
  const marked = await evaluate(`({ checked: ${checkbox}?.getAttribute('aria-checked'), bar: ${TESTID('batch-selected-count')}?.textContent ?? null })`)
  check('marcar um card mostra a barra com 1 selecionado', marked.checked === 'true' && (marked.bar ?? '').includes('1'), { hit, ...marked })
  await checkBatchBarAboveActionBar()
  await evaluate('document.activeElement?.blur()')
  await press('Escape')
  check('Escape no quadro limpa a seleção', !(await exists(TESTID('batch-selected-count'))))
  await press('?')
  check('"?" abre a ajuda de atalhos', await exists(TESTID('board-shortcuts-dialog')))
  const rows = await evaluate(`${TESTID('board-shortcuts-dialog')}.querySelectorAll('dd').length`)
  check('a ajuda lista os seis atalhos', rows === 6, rows)
  await press('Escape')
  check('Escape fecha a ajuda de atalhos', !(await exists(TESTID('board-shortcuts-dialog'))))
  await press('n')
  check('"n" abre o rascunho de pedido novo', (await evaluate(`${BACKLOG}.requestDraft !== null`)) === true)
  await evaluate(`${BACKLOG}.discardRequest()`)
}

async function checkFileDrop() {
  const description = await translate('backlog.relatedFileDescription', { path: 'src/main.ts' })
  await evaluate(`(() => {
    const area = ${GRID}.parentElement.parentElement
    const data = new DataTransfer()
    data.setData('application/x-vokia-file', JSON.stringify({ relativePath: 'src/main.ts' }))
    area.dispatchEvent(new DragEvent('dragover', { dataTransfer: data, bubbles: true, cancelable: true }))
    area.dispatchEvent(new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true }))
  })()`)
  await sleep(SETTLE_MS)
  const draft = await evaluate(`JSON.parse(JSON.stringify(${BACKLOG}.requestDraft))`)
  check('soltar arquivo da árvore cria rascunho citando o caminho', draft?.title === 'main.ts' && draft?.description === description, draft)
  await evaluate(`${BACKLOG}.discardRequest()`)
}

async function checkEmptyBoard(projectId) {
  await openBoard(projectId)
  const suggestions = await evaluate(`[...${TESTID('empty-board-suggestions')}.querySelectorAll('button')].map((button) => button.dataset.testid)`)
  check('quadro vazio oferece as quatro sugestões', suggestions.length === 4, suggestions)
  const steps = await evaluate(`${TESTID('empty-board-flow-guide')}.innerText`)
  check('o guia do fluxo mostra as três etapas traduzidas', steps.includes(await translate('backlog.flowGuide.triageStep')), steps)
  await clickElement(TESTID('empty-board-suggestion-bug'))
  const draft = await evaluate(`JSON.parse(JSON.stringify(${BACKLOG}.requestDraft))`)
  check('a sugestão de bug abre o rascunho com o título traduzido', draft?.title === (await translate('backlog.emptySuggestions.bugDraftTitle')), draft)
  await evaluate(`${BACKLOG}.discardRequest()`)
}

async function checkEnglish(projectId) {
  await openBoard(projectId)
  await applyLanguage(evaluate, 'en-US')
  await sleep(SETTLE_MS)
  const ready = await evaluate(`${COLUMN('Ready')}.getAttribute('aria-label')`)
  check('em en-US as colunas usam o rótulo em inglês', ready === (await translate('backlog.columns.ready')), ready)
  const groups = await evaluate(GROUP_LABELS)
  check('em en-US os grupos da Done saem em inglês', JSON.stringify(groups) === JSON.stringify(['Today', 'Earlier (1)']), groups)
  const collapse = await evaluate(`${TESTID('done-collapse-btn')}.getAttribute('aria-label')`)
  check('em en-US o botão de recolher diz "Collapse Done"', collapse === 'Collapse Done', collapse)
  await screenshot('quadro-en-us')
  await applyLanguage(evaluate, 'pt-BR')
}

const RUN = {
  async quadro() {
    const roots = [mkdtempSync(join(tmpdir(), 'vokia-e2e-quadro-a-')), mkdtempSync(join(tmpdir(), 'vokia-e2e-quadro-b-'))]
    try {
      await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
      await applyLanguage(evaluate, 'pt-BR')
      const filled = await addProject('Quadro A', roots[0])
      const empty = await addProject('Quadro B', roots[1])
      await seed(filled.id)
      await openBoard(filled.id)
      await closeCornerOverlays()
      await checkColumns()
      await checkSearch()
      await checkFiltersPopover()
      await checkSortMenu()
      await checkDoneColumn()
      await screenshot('quadro-pt-br')
      await checkDragAcrossColumns()
      await checkReorderWithinColumn()
      await checkSelectionAndShortcuts()
      await checkFileDrop()
      await checkEmptyBoard(empty.id)
      await checkEnglish(filled.id)
      const errors = await evaluate('window.__errs')
      check('sem exceções não tratadas no WebView', errors.length === 0, errors)
    } finally {
      for (const root of roots) rmSync(root, { recursive: true, force: true })
    }
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
