// E2E do editor de arquivos do workspace. Uso (via editor-arquivos-rodar.sh): node e2e/editor-arquivos.cdp.mjs
// App Tauri real num projeto git descartável: abas, ordem de abertura (prévia, diff, texto), status do git, diff, edição com Ctrl+S, prévia de markdown,
// menu da aba, trecho selecionado virando card e troca de idioma ao vivo. Teclado e mouse reais do CDP.
import { readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const PROJECT_NAME = 'Editor E2E'
const CODE_FILE = 'src/app.ts'
const MARKDOWN_FILE = 'notes.md'
const HTML_FILE = 'page.html'
const IMAGE_FILE = 'logo.svg'
const DELETED_FILE = 'removed.html'
const UNCHANGED_FILE = 'stable.ts'
const svgOf = (color) => `<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><rect width="80" height="80" fill="${color}"/></svg>\n`
const COMMITTED_CODE = 'export const answer = 42\nexport function double(value: number) {\n  return value * 2\n}\n'
const ADDED_LINE = 'export const extra = true'
const TYPED_TEXT = '// editado no E2E\n'
const DISCARDED_TEXT = '// descartado\n'
const MARKDOWN_HEADING = 'Notas do projeto'
const SELECTED_SNIPPET = 'return value * 2'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TREE_JS = STORE_JS('workspaceTree')
const PANE = `document.querySelector('[data-testid=workspace-editor-pane]')`
const TAB = (name) => `[...${PANE}.querySelectorAll('[role=tablist] > div')].find((tab) => tab.querySelector('[role=tab]')?.title === ${JSON.stringify(name)})`
const MENU = `document.querySelector('[data-testid=editor-tab-context-menu]')`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-editor-arquivos.md',
  title: 'Editor de arquivos · abas, diff, edição e idioma',
  scriptName: 'editor-arquivos.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/editor-arquivos-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
function createRepo() {
  const folder = createGitRepo(
    'vokia-e2e-editor-',
    {
      [CODE_FILE]: COMMITTED_CODE,
      [MARKDOWN_FILE]: `# ${MARKDOWN_HEADING}\n\nTexto de apoio.\n`,
      [HTML_FILE]: '<h1>Antes</h1>\n',
      [IMAGE_FILE]: svgOf('red'),
      [DELETED_FILE]: '<h1>Apagado</h1>\n',
      [UNCHANGED_FILE]: COMMITTED_CODE,
    },
    { [CODE_FILE]: `${COMMITTED_CODE}${ADDED_LINE}\n`, [HTML_FILE]: '<h1>Depois</h1>\n', [IMAGE_FILE]: svgOf('blue') },
  )
  rmSync(join(folder, DELETED_FILE))
  return folder
}

async function openFile(path) {
  await evaluate(`${TREE_JS}.openFile(${JSON.stringify(path)})`)
  await waitUntil(() => evaluate(`${TREE_JS}.fileData?.relativePath === ${JSON.stringify(path)} && !${TREE_JS}.fileLoading`), 10000)
  await sleep(SETTLE_MS)
}

async function pressKey(key, code, keyCode, modifiers = 0) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, modifiers })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode, modifiers })
  await sleep(SETTLE_MS)
}
const CTRL = 2

async function rightClick(js) {
  const point = await evaluate(`(() => { const b = ${js}.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'right', clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'right', clickCount: 1 })
  await sleep(SETTLE_MS)
}

async function clickAt(x, y) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS)
}

async function checkCodeFile() {
  await openFile(CODE_FILE)
  check('abrir o arquivo mostra o editor com a aba dele', await exists(TAB(CODE_FILE)))
  const letter = await evaluate(`${TAB(CODE_FILE)}.querySelector('[role=tab] span.font-bold')?.textContent.trim() ?? null`)
  check('a aba marca o arquivo alterado com a letra M do git', letter === 'M', letter)
  const pill = await evaluate(`document.querySelector('[data-testid=editor-git-status]')?.textContent.trim() ?? null`)
  const modified = await translate('workspaceTree.gitStatus.modified')
  check('o cabeçalho mostra o status do git traduzido', pill === modified, { pill, modified })
  check('código alterado abre no diff', await exists(`document.querySelector('[data-testid=file-modal-diff]')`))
  await clickElement(`document.querySelector('[data-testid=file-modal-tab-file]')`)
  await sleep(SETTLE_MS)
  const lines = await evaluate(`document.querySelectorAll('[data-testid=file-modal-viewer] > div').length`)
  check('o texto do arquivo aparece numerado linha a linha', lines === `${COMMITTED_CODE}${ADDED_LINE}\n`.split('\n').length, lines)
  await clickElement(`document.querySelector('[data-testid=file-modal-tab-diff]')`)
  await sleep(SETTLE_MS)
  const added = await evaluate(`[...document.querySelectorAll('[data-testid=file-modal-diff] > div')].some((row) => row.textContent.includes('+') && row.textContent.includes(${JSON.stringify(ADDED_LINE)}))`)
  check('a aba diff mostra a linha acrescentada com "+"', added)
  await screenshot('editor-diff')
}

async function checkEditAndSave(folder) {
  await clickElement(`document.querySelector('[data-testid=file-modal-tab-file]')`)
  await sleep(SETTLE_MS)
  await clickElement(`document.querySelector('[data-testid=file-modal-edit]')`)
  await sleep(SETTLE_MS)
  check('editar põe o foco no texto', await evaluate(`document.activeElement?.dataset.testid === 'file-modal-editor'`))
  await send('Input.insertText', { text: TYPED_TEXT })
  await sleep(SETTLE_MS)
  check('digitar marca a aba como não salva e mostra o botão salvar', (await exists(`${TAB(CODE_FILE)}.querySelector('[data-testid=editor-tab-dirty]')`)) && (await exists(`document.querySelector('[data-testid=file-modal-save]')`)))
  await pressKey('s', 'KeyS', 83, CTRL)
  await waitUntil(() => evaluate(`!${TREE_JS}.dirtyFiles.has(${JSON.stringify(CODE_FILE)}) && !${TREE_JS}.fileSaving`), 5000)
  const disk = readFileSync(join(folder, CODE_FILE), 'utf8')
  check('Ctrl+S grava o arquivo no disco', disk.includes(TYPED_TEXT.trim()), disk.slice(0, 60))
  check('depois de salvar a aba deixa de estar suja e o aviso aparece', !(await exists(`${TAB(CODE_FILE)}.querySelector('[data-testid=editor-tab-dirty]')`)) && (await evaluate(`${PANE}.textContent.includes(${JSON.stringify(await translate('workspaceTree.fileModal.saved'))})`)))
  await clickElement(`document.querySelector('[data-testid=file-modal-edit]')`)
  await sleep(SETTLE_MS)
  await send('Input.insertText', { text: DISCARDED_TEXT })
  await clickElement(`document.querySelector('[data-testid=file-modal-cancel-edit]')`)
  await sleep(SETTLE_MS)
  check('cancelar a edição descarta o texto sem tocar o disco', !readFileSync(join(folder, CODE_FILE), 'utf8').includes(DISCARDED_TEXT) && !(await exists(`document.querySelector('[data-testid=file-modal-editor]')`)))
}

async function checkSelectionToCard() {
  await evaluate(`(() => {
    const line = [...document.querySelectorAll('[data-testid=file-modal-viewer] > div')].find((row) => row.textContent.includes(${JSON.stringify(SELECTED_SNIPPET)}))
    const range = document.createRange()
    range.selectNodeContents(line.querySelector('span.pl-3'))
    const selection = window.getSelection()
    selection.removeAllRanges()
    selection.addRange(range)
  })()`)
  const at = await evaluate(`(() => { const b = window.getSelection().getRangeAt(0).getBoundingClientRect(); return { x: b.left + 4, y: b.top + b.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at.x, y: at.y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS)
  check('selecionar um trecho mostra o atalho para Work e card', await exists(`document.querySelector('[data-testid=editor-selection-popover]')`))
  const createCard = await translate('workspaceTree.selection.createCard')
  await clickElement(`[...document.querySelectorAll('[data-testid=editor-selection-popover] button')].find((b) => b.textContent.trim() === ${JSON.stringify(createCard)})`)
  await sleep(SETTLE_MS)
  // O CDP serializa proxy reativo do Vue como objeto vazio: a leitura passa por JSON.
  const draft = await evaluate(`JSON.parse(JSON.stringify(${STORE_JS('backlog')}.requestDraft))`)
  const title = await translate('workspaceTree.selection.cardTitle', { file: 'app.ts' })
  check('o card nasce com o título e o trecho num bloco de código do arquivo', draft?.title === title && draft.description.includes(CODE_FILE) && draft.description.includes(SELECTED_SNIPPET) && draft.description.includes('```ts'), draft)
  await evaluate(`${STORE_JS('backlog')}.discardRequest()`)
  await sleep(SETTLE_MS)
}

async function checkMarkdownPreview() {
  await openFile(MARKDOWN_FILE)
  // O markdown do app rebaixa os títulos dois níveis: `#` vira h3.
  const heading = await evaluate(`document.querySelector('[data-testid=file-modal-preview-markdown] :is(h1, h2, h3, h4)')?.textContent.trim() ?? null`)
  check('markdown abre direto na prévia, já renderizado', heading === MARKDOWN_HEADING, heading)
  await evaluate(`${TREE_JS}.keepFileOpen(${JSON.stringify(MARKDOWN_FILE)})`)
  await openFile(CODE_FILE)
  check('as duas abas ficam abertas lado a lado', (await evaluate(`${TREE_JS}.openFiles.length`)) === 2)
}

async function checkTabMenu() {
  await rightClick(TAB(CODE_FILE))
  const labels = await evaluate(`[...(${MENU}?.querySelectorAll('[role=menuitem]') ?? [])].map((item) => item.textContent.trim())`)
  check('o botão direito na aba abre o menu com as dez ações', labels.length === 10, labels)
  await pressKey('Escape', 'Escape', 27)
  check('Esc fecha o menu da aba', !(await exists(MENU)))
  await rightClick(TAB(CODE_FILE))
  await clickAt(8, 8)
  check('clicar fora fecha o menu da aba', !(await exists(MENU)))
  await rightClick(TAB(CODE_FILE))
  await clickElement(`[...${MENU}.querySelectorAll('[role=menuitem]')].find((item) => item.textContent.trim() === ${JSON.stringify(await translate('workspaceTree.tabMenu.pin'))})`)
  await sleep(SETTLE_MS)
  check('fixar pela aba mostra o alfinete nela', (await evaluate(`${TREE_JS}.pinnedFiles.has(${JSON.stringify(CODE_FILE)})`)) && (await exists(`${TAB(CODE_FILE)}.querySelector('svg.text-accent')`)))
  await rightClick(TAB(CODE_FILE))
  await clickElement(`[...${MENU}.querySelectorAll('[role=menuitem]')].find((item) => item.textContent.trim() === ${JSON.stringify(await translate('workspaceTree.tabMenu.closeOthers'))})`)
  await sleep(SETTLE_MS)
  const open = await evaluate(`JSON.parse(JSON.stringify(${TREE_JS}.openFiles))`)
  check('"fechar as outras" deixa só a aba escolhida', open.length === 1 && open[0] === CODE_FILE, open)
}

async function checkLiveLanguage() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const pill = await evaluate(`document.querySelector('[data-testid=editor-git-status]')?.textContent.trim() ?? null`)
  const expected = await translate('workspaceTree.gitStatus.modified')
  check('o status do git troca de idioma sem recarregar', pill === expected && pill !== 'modificado', { pill, expected })
  await rightClick(TAB(CODE_FILE))
  const first = await evaluate(`${MENU}?.querySelector('[role=menuitem]')?.textContent.trim() ?? null`)
  check('o menu da aba abre no novo idioma', first === (await translate('workspaceTree.tabMenu.close')), first)
  await screenshot('editor-en-us')
  await pressKey('Escape', 'Escape', 27)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

async function clickChanged(path) {
  await clickElement(`document.querySelector(${JSON.stringify(`[data-testid="tree-changed-${path}"]`)})`)
  await waitUntil(() => evaluate(`${TREE_JS}.fileData?.relativePath === ${JSON.stringify(path)} && !${TREE_JS}.fileLoading`), 10000)
  await sleep(SETTLE_MS)
}

async function checkOpeningOrder() {
  if (!(await exists(`document.querySelector('[data-testid=workspace-tree-panel]')`))) {
    await evaluate(`${TREE_JS}.toggleOpen()`)
    await sleep(SETTLE_MS)
  }
  await clickElement(`document.querySelector('[data-testid=workspace-tree-only-changed]')`)
  await sleep(SETTLE_MS)
  const cases = [
    [HTML_FILE, 'preview-html', 'HTML alterado abre na prévia, mesmo em "Só alterados"'],
    [IMAGE_FILE, 'preview-image', 'imagem alterada abre na prévia, mesmo em "Só alterados"'],
    [DELETED_FILE, 'diff', 'arquivo apagado abre no diff, sem prévia vazia'],
    [CODE_FILE, 'diff', 'código alterado, sem prévia, abre no diff'],
  ]
  for (const [path, view, label] of cases) {
    await clickChanged(path)
    check(label, await exists(`document.querySelector('[data-testid=file-modal-${view}]')`), path)
    await screenshot(`editor-ordem-${path.replace(/\W/g, '-')}`)
  }
  await openFile(UNCHANGED_FILE)
  check('código sem alteração abre no texto', await exists(`document.querySelector('[data-testid=file-modal-viewer]')`))
}

async function checkDraftReopensEditor() {
  await openFile(CODE_FILE)
  await clickElement(`document.querySelector('[data-testid=file-modal-tab-file]')`)
  await sleep(SETTLE_MS)
  await clickElement(`document.querySelector('[data-testid=file-modal-edit]')`)
  await sleep(SETTLE_MS)
  await openFile(MARKDOWN_FILE)
  await openFile(CODE_FILE)
  check('voltar a um arquivo em edição reabre o editor, não o diff', await exists(`document.querySelector('[data-testid=file-modal-editor]')`))
  await clickElement(`document.querySelector('[data-testid=file-modal-cancel-edit]')`)
  await sleep(SETTLE_MS)
}

const folder = createRepo()
info('repositório', folder)
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1600, 1000)
  await sleep(SETTLE_MS)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
  await selectFolderProject(evaluate, { name: PROJECT_NAME, folder, storeJs: STORE_JS })
  await checkCodeFile()
  await checkEditAndSave(folder)
  await checkSelectionToCard()
  await screenshot('editor-codigo')
  await checkMarkdownPreview()
  await checkTabMenu()
  await checkLiveLanguage()
  await checkOpeningOrder()
  await checkDraftReopensEditor()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
