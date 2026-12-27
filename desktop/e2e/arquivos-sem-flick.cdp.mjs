// E2E: criar, editar e apagar arquivos não faz o panel piscar. Uso (via arquivos-sem-flick-rodar.sh).
// App Tauri real num projeto git descartável. As mudanças vêm do disco e chegam pela atualização automática do app;
// um MutationObserver registra qualquer "carregando" que apareça, e rolagem, seleção e pastas abertas são comparadas.
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 800
// Maior que o intervalo de atualização automática da árvore (10 s).
const AUTO_REFRESH_TIMEOUT_MS = 25000
const LONG_FILE = 'src/long.ts'
const SUB_FILE = 'src/sub/item.ts'
const CREATED_FILE = 'src/zz-novo.ts'
const LINE_COUNT = 300

const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TREE_JS = STORE_JS('workspaceTree')
const T_JS = `${GLOBALS_JS}.$t`
const BY_TESTID = (id) => `document.querySelector(${JSON.stringify(`[data-testid="${id}"]`)})`
const PANEL = BY_TESTID('workspace-tree-panel')
const NODE = (path) => BY_TESTID(`tree-node-${path}`)
const CHANGED = (path) => BY_TESTID(`tree-changed-${path}`)
const TREE_SCROLLER = `${PANEL}.querySelector('[role=tree]')`
const VIEWER = BY_TESTID('file-modal-viewer')
const EDITOR_DIFF = BY_TESTID('file-modal-diff')
const DIFF_SCROLLER = `[...document.querySelectorAll('div.overflow-auto.font-mono')].find((el) => el.clientHeight > 0)`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-arquivos-sem-flick.md',
  title: 'Panel sem flick ao criar, editar e apagar arquivos',
  scriptName: 'arquivos-sem-flick.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/arquivos-sem-flick-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, clickElement } = cdp

const exists = (js) => evaluate(`Boolean(${js})`)
const source = (tag) => Array.from({ length: LINE_COUNT }, (_, i) => `export const ${tag}${i} = ${i}`).join('\n') + '\n'

const committed = {
  [LONG_FILE]: source('a'),
  [SUB_FILE]: 'export const item = 1\n',
  'src/apagar.ts': 'export const gone = 1\n',
  'temp/dentro.txt': 'some\n',
  ...Object.fromEntries(Array.from({ length: 60 }, (_, i) => [`src/m${String(i).padStart(2, '0')}.ts`, `export const m = ${i}\n`])),
}
const folder = createGitRepo('vokia-e2e-flick-', committed, { [LONG_FILE]: source('a').replaceAll('= 1', '= -1') })
const write = (path, content) => writeFileSync(join(folder, path), content)
const remove = (path) => rmSync(join(folder, path), { recursive: true, force: true })

// Guarda rolagem e elemento de cada contêiner e passa a anotar todo carregando que entrar no DOM.
async function watch(scrollers) {
  await evaluate(`(() => {
    window.__flicks = []
    window.__observer?.disconnect()
    const texts = ['common.loading', 'diffPage.loadingDiff', 'diffPage.loadingHistory'].map((key) => ${T_JS}(key))
    window.__observer = new MutationObserver((records) => {
      for (const record of records) {
        for (const node of record.addedNodes) {
          const text = node.textContent?.trim()
          if (texts.includes(text)) window.__flicks.push(text)
          if (node.querySelector?.('.animate-pulse.rounded-full.size-2') || node.matches?.('.animate-pulse.size-2')) window.__flicks.push('pulso de pasta')
        }
      }
    })
    window.__observer.observe(document.body, { childList: true, subtree: true })
  })()`)
  const kept = {}
  for (const [name, js] of Object.entries(scrollers)) {
    if (!(await waitUntil(() => exists(js), AUTO_REFRESH_TIMEOUT_MS))) {
      await screenshot('falha')
      throw new Error(`contêiner ausente: ${name}`)
    }
    kept[name] = await evaluate(`(() => { const el = ${js}; el.scrollTop = 400; window['__kept_${name}'] = el; return el.scrollTop })()`)
  }
  return kept
}

async function expectStill(label, scrollers, kept) {
  await sleep(SETTLE_MS)
  const flicks = await evaluate('window.__flicks')
  check(`${label}: nenhum carregando apareceu`, flicks.length === 0, flicks)
  for (const [name, js] of Object.entries(scrollers)) {
    const now = await evaluate(`({ same: ${js} === window['__kept_${name}'], top: ${js}?.scrollTop })`)
    check(`${label}: ${name} mantém o elemento e a rolagem`, kept[name] > 0 && now.same && now.top === kept[name], { antes: kept[name], ...now })
  }
}

const treeState = () => evaluate(`({ expanded: [...${TREE_JS}.expandedDirs].sort(), active: ${TREE_JS}.activeFilePath, error: ${TREE_JS}.dirError })`)

async function changeFiles(round) {
  write(LONG_FILE, source('a').replaceAll('= 1', '= -1') + `export const rodada${round} = ${round}\n`)
  write(`src/zz-novo${round}.ts`, 'export const novo = 1\n')
}

async function checkFileView() {
  // A aba de diff só existe com o conteúdo carregado; clicar antes disso perderia para a aba padrão.
  await waitUntil(() => exists(BY_TESTID('file-modal-tab-diff')), AUTO_REFRESH_TIMEOUT_MS)
  await clickElement(BY_TESTID('file-modal-tab-file'))
  await waitUntil(() => exists(VIEWER), AUTO_REFRESH_TIMEOUT_MS)
  const scrollers = { árvore: TREE_SCROLLER, arquivo: VIEWER }
  const kept = await watch(scrollers)
  await evaluate(`(() => { const span = ${VIEWER}.children[20].lastElementChild; getSelection().selectAllChildren(span) })()`)
  const selected = await evaluate('getSelection().toString()')
  const before = await treeState()

  await changeFiles(1)
  remove('src/apagar.ts')
  check('o arquivo aberto recebe a edição sozinho', await waitUntil(() => evaluate(`${VIEWER}?.textContent.includes('rodada1')`), AUTO_REFRESH_TIMEOUT_MS))
  check('a árvore mostra o arquivo criado', await waitUntil(() => exists(NODE('src/zz-novo1.ts')), AUTO_REFRESH_TIMEOUT_MS))
  check('o arquivo apagado sai da árvore', await waitUntil(async () => !(await exists(NODE('src/apagar.ts'))), AUTO_REFRESH_TIMEOUT_MS))
  await expectStill('arquivo', scrollers, kept)
  check('o texto selecionado continua selecionado', (await evaluate('getSelection().toString()')) === selected && selected.length > 0, selected)
  const after = await treeState()
  check('pastas abertas e arquivo ativo se mantêm', JSON.stringify(after) === JSON.stringify(before), { before, after })
}

async function checkDeletedFolder() {
  const scrollers = { árvore: TREE_SCROLLER, arquivo: VIEWER }
  const kept = await watch(scrollers)
  remove('temp')
  check('a pasta aberta que foi apagada sai da árvore', await waitUntil(async () => !(await exists(NODE('temp/dentro.txt'))), AUTO_REFRESH_TIMEOUT_MS))
  await expectStill('apagar pasta aberta', scrollers, kept)
  const state = await treeState()
  check('sem erro na árvore e as outras pastas seguem abertas', state.error === null && state.expanded.includes('src') && state.expanded.includes('src/sub'), state)
}

async function checkEditorDiff() {
  await clickElement(BY_TESTID('file-modal-tab-diff'))
  await sleep(SETTLE_MS)
  // Diff longo o bastante para rolar.
  write(LONG_FILE, source('b'))
  await waitUntil(() => evaluate(`${EDITOR_DIFF}?.textContent.includes('b299')`), AUTO_REFRESH_TIMEOUT_MS)
  const scrollers = { diff: EDITOR_DIFF }
  const kept = await watch(scrollers)
  write(LONG_FILE, source('b') + 'export const fim = 1\n')
  check('o diff do editor recebe a edição sozinho', await waitUntil(() => evaluate(`${EDITOR_DIFF}?.textContent.includes('fim')`), AUTO_REFRESH_TIMEOUT_MS))
  await expectStill('diff do editor', scrollers, kept)
}

async function checkChangesMode() {
  await clickElement(BY_TESTID('diff-tab-changes'))
  await waitUntil(() => exists(CHANGED(LONG_FILE)), AUTO_REFRESH_TIMEOUT_MS)
  await clickElement(CHANGED(LONG_FILE))
  await clickElement(`${PANEL}.querySelector('[data-file-path="${LONG_FILE}"] input')`)
  await waitUntil(() => evaluate(`${DIFF_SCROLLER}?.textContent.includes('fim')`), AUTO_REFRESH_TIMEOUT_MS)
  const scrollers = { 'diff do panel': DIFF_SCROLLER }
  const kept = await watch(scrollers)
  // Editar de novo um arquivo já alterado não muda a lista, só o diff.
  write(LONG_FILE, source('b') + 'export const fim = 1\nexport const releitura = 2\n')
  check('o diff do panel é relido sozinho', await waitUntil(() => evaluate(`${DIFF_SCROLLER}?.textContent.includes('releitura')`), AUTO_REFRESH_TIMEOUT_MS))
  await expectStill('diff do panel', scrollers, kept)
  write(CREATED_FILE, 'export const outro = 1\n')
  remove('src/zz-novo1.ts')
  check('a lista de alterados ganha o criado', await waitUntil(() => exists(CHANGED(CREATED_FILE)), AUTO_REFRESH_TIMEOUT_MS))
  check('a lista de alterados perde o apagado', await waitUntil(async () => !(await exists(CHANGED('src/zz-novo1.ts'))), AUTO_REFRESH_TIMEOUT_MS))
  await expectStill('criar e apagar na lista de alterados', scrollers, kept)
  const selection = await evaluate(`({ checked: ${PANEL}.querySelector('[data-file-path="${LONG_FILE}"] input').checked, selected: ${CHANGED(LONG_FILE)}.getAttribute('aria-selected') })`)
  check('o arquivo selecionado e marcado continua assim', selection.checked && selection.selected === 'true', selection)
  await screenshot('alterados-sem-flick')
}

info('repositório', folder)
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1600, 900)
  await evaluate(`${GLOBALS_JS}.$i18n.locale = 'pt-BR'`)
  await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
  await selectFolderProject(evaluate, { name: 'Sem Flick E2E', folder, storeJs: STORE_JS })
  await evaluate(`${TREE_JS}.setOpen(true)`)
  await waitUntil(() => exists(NODE('src')), AUTO_REFRESH_TIMEOUT_MS)
  for (const dir of ['temp', 'src', 'src/sub']) {
    await clickElement(NODE(dir))
    await sleep(SETTLE_MS)
  }
  await clickElement(NODE(LONG_FILE))
  await waitUntil(() => exists(BY_TESTID('file-modal-tab-file')), AUTO_REFRESH_TIMEOUT_MS)
  await checkFileView()
  await screenshot('arquivo-sem-flick')
  await checkDeletedFolder()
  await checkEditorDiff()
  await checkChangesMode()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
