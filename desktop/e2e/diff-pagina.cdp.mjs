// E2E da página de diff. Uso (via diff-pagina-rodar.sh): node e2e/diff-pagina.cdp.mjs
// App Tauri real num repositório git descartável: lista de mudanças, diff do arquivo e do não rastreado, seleção para
// commit, commit com Ctrl+Enter, desfazer, aba de histórico, comentário de revisão na linha e troca de idioma.
import { spawnSync } from 'node:child_process'
import { rmSync } from 'node:fs'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const LOAD_TIMEOUT_MS = 10000
const PROJECT_NAME = 'Diff E2E'
const CODE_FILE = 'src/app.ts'
const NEW_FILE = 'novo.txt'
const COMMITTED_CODE = 'export const answer = 42\n'
const ADDED_LINE = 'export const extra = true'
const NEW_FILE_LINE = 'arquivo ainda fora do git'
const COMMIT_SUMMARY = 'commit do E2E'
const REVIEW_NOTE = 'revise esta linha'
const CTRL = 2
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const COMMIT_BOX = `document.querySelector('[data-testid=diff-commit-box]')`
const FILE_ROWS = `[...document.querySelectorAll('aside .overflow-y-auto > div')].filter((row) => row.querySelector('input[type=checkbox]'))`
const BY_PATH = (path) => JSON.stringify(`[title="${path}"]`)
const FILE_BUTTON = (path) => `${FILE_ROWS}.map((row) => row.querySelector('button')).find((b) => b?.querySelector(${BY_PATH(path)}))`
const DIFF_LINES = `[...document.querySelectorAll('section .font-mono.text-small > div > div')]`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-diff-pagina.md',
  title: 'Página de diff · mudanças, commit, histórico, revisão e idioma',
  scriptName: 'diff-pagina.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/diff-pagina-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const lineTexts = () => evaluate(`${DIFF_LINES}.map((line) => line.textContent.replace(/\\s+/g, ' ').trim())`)
const fileCount = () => evaluate(`${FILE_ROWS}.length`)
// O botão de commit é o único sem aria-label: o de descrição e o de desfazer só têm ícone.
const COMMIT_BUTTON = `${COMMIT_BOX}.querySelector('button:not([aria-label])')`
const commitButtonText = () => evaluate(`${COMMIT_BUTTON}?.textContent.trim() ?? null`)

function gitLog(folder) {
  return spawnSync('git', ['log', '--format=%s'], { cwd: folder, encoding: 'utf8' }).stdout.trim().split('\n')
}

async function pressKey(key, code, keyCode, modifiers = 0) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, modifiers })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode, modifiers })
  await sleep(SETTLE_MS)
}

async function typeText(text) {
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}

async function checkChanges() {
  await navigate('diff')
  await waitUntil(async () => (await fileCount()) === 2, LOAD_TIMEOUT_MS)
  const badges = await evaluate(`${FILE_ROWS}.map((row) => row.querySelector('button span')?.textContent.trim())`)
  check('a lista mostra o arquivo alterado e o novo com as letras do git', badges.includes('M') && badges.includes('U'), badges)
  const label = await evaluate(`${COMMIT_BOX}.closest('aside').querySelector('label span')?.textContent.trim()`)
  check('o cabeçalho conta os arquivos alterados', label === (await translate('diffPage.changedFiles', { count: 2 })), label)
  await clickElement(FILE_BUTTON(CODE_FILE))
  await waitUntil(async () => (await lineTexts()).some((line) => line.includes(ADDED_LINE)), LOAD_TIMEOUT_MS)
  const lines = await lineTexts()
  check('o diff do arquivo alterado mostra a linha adicionada com +', lines.some((line) => line.includes(`+${ADDED_LINE}`)), lines)
  await clickElement(FILE_BUTTON(NEW_FILE))
  await waitUntil(async () => (await lineTexts()).some((line) => line.includes(NEW_FILE_LINE)), LOAD_TIMEOUT_MS)
  const preview = await lineTexts()
  check('o arquivo fora do git aparece inteiro como linhas adicionadas', preview.length > 0 && preview.every((line) => line.includes('+')), preview)
  await screenshot('diff-mudancas')
}

async function checkCommitSelection() {
  check('nada vem marcado para o commit', (await commitButtonText()).includes('0'), await commitButtonText())
  await clickElement(`${COMMIT_BOX}.closest('aside').querySelector('label input')`)
  const allText = await commitButtonText()
  check('com tudo marcado o botão commita os dois arquivos', allText.includes('2'), allText)
  await clickElement(`${FILE_ROWS}.find((row) => row.querySelector(${BY_PATH(NEW_FILE)})).querySelector('input')`)
  const oneText = await commitButtonText()
  check('desmarcar um arquivo tira ele do commit', oneText.includes('1'), oneText)
  check('sem título o botão de commit fica desabilitado', await evaluate(`${COMMIT_BUTTON}.disabled`))
  await clickElement(`${COMMIT_BOX}.closest('aside').querySelector('label input')`)
  check('marcar todos volta a incluir os dois', (await commitButtonText()).includes('2'), await commitButtonText())
  await clickElement(`${COMMIT_BOX}.closest('aside').querySelector('label input')`)
  check('desmarcar todos zera a seleção', (await commitButtonText()).includes('0'), await commitButtonText())
  await clickElement(`${FILE_ROWS}.find((row) => row.querySelector(${BY_PATH(CODE_FILE)})).querySelector('input')`)
}

async function checkCommitAndUndo(folder) {
  await clickElement(`${COMMIT_BOX}.querySelector('input')`)
  await typeText(COMMIT_SUMMARY)
  await pressKey('Enter', 'Enter', 13, CTRL)
  const committed = await waitUntil(async () => (await fileCount()) === 1, LOAD_TIMEOUT_MS)
  check('Ctrl+Enter commita só o arquivo marcado', committed && gitLog(folder)[0] === COMMIT_SUMMARY, gitLog(folder))
  check('o campo de título esvazia depois do commit', await waitUntil(async () => (await evaluate(`${COMMIT_BOX}.querySelector('input').value`)) === '', LOAD_TIMEOUT_MS))
  const last = await evaluate(`${COMMIT_BOX}.querySelector('.truncate')?.textContent.trim() ?? null`)
  check('o rodapé mostra o último commit', last === COMMIT_SUMMARY, last)
  await clickElement(`${COMMIT_BOX}.querySelector(${JSON.stringify(`button[aria-label="${await translate('diffPage.undoCommit')}"]`)})`)
  const undone = await waitUntil(async () => (await fileCount()) === 2, LOAD_TIMEOUT_MS)
  check('desfazer o commit devolve o arquivo às mudanças', undone && gitLog(folder)[0] !== COMMIT_SUMMARY, gitLog(folder))
}

async function checkHistory() {
  await clickElement(`document.querySelector('[data-testid=diff-tab-history]')`)
  const loaded = await waitUntil(() => exists(`document.querySelector('aside button.font-mono, aside [data-commit-sha], aside li')`), LOAD_TIMEOUT_MS)
  info('histórico carregado', loaded)
  const heading = await translate('diffPage.commitFilesHeading', { count: 1 })
  const headingSeen = await waitUntil(() => evaluate(`document.querySelector('[data-testid=diff-tab-history]').closest('aside').textContent.includes(${JSON.stringify(heading)})`), LOAD_TIMEOUT_MS)
  check('a aba de histórico abre o commit mais recente com seus arquivos', headingSeen, heading)
  const showsCommit = await waitUntil(async () => (await lineTexts()).some((line) => line.includes('answer')), LOAD_TIMEOUT_MS)
  check('o diff do commit lista o conteúdo commitado', showsCommit, await lineTexts())
  check('a aba de mudanças some da barra lateral', !(await exists(COMMIT_BOX)))
  await clickElement(`document.querySelector('[data-testid=diff-tab-changes]')`)
  check('voltar para mudanças mostra a caixa de commit', await waitUntil(() => exists(COMMIT_BOX), LOAD_TIMEOUT_MS))
}

async function checkReviewComment() {
  await waitUntil(() => exists(FILE_BUTTON(CODE_FILE)), LOAD_TIMEOUT_MS)
  await clickElement(FILE_BUTTON(CODE_FILE))
  await waitUntil(async () => (await lineTexts()).some((line) => line.includes(ADDED_LINE)), LOAD_TIMEOUT_MS)
  await evaluate(`window.__sent = null; ${STORE_JS('requests')}.send = (...args) => { window.__sent = args; return Promise.resolve() }`)
  await clickElement(`${DIFF_LINES}.find((line) => line.textContent.includes(${JSON.stringify(ADDED_LINE)}))`)
  const input = `document.querySelector('input[placeholder=${JSON.stringify(await translate('diffPage.commentPlaceholder'))}]')`
  check('clicar numa linha abre o comentário de revisão', await exists(input))
  await dismissCornerOverlays(evaluate)
  await clickElement(`${input}.closest('div.flex-col').querySelector('button')`)
  await sleep(SETTLE_MS)
  check('cancelar fecha o comentário', !(await exists(input)))
  await clickElement(`${DIFF_LINES}.find((line) => line.textContent.includes(${JSON.stringify(ADDED_LINE)}))`)
  await clickElement(input)
  await typeText(REVIEW_NOTE)
  await pressKey('Enter', 'Enter', 13)
  const sent = await evaluate('window.__sent')
  const prefix = await translate('diffPage.reviewPrefix')
  check('Enter manda o comentário com arquivo e linha para a conversa', Boolean(sent) && sent[0].startsWith(`[${prefix} · ${CODE_FILE}:2`) && sent[0].endsWith(REVIEW_NOTE), sent)
  check('mandar o comentário leva para a conversa', (await evaluate(`${STORE_JS('navigation')}.page`)) === 'work-hub')
  await navigate('diff')
  await waitUntil(async () => (await fileCount()) === 2, LOAD_TIMEOUT_MS)
}

async function checkLiveLanguage() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const tab = await evaluate(`document.querySelector('[data-testid=diff-tab-history]').textContent.trim()`)
  check('as abas trocam de idioma sem recarregar', tab === (await translate('diffPage.historyTab')) && tab !== 'Histórico & Árvore', tab)
  const placeholder = await evaluate(`${COMMIT_BOX}.querySelector('input').placeholder`)
  check('a caixa de commit troca de idioma', placeholder === (await translate('diffPage.commitSummaryPlaceholder')), placeholder)
  await screenshot('diff-en-us')
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

const folder = createGitRepo('vokia-e2e-diff-', { [CODE_FILE]: COMMITTED_CODE }, { [CODE_FILE]: `${COMMITTED_CODE}${ADDED_LINE}\n`, [NEW_FILE]: `${NEW_FILE_LINE}\n` })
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
  await checkChanges()
  await checkCommitSelection()
  await checkCommitAndUndo(folder)
  await checkHistory()
  await checkReviewComment()
  await checkLiveLanguage()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
