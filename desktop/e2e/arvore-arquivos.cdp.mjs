// E2E do painel da árvore de arquivos. Uso (via arvore-arquivos-rodar.sh): node e2e/arvore-arquivos.cdp.mjs
// App Tauri real num projeto git descartável: coluna Files, filtro, teclado, menu de contexto, alterados,
// abas do panel, arrasto de arquivo, redimensionamento e troca de idioma. Teclado e mouse reais do CDP.
import { rmSync } from 'node:fs'
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 400
const LOAD_TIMEOUT_MS = 10000
const PROJECT_NAME = 'Arvore E2E'
const CODE_DIR = 'src'
const CODE_FILE = 'src/app.ts'
const NOTES_FILE = 'notes.md'
const UNTRACKED_FILE = 'novo.txt'
const FILTER_TEXT = 'notes'
const DRAG_DISTANCE_PX = 40
const RESIZE_DELTA_PX = 60
const CTRL = 2
const SHIFT = 8
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TREE_JS = STORE_JS('workspaceTree')
const BY_TESTID = (id) => `document.querySelector(${JSON.stringify(`[data-testid="${id}"]`)})`
const PANEL = BY_TESTID('workspace-tree-panel')
const NODE = (path) => BY_TESTID(`tree-node-${path}`)
const CHANGED = (path) => BY_TESTID(`tree-changed-${path}`)
const MENU = BY_TESTID('workspace-tree-context-menu')
const MENU_ACTION = (action) => `${MENU}?.querySelector('[data-tree-menu-action=${action}]')`
const PANEL_TABS = `[...document.querySelectorAll('[data-testid="panel-tab-file"] [role=tab]')]`
const TAB_MENU_ACTION = (action) => `[...(${BY_TESTID('editor-tab-context-menu')}?.querySelectorAll('[role=menuitem]') ?? [])].find((b) => b.textContent.trim() === ${T_JS}('workspaceTree.tabMenu.${action}'))`

const SIDE_JS = STORE_JS('sidePanel')
const DIFF_TAB = BY_TESTID('panel-tab-diff')

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-arvore-arquivos.md',
  title: 'Árvore de arquivos · painel, menu, alterados e arrasto',
  scriptName: 'arvore-arquivos.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/arvore-arquivos-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const activeTestId = () => evaluate(`document.activeElement?.dataset?.testid ?? null`)
const centerOf = (js) => evaluate(`(() => { const b = ${js}.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)

async function pressKey(key, code, keyCode, modifiers = 0) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, modifiers })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode, modifiers })
  await sleep(SETTLE_MS)
}
const pressEscape = () => pressKey('Escape', 'Escape', 27)
const pressArrowDown = () => pressKey('ArrowDown', 'ArrowDown', 40)
const pressArrowUp = () => pressKey('ArrowUp', 'ArrowUp', 38)
const pressArrowRight = () => pressKey('ArrowRight', 'ArrowRight', 39)

async function mouse(type, point, button = 'left', buttons = 0) {
  await send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button, buttons, clickCount: 1 })
}

async function clickWith(js, modifiers) {
  const point = await centerOf(js)
  for (const type of ['mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button: 'left', clickCount: 1, modifiers })
  }
  await sleep(SETTLE_MS)
}

async function rightClick(js) {
  const point = await centerOf(js)
  await mouse('mousePressed', point, 'right', 2)
  await mouse('mouseReleased', point, 'right')
  await sleep(SETTLE_MS)
}

async function clickAt(point) {
  await mouse('mousePressed', point, 'left', 1)
  await mouse('mouseReleased', point)
  await sleep(SETTLE_MS)
}

async function typeText(text) {
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}

async function openColumn() {
  await evaluate(`${TREE_JS}.closeAllFiles(); ${TREE_JS}.setOpen(true)`)
  await waitUntil(() => exists(NODE(NOTES_FILE)), LOAD_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

const diffState = () => evaluate(`({ diff: ${SIDE_JS}.isDiffActive, onlyChanged: ${TREE_JS}.onlyChanged })`)

async function checkColumnAndHeader() {
  await openColumn()
  await waitUntil(() => evaluate(`${TREE_JS}.changedCount === 2`), LOAD_TIMEOUT_MS)
  const badge = await evaluate(`${BY_TESTID('workspace-tree-changed-count')}?.textContent.trim() ?? null`)
  check('o botão de alterados conta os dois arquivos', badge === '2', badge)
  check('sem worktrees o escopo é só o selo do projeto', !(await exists(BY_TESTID('workspace-tree-switch-scope'))) && (await evaluate(`${PANEL}.textContent.includes(${T_JS}('workspaceTree.projectBadge'))`)))
  const layout = await evaluate(`(() => {
    const box = (el) => el.getBoundingClientRect()
    const bar = box(${BY_TESTID('app-top-bar')})
    const panel = box(${PANEL})
    const toggle = box(${BY_TESTID('workspace-tree-only-changed')})
    const header = box(${PANEL}.querySelector('header'))
    return { barBottom: bar.bottom, barRight: bar.right, width: innerWidth, panelTop: panel.top, toggleTop: toggle.top, headerBottom: header.bottom, tabs: ${PANEL}.querySelectorAll('[role=tab]').length }
  })()`)
  check('a coluna Files fica abaixo da top bar', layout.panelTop >= layout.barBottom, layout)
  check('a top bar vai até a borda direita, com os botões de janela fixos', Math.abs(layout.barRight - layout.width) < 1, layout)
  check('a coluna não tem abas e o botão de alterados fica junto do escopo', layout.tabs === 0 && layout.toggleTop < layout.headerBottom, layout)
  await screenshot('arvore-coluna')
}

async function checkFilterAndKeyboard() {
  await clickElement(BY_TESTID('workspace-tree-filter'))
  await typeText(FILTER_TEXT)
  const RESULTS = `[...(${BY_TESTID('workspace-search-results')}?.querySelectorAll('[data-tree-nav-item]') ?? [])]`
  await waitUntil(() => evaluate(`${RESULTS}.length > 0`), LOAD_TIMEOUT_MS)
  const found = await evaluate(`${RESULTS}.map((n) => n.title)`)
  check('o filtro troca a árvore pelos arquivos que casam', found.includes(NOTES_FILE) && !found.includes(UNTRACKED_FILE), found)
  await pressArrowDown()
  const focused = await evaluate(`document.activeElement?.title ?? null`)
  check('seta para baixo no filtro leva o foco ao primeiro resultado', focused === found[0], { focused, first: found[0] })
  await evaluate(`${TREE_JS}.filterQuery = ''`)
  await sleep(SETTLE_MS)
  await evaluate(`${NODE(CODE_DIR)}.focus()`)
  await pressArrowRight()
  await waitUntil(() => exists(NODE(CODE_FILE)), LOAD_TIMEOUT_MS)
  check('seta para a direita numa pasta a expande', await exists(NODE(CODE_FILE)))
}

async function checkContextMenu() {
  await rightClick(NODE(NOTES_FILE))
  const first = await evaluate(`${MENU}?.querySelector('[role=menuitem]')?.textContent.trim() ?? null`)
  check('o menu de um arquivo abre com o foco em "abrir"', first === (await translate('workspaceTree.treeMenu.open')) && (await evaluate(`document.activeElement === ${MENU_ACTION('open')}`)), first)
  await pressArrowDown()
  check('setas percorrem os itens do menu', await evaluate(`document.activeElement === ${MENU_ACTION('openFull')}`))
  await pressEscape()
  check('Esc fecha só o menu, devolve o foco ao arquivo e mantém a coluna', !(await exists(MENU)) && (await activeTestId()) === `tree-node-${NOTES_FILE}` && (await exists(PANEL)))
  await rightClick(NODE(CODE_DIR))
  const dirFirst = await evaluate(`${MENU}?.querySelector('[role=menuitem]')?.textContent.trim() ?? null`)
  check('o menu de uma pasta aberta oferece recolher', dirFirst === (await translate('workspaceTree.treeMenu.collapse')), dirFirst)
  const panelBox = await evaluate(`(() => { const b = ${PANEL}.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + 20 } })()`)
  await clickAt(panelBox)
  check('clique fora fecha o menu de contexto', !(await exists(MENU)))
}

async function checkOpenFromMenu() {
  await rightClick(NODE(NOTES_FILE))
  await clickElement(MENU_ACTION('open'))
  await waitUntil(() => evaluate(`${TREE_JS}.fileData?.relativePath === ${JSON.stringify(NOTES_FILE)}`), LOAD_TIMEOUT_MS)
  info('estado após abrir pelo menu', await evaluate(`({ active: ${TREE_JS}.activeFilePath, open: [...${TREE_JS}.openFiles], items: ${PANEL_TABS}.map((b) => b.title) })`))
  check('abrir pelo menu abre o arquivo no panel, com a coluna ao lado', (await evaluate(`${TREE_JS}.activeFilePath`)) === NOTES_FILE && (await exists(BY_TESTID('workspace-editor-pane'))) && (await exists(PANEL)))
  check('o arquivo aparece nas abas do panel', (await evaluate(`${PANEL_TABS}.map((b) => b.title)`)).includes(NOTES_FILE))
  await rightClick(`${PANEL_TABS}.find((b) => b.title === ${JSON.stringify(NOTES_FILE)})`)
  check('o menu de uma aba traz fixar e fechar', (await exists(TAB_MENU_ACTION('pin'))) && (await exists(TAB_MENU_ACTION('close'))))
  await clickElement(TAB_MENU_ACTION('pin'))
  check('fixar pelo menu fixa a aba', await evaluate(`${TREE_JS}.pinnedFiles.has(${JSON.stringify(NOTES_FILE)})`))
  await screenshot('arvore-abas')
}

async function checkChangedList() {
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
  await waitUntil(() => exists(CHANGED(CODE_FILE)), LOAD_TIMEOUT_MS)
  check('os arquivos alterados vêm desmarcados', await evaluate(`[...${PANEL}.querySelectorAll('input[type=checkbox]')].every((box) => !box.checked)`))
  const letters = await evaluate(`[${JSON.stringify(CODE_FILE)}, ${JSON.stringify(UNTRACKED_FILE)}].map((p) => document.querySelector('[data-testid="tree-changed-' + p + '"]')?.lastElementChild?.textContent.trim() ?? null)`)
  check('só alterados lista o modificado (M) e o novo (U)', letters[0] === 'M' && letters[1] === 'U', letters)
  await clickElement(CHANGED(CODE_FILE))
  await sleep(SETTLE_MS)
  check('clicar num alterado o seleciona no diff', (await evaluate(`${CHANGED(CODE_FILE)}.getAttribute('aria-selected') === 'true' && ${SIDE_JS}.isDiffActive`)) === true)
  // A lista vem ordenada com o novo arquivo antes do modificado: do último, a seta para cima sobe um item.
  await evaluate(`${CHANGED(CODE_FILE)}.focus()`)
  await pressArrowUp()
  check('setas percorrem a lista de alterados', (await activeTestId()) === `tree-changed-${UNTRACKED_FILE}`)
  await checkMultiSelect()
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
  await sleep(SETTLE_MS)
  const left = await diffState()
  check('sair do modo de alterados fecha a aba de diff', !left.diff && !left.onlyChanged, left)
}

// A lista traz o arquivo novo antes do modificado.
async function checkMultiSelect() {
  const checked = () => evaluate(`[...${PANEL}.querySelectorAll('[data-file-path] input')].map((box) => box.checked)`)
  const is = async (label, expected) => {
    const found = await checked()
    check(label, JSON.stringify(found) === JSON.stringify(expected), found)
  }
  await clickWith(CHANGED(UNTRACKED_FILE), CTRL)
  await is('Ctrl+clique marca um arquivo', [true, false])
  await clickWith(CHANGED(UNTRACKED_FILE), CTRL)
  await is('Ctrl+clique de novo desmarca', [false, false])
  await clickWith(CHANGED(CODE_FILE), SHIFT)
  await is('Shift+clique marca o intervalo', [true, true])
  await clickElement(`${PANEL}.querySelector('[data-file-path="${CODE_FILE}"] input')`)
  await is('clique na caixa desmarca só ela', [true, false])
  await evaluate(`${CHANGED(CODE_FILE)}.focus()`)
  await pressKey(' ', 'Space', 32)
  await is('Espaço marca o arquivo com foco', [true, true])
  await clickWith(`${PANEL}.querySelector('[data-file-path="${UNTRACKED_FILE}"] input')`, SHIFT)
  await is('Shift+clique na caixa aplica o novo estado ao intervalo', [false, false])
  await evaluate(`${CHANGED(CODE_FILE)}.focus()`)
  await pressKey('a', 'KeyA', 65, CTRL)
  await is('Ctrl+A marca todos', [true, true])
}

async function checkDiffModeSync() {
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
  await sleep(SETTLE_MS)
  const opened = await diffState()
  check('o botão de alterados abre o diff no panel', opened.diff && opened.onlyChanged, opened)
  await evaluate(`${TREE_JS}.closeOpenFile(${TREE_JS}.activeFilePath)`)
  await sleep(SETTLE_MS)
  const closed = await diffState()
  check('fechar a aba de diff volta a coluna para os arquivos', !closed.diff && !closed.onlyChanged, closed)
}

async function checkKeptDiff() {
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
  await sleep(SETTLE_MS)
  await rightClick(`${DIFF_TAB}.querySelector('[role=tab]')`)
  await clickElement(TAB_MENU_ACTION('keep'))
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
  await sleep(SETTLE_MS)
  const left = await diffState()
  check('a aba de diff mantida continua aberta ao voltar aos arquivos', !left.diff && !left.onlyChanged && (await exists(DIFF_TAB)), left)
}

async function checkDeleteClosesTab() {
  const before = await evaluate(`${PANEL_TABS}.map((b) => b.title)`)
  await clickElement(NODE(UNTRACKED_FILE))
  await sleep(SETTLE_MS)
  await evaluate(`${PANEL_TABS}.find((b) => b.title === ${JSON.stringify(UNTRACKED_FILE)})?.focus()`)
  await pressKey('Delete', 'Delete', 46)
  const after = await evaluate(`${PANEL_TABS}.map((b) => b.title)`)
  check('Delete numa aba a fecha', before.includes(UNTRACKED_FILE) && !after.includes(UNTRACKED_FILE), { before, after })
}

async function checkFileDrag() {
  const activeBefore = await evaluate(`${TREE_JS}.activeFilePath`)
  const start = await centerOf(NODE(UNTRACKED_FILE))
  await mouse('mousePressed', start, 'left', 1)
  await mouse('mouseMoved', { x: start.x - DRAG_DISTANCE_PX, y: start.y + DRAG_DISTANCE_PX }, 'left', 1)
  await sleep(SETTLE_MS)
  const ghost = await evaluate(`${BY_TESTID('file-drag-ghost')}?.textContent.trim() ?? null`)
  check('arrastar um arquivo mostra o fantasma com o nome', ghost === UNTRACKED_FILE, ghost)
  await mouse('mouseReleased', { x: start.x - DRAG_DISTANCE_PX, y: start.y + DRAG_DISTANCE_PX })
  await sleep(SETTLE_MS)
  check('soltar some com o fantasma e não abre o arquivo arrastado', !(await exists(BY_TESTID('file-drag-ghost'))) && (await evaluate(`${TREE_JS}.activeFilePath`)) === activeBefore)
}

async function checkResize() {
  const before = await evaluate(`${PANEL}.offsetWidth`)
  const handle = await evaluate(`(() => { const b = ${PANEL}.getBoundingClientRect(); return { x: b.left + 1, y: b.top + b.height / 2 } })()`)
  await mouse('mousePressed', handle, 'left', 1)
  await mouse('mouseMoved', { x: handle.x - RESIZE_DELTA_PX, y: handle.y }, 'left', 1)
  await mouse('mouseReleased', { x: handle.x - RESIZE_DELTA_PX, y: handle.y })
  await sleep(SETTLE_MS)
  const after = await evaluate(`${TREE_JS}.width`)
  check('arrastar a borda da coluna alarga o painel', after - before === RESIZE_DELTA_PX, { before, after })
  await evaluate(`${TREE_JS}.resetWidth()`)
}

async function checkCloseButton() {
  await openColumn()
  await clickElement(BY_TESTID('workspace-tree-close'))
  await sleep(SETTLE_MS)
  check('o X fecha a coluna Files', !(await exists(PANEL)))
}

async function checkLiveLanguage() {
  await openColumn()
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  await rightClick(NODE(NOTES_FILE))
  const first = await evaluate(`${MENU}?.querySelector('[role=menuitem]')?.textContent.trim() ?? null`)
  check('o menu de contexto troca de idioma sem recarregar', first === (await translate('workspaceTree.treeMenu.open')) && first !== 'Abrir', first)
  await pressEscape()
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

const folder = createGitRepo(
  'vokia-e2e-arvore-',
  { [CODE_FILE]: 'export const answer = 42\n', [NOTES_FILE]: '# Notas\n' },
  { [CODE_FILE]: 'export const answer = 43\n', [UNTRACKED_FILE]: 'novo\n' },
)
info('repositório', folder)
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1600, 1000)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
  await selectFolderProject(evaluate, { name: PROJECT_NAME, folder, storeJs: STORE_JS })
  await checkColumnAndHeader()
    await openColumn()
  await checkFilterAndKeyboard()
  await checkContextMenu()
  await checkOpenFromMenu()
  await checkChangedList()
  await checkDeleteClosesTab()
  await checkDiffModeSync()
  await checkKeptDiff()
  await openColumn()
  await checkFileDrag()
  await checkResize()
  await checkCloseButton()
  await checkLiveLanguage()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
