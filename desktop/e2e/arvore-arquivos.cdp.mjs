// E2E do painel da árvore de arquivos. Uso (via arvore-arquivos-rodar.sh): node e2e/arvore-arquivos.cdp.mjs
// App Tauri real num projeto git descartável: popup e fixação, filtro, teclado, menu de contexto, alterados,
// editores abertos, arrasto de arquivo, redimensionamento e troca de idioma. Teclado e mouse reais do CDP.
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
const OPEN_EDITORS = BY_TESTID('workspace-open-editors')
const OPEN_EDITOR_ITEMS = `[...(${OPEN_EDITORS}?.querySelectorAll('[data-open-editor-item]') ?? [])]`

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

async function pressKey(key, code, keyCode) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode })
  await sleep(SETTLE_MS)
}
const pressEscape = () => pressKey('Escape', 'Escape', 27)
const pressArrowDown = () => pressKey('ArrowDown', 'ArrowDown', 40)
const pressArrowUp = () => pressKey('ArrowUp', 'ArrowUp', 38)
const pressArrowRight = () => pressKey('ArrowRight', 'ArrowRight', 39)

async function mouse(type, point, button = 'left', buttons = 0) {
  await send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button, buttons, clickCount: 1 })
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

async function openPopup() {
  await evaluate(`${TREE_JS}.setPinned(false); ${TREE_JS}.closeFile(); ${TREE_JS}.open = true`)
  await waitUntil(() => exists(NODE(NOTES_FILE)), LOAD_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

async function checkPopupAndHeader() {
  await openPopup()
  const position = await evaluate(`getComputedStyle(${PANEL}).position`)
  check('solto, o painel abre como popup flutuante', position === 'fixed', position)
  await waitUntil(() => evaluate(`${TREE_JS}.changedCount === 2`), LOAD_TIMEOUT_MS)
  const badge = await evaluate(`${BY_TESTID('workspace-tree-changed-count')}?.textContent.trim() ?? null`)
  check('o botão de alterados conta os dois arquivos', badge === '2', badge)
  check('sem worktrees o escopo é só o selo do projeto', !(await exists(BY_TESTID('workspace-tree-switch-scope'))) && (await evaluate(`${PANEL}.textContent.includes(${T_JS}('workspaceTree.projectBadge'))`)))
  await screenshot('arvore-popup')
}

async function checkPinnedPlacement() {
  await evaluate(`${TREE_JS}.setPinned(true)`)
  await sleep(SETTLE_MS)
  const layout = await evaluate(`(() => {
    const box = (el) => el.getBoundingClientRect()
    const bar = box(${BY_TESTID('app-top-bar')})
    const panel = box(${PANEL})
    const toggle = box(${BY_TESTID('workspace-tree-only-changed')})
    const header = box(${PANEL}.querySelector('header'))
    return { barBottom: bar.bottom, barRight: bar.right, width: innerWidth, panelTop: panel.top, toggleTop: toggle.top, headerBottom: header.bottom, tabs: ${PANEL}.querySelectorAll('[role=tab]').length }
  })()`)
  check('fixado, o painel fica abaixo da top bar', layout.panelTop >= layout.barBottom, layout)
  check('a top bar vai até a borda direita, com os botões de janela fixos', Math.abs(layout.barRight - layout.width) < 1, layout)
  check('o painel não tem abas e o botão de alterados fica junto do escopo', layout.tabs === 0 && layout.toggleTop >= layout.headerBottom, layout)
  await screenshot('arvore-fixado')
  await evaluate(`${TREE_JS}.setPinned(false)`)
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
  check('Esc fecha só o menu, devolve o foco ao arquivo e mantém o popup', !(await exists(MENU)) && (await activeTestId()) === `tree-node-${NOTES_FILE}` && (await exists(PANEL)))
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
  info('estado após abrir pelo menu', await evaluate(`({ active: ${TREE_JS}.activeFilePath, pinned: ${TREE_JS}.pinned, open: [...${TREE_JS}.openFiles], items: ${OPEN_EDITOR_ITEMS}.map((b) => b.title) })`))
  check('abrir pelo menu abre o arquivo e fixa o painel ao lado', (await evaluate(`${TREE_JS}.activeFilePath`)) === NOTES_FILE && (await evaluate(`${TREE_JS}.pinned`)))
  check('o arquivo aparece em editores abertos', (await evaluate(`${OPEN_EDITOR_ITEMS}.map((b) => b.title)`)).includes(NOTES_FILE))
  await rightClick(`${OPEN_EDITOR_ITEMS}.find((b) => b.title === ${JSON.stringify(NOTES_FILE)})`)
  check('o menu de um editor aberto traz fixar e fechar a aba', (await exists(MENU_ACTION('pinTab'))) && (await exists(MENU_ACTION('closeTab'))))
  await clickElement(MENU_ACTION('pinTab'))
  check('fixar pelo menu fixa a aba', await evaluate(`${TREE_JS}.pinnedFiles.has(${JSON.stringify(NOTES_FILE)})`))
  await screenshot('arvore-editores-abertos')
}

async function checkChangedList() {
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
  const letters = await evaluate(`[${JSON.stringify(CODE_FILE)}, ${JSON.stringify(UNTRACKED_FILE)}].map((p) => document.querySelector('[data-testid="tree-changed-' + p + '"]')?.lastElementChild?.textContent.trim() ?? null)`)
  check('só alterados lista o modificado (M) e o novo (U)', letters[0] === 'M' && letters[1] === 'U', letters)
  await clickElement(CHANGED(CODE_FILE))
  await waitUntil(() => evaluate(`${TREE_JS}.fileData?.relativePath === ${JSON.stringify(CODE_FILE)}`), LOAD_TIMEOUT_MS)
  check('clicar num alterado abre o arquivo', (await evaluate(`${TREE_JS}.activeFilePath`)) === CODE_FILE)
  // A lista vem ordenada com o novo arquivo antes do modificado: do último, a seta para cima sobe um item.
  await evaluate(`${CHANGED(CODE_FILE)}.focus()`)
  await pressArrowUp()
  check('setas percorrem a lista de alterados', (await activeTestId()) === `tree-changed-${UNTRACKED_FILE}`)
  await clickElement(BY_TESTID('workspace-tree-only-changed'))
}

async function checkDeleteClosesTab() {
  const before = await evaluate(`${OPEN_EDITOR_ITEMS}.map((b) => b.title)`)
  // A navegação por setas na lista de alterados deixou o arquivo novo na aba de prévia, no lugar do modificado.
  await evaluate(`${OPEN_EDITOR_ITEMS}.find((b) => b.title === ${JSON.stringify(UNTRACKED_FILE)})?.focus()`)
  await pressKey('Delete', 'Delete', 46)
  const after = await evaluate(`${OPEN_EDITOR_ITEMS}.map((b) => b.title)`)
  check('Delete num editor aberto fecha a aba', before.includes(UNTRACKED_FILE) && !after.includes(UNTRACKED_FILE), { before, after })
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
  const before = await evaluate(`${TREE_JS}.width`)
  const handle = await evaluate(`(() => { const b = ${PANEL}.getBoundingClientRect(); return { x: b.left + 1, y: b.top + b.height / 2 } })()`)
  await mouse('mousePressed', handle, 'left', 1)
  await mouse('mouseMoved', { x: handle.x - RESIZE_DELTA_PX, y: handle.y }, 'left', 1)
  await mouse('mouseReleased', { x: handle.x - RESIZE_DELTA_PX, y: handle.y })
  await sleep(SETTLE_MS)
  const after = await evaluate(`${TREE_JS}.width`)
  check('arrastar a borda fixada alarga o painel', after - before === RESIZE_DELTA_PX, { before, after })
  await evaluate(`${TREE_JS}.setWidth(${before})`)
}

async function checkPopupDismiss() {
  await openPopup()
  await evaluate(`document.body.focus()`)
  await pressEscape()
  check('Esc fecha o popup sem arquivo aberto', !(await exists(PANEL)))
  await openPopup()
  await clickAt({ x: 20, y: 300 })
  check('clique fora fecha o popup', !(await exists(PANEL)))
}

async function checkLiveLanguage() {
  await openPopup()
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
  await checkPopupAndHeader()
  await checkPinnedPlacement()
  await openPopup()
  await checkFilterAndKeyboard()
  await checkContextMenu()
  await checkOpenFromMenu()
  await checkChangedList()
  await checkDeleteClosesTab()
  await checkFileDrag()
  await checkResize()
  await checkPopupDismiss()
  await checkLiveLanguage()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
