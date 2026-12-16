// E2E da página de artefatos. Uso (via artefatos-pagina-rodar.sh): node e2e/artefatos-pagina.cdp.mjs
// App Tauri real num repositório descartável: criar documentos pelo editor, abrir e voltar, busca, layout em lista,
// menu de contexto com Esc e troca de idioma.
import { rmSync } from 'node:fs'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const LOAD_TIMEOUT_MS = 10000
const PROJECT_NAME = 'Artefatos E2E'
const FIRST = { title: 'Guia de deploy', body: 'Passos para publicar a versão.' }
const SECOND = { title: 'Notas do sprint', body: 'Decisões tomadas na reunião.' }
const NO_MATCH_QUERY = 'zzz-inexistente'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const ENTRIES = `[...document.querySelectorAll('[data-testid^=artifacts-group-] button[aria-label]:not([aria-expanded])')]`
const LAYOUT_BUTTONS = `[...${TESTID('artifacts-layout')}.querySelectorAll('button')]`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-artefatos-pagina.md',
  title: 'Página de artefatos · criar, abrir, busca, layout, menu e idioma',
  scriptName: 'artefatos-pagina.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/artefatos-pagina-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const entryLabels = () => evaluate(`${ENTRIES}.map((b) => b.getAttribute('aria-label'))`)

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function typeInto(testId, text) {
  await clickElement(TESTID(testId))
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}

async function createDocument({ title, body }) {
  await clickElement(TESTID('artifacts-new'))
  await waitUntil(() => exists(TESTID('artifact-editor')), LOAD_TIMEOUT_MS)
  await typeInto('artifact-title', title)
  await typeInto('artifact-body', body)
  await clickElement(TESTID('artifact-submit'))
  await waitUntil(() => exists(TESTID('artifacts-back')), LOAD_TIMEOUT_MS)
}

async function checkCreate() {
  await navigate('canvas')
  await sleep(SETTLE_MS)
  check('sem artefatos a página mostra o estado vazio', (await entryLabels()).length === 0)
  await clickElement(TESTID('artifacts-new'))
  await waitUntil(() => exists(TESTID('artifact-editor')), LOAD_TIMEOUT_MS)
  check('o editor abre com o envio desabilitado enquanto não há título', await evaluate(`${TESTID('artifact-submit')}.disabled`))
  await pressEscape()
  check('Esc fecha o editor sem criar nada', !(await exists(TESTID('artifact-editor'))))
  await createDocument(FIRST)
  check('criar abre o documento criado', await exists(TESTID('artifact-edit')))
  await clickElement(TESTID('artifacts-back'))
  await waitUntil(async () => (await entryLabels()).length === 1, LOAD_TIMEOUT_MS)
  await createDocument(SECOND)
  await clickElement(TESTID('artifacts-back'))
  await waitUntil(async () => (await entryLabels()).length === 2, LOAD_TIMEOUT_MS)
  const labels = await entryLabels()
  check('a lista traz os dois documentos', labels.some((l) => l.includes(FIRST.title)) && labels.some((l) => l.includes(SECOND.title)), labels)
  await screenshot('artefatos-grade')
}

async function checkOpenAndBack() {
  await clickElement(`${ENTRIES}.find((b) => b.getAttribute('aria-label').includes(${JSON.stringify(FIRST.title)}))`)
  await waitUntil(() => exists(TESTID('artifacts-back')), LOAD_TIMEOUT_MS)
  const shown = await waitUntil(() => evaluate(`document.body.innerText.includes(${JSON.stringify(FIRST.body)})`), LOAD_TIMEOUT_MS)
  check('abrir mostra o conteúdo do documento', shown)
  await clickElement(TESTID('artifacts-back'))
  check('voltar devolve a lista', await waitUntil(async () => (await entryLabels()).length === 2, LOAD_TIMEOUT_MS))
}

async function checkSearch() {
  await typeInto('artifacts-search', SECOND.title.slice(0, 5))
  const filtered = await entryLabels()
  check('a busca deixa só o documento que casa', filtered.length === 1 && filtered[0].includes(SECOND.title), filtered)
  await clickElement(TESTID('artifacts-search-clear'))
  await sleep(SETTLE_MS)
  check('limpar a busca devolve os dois', (await entryLabels()).length === 2)
  await typeInto('artifacts-search', NO_MATCH_QUERY)
  const nothing = await translate('artifacts.nothingFound')
  check('busca sem resultado mostra o aviso', await evaluate(`document.body.innerText.includes(${JSON.stringify(nothing)})`), nothing)
  await clickElement(TESTID('artifacts-search-clear'))
  await sleep(SETTLE_MS)
}

async function checkLayout() {
  const before = await entryLabels()
  await clickElement(`${LAYOUT_BUTTONS}.find((b) => b.getAttribute('aria-checked') !== 'true' && b.getAttribute('aria-pressed') !== 'true') ?? ${LAYOUT_BUTTONS}[1]`)
  await sleep(SETTLE_MS)
  const after = await entryLabels()
  check('o layout em lista troca o cartão pela linha', after.length === 2 && after.join() !== before.join(), { before, after })
  await screenshot('artefatos-lista')
}

async function checkContextMenu() {
  await evaluate(`${ENTRIES}[0].dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 400, clientY: 300 }))`)
  const opened = await waitUntil(() => exists(`document.querySelector('[role=menu]')`), LOAD_TIMEOUT_MS)
  check('o botão direito abre o menu de contexto', opened)
  await pressEscape()
  check('Esc fecha o menu de contexto', opened && !(await exists(`document.querySelector('[role=menu]')`)))
  await evaluate(`${ENTRIES}[0].dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 400, clientY: 300 }))`)
  await waitUntil(() => exists(`document.querySelector('[role=menu]')`), LOAD_TIMEOUT_MS)
  await clickElement(TESTID('artifacts-search'))
  check('clique fora fecha o menu de contexto', !(await exists(`document.querySelector('[role=menu]')`)))
}

async function checkLanguage() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const label = await evaluate(`${TESTID('artifacts-new')}.textContent.trim()`)
  check('o botão de novo artefato troca de idioma', label === (await translate('artifacts.newArtifact')) && label !== 'Novo artefato', label)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

const folder = createGitRepo('vokia-e2e-artefatos-', { 'README.md': '# e2e\n' }, {})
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
  await checkCreate()
  await checkOpenAndBack()
  await checkSearch()
  await checkLayout()
  await checkContextMenu()
  await checkLanguage()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
