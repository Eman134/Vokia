// E2E do panel lateral. Uso (via panel-lateral-rodar.sh): node e2e/panel-lateral.cdp.mjs
// App Tauri real, repositório git descartável e banco isolado: seletor, abas, Files, edição, diff e terminal.
import { rmSync } from 'node:fs'
import { createInvoke, dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const LOAD_TIMEOUT_MS = 20000
const FILE = 'notas.md'
const OTHER = 'codigo.ts'
const PANEL_TOGGLE = 'topbar-panel-button'
const TERMINAL_MARK = 'MARCA_DO_PANEL'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TREE_JS = STORE_JS('workspaceTree')
const PANEL_JS = STORE_JS('sidePanel')
const PTY_JS = STORE_JS('ptyTerminals')
const BY_TESTID = (id) => `document.querySelector(${JSON.stringify(`[data-testid="${id}"]`)})`
const VISIBLE = (id) => `Boolean(${BY_TESTID(id)}?.checkVisibility())`
const BOX = (id) => `(() => { const b = ${BY_TESTID(id)}.getBoundingClientRect(); return { left: b.left, right: b.right, width: b.width } })()`
const PAGE_VISIBLE = `[...document.querySelectorAll('div')].some((el) => el.className.includes('@container/page') && !el.dataset.testid && el.checkVisibility() && el.getBoundingClientRect().width > 100)`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-panel-lateral.md',
  title: 'Panel lateral · seletor, abas, Files, edição, diff e terminal',
  scriptName: 'panel-lateral.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/panel-lateral-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const visible = (id) => evaluate(VISIBLE(id))
const until = (js) => waitUntil(() => evaluate(js), LOAD_TIMEOUT_MS)
async function click(id) {
  // O aviso de atualização dos CLIs chega a qualquer momento e cobre a barra do panel.
  await dismissCornerOverlays(evaluate)
  await clickElement(BY_TESTID(id))
  await sleep(SETTLE_MS)
}
async function pressEnter() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 })
  await sleep(SETTLE_MS)
}

// Banco novo abre no onboarding: a janela não tem moldura nativa, então os botões dela precisam estar ali.
async function checkOnboardingWindowControls() {
  // O carregamento também tem a barra: só depois que ele sai é que a tela é o onboarding.
  await until(`!document.body.innerText.includes('Iniciando o Vokia')`)
  await until(VISIBLE('app-top-bar'))
  await sleep(SETTLE_MS * 2)
  const shown = await evaluate(`[...${BY_TESTID('app-top-bar')}.querySelectorAll('button')].filter((b) => b.checkVisibility()).map((b) => b.getAttribute('data-testid') ?? b.getAttribute('aria-label'))`)
  const expected = ['topbar-view-settings', 'Minimizar', 'Fechar']
  check('o onboarding mostra a topbar e os botões da janela', (await evaluate(`${STORE_JS('navigation')}.page`)) === 'onboarding' && expected.every((id) => shown.includes(id)), shown)
  check('no onboarding a topbar não oferece troca de página', (await evaluate(`${BY_TESTID('app-top-bar')}.querySelector('nav')`)) === null)
  check('o onboarding mostra a marca no canto superior esquerdo', await visible('vokia-brand'))
  await screenshot('panel-onboarding')
}

async function checkLauncher() {
  const corner = await evaluate(`(() => { const brand = ${BY_TESTID('vokia-brand')}.getBoundingClientRect(); const picker = ${BY_TESTID('sidebar-inbox')}.getBoundingClientRect(); return { left: brand.left, top: brand.top, bottom: brand.bottom, pickerTop: picker.top, brands: document.querySelectorAll('[data-testid="vokia-brand"]').length } })()`)
  check('a marca fica no canto e a seleção de projeto e os ícones ficam abaixo dela', corner.brands === 1 && corner.left < 40 && corner.top < 36 && corner.pickerTop >= corner.bottom, corner)
  await click('topbar-panel-button')
  check('o botão do panel mostra as opções do que ver', await visible('panel-launcher'))
  check('Files vem sugerido e com o foco', (await evaluate(`document.activeElement?.dataset?.testid`)) === 'panel-launcher-files')
  check('a conversa continua na tela ao lado', await evaluate(PAGE_VISIBLE))
  await screenshot('panel-seletor')
  await pressEnter()
  check('Enter na sugestão abre a coluna Files', (await visible('workspace-tree-panel')) && !(await visible('panel-launcher')))
}

async function checkFileTab() {
  await until(`Boolean(${BY_TESTID(`tree-node-${FILE}`)})`)
  await click(`tree-node-${FILE}`)
  await until(`${TREE_JS}.fileData?.relativePath === ${JSON.stringify(FILE)}`)
  await sleep(SETTLE_MS)
  check('clicar num arquivo abre uma aba no panel', await visible('panel-tab-file'))
  const panel = await evaluate(BOX('workspace-editor-pane'))
  const files = await evaluate(BOX('workspace-tree-panel'))
  check('o panel fica à esquerda da coluna Files, sem sobrepor', panel.right <= files.left + 1 && panel.width >= 359, { panel, files })
  check('a conversa segue visível com panel e Files abertos', await evaluate(PAGE_VISIBLE))
  await screenshot('panel-arquivo')
}

async function checkHideAndRestore() {
  await click('topbar-panel-button')
  check('o botão esconde panel e Files', !(await visible('workspace-editor-pane')) && !(await visible('workspace-tree-panel')))
  await click('topbar-panel-button')
  check('e traz de volta o que estava aberto, sem perguntar de novo', (await visible('panel-tab-file')) && (await visible('workspace-tree-panel')) && !(await visible('panel-launcher')))
}

async function checkDraft() {
  await evaluate(`${TREE_JS}.keepFileOpen(${JSON.stringify(FILE)})`)
  await click('file-modal-tab-file')
  await click('file-modal-edit')
  await send('Input.insertText', { text: 'EDITADO ' })
  await sleep(SETTLE_MS)
  check('a edição marca a aba como não salva', await visible('editor-tab-dirty'))
  await click(`tree-node-${OTHER}`)
  await evaluate(`${TREE_JS}.selectOpenFile(${JSON.stringify(FILE)})`)
  await sleep(SETTLE_MS * 2)
  check('trocar de aba não perde a edição', (await evaluate(`${TREE_JS}.draftOf(${JSON.stringify(FILE)})?.text.includes('EDITADO')`)) === true)
  await evaluate(`void ${TREE_JS}.closeOpenFile(${JSON.stringify(FILE)})`)
  await sleep(SETTLE_MS)
  check('fechar a aba editada pede confirmação', await visible('panel-discard-confirm'))
  await screenshot('panel-descartar')
  await click('panel-discard')
  check('descartar fecha a aba', !(await evaluate(`${TREE_JS}.openFiles.includes(${JSON.stringify(FILE)})`)))
}

async function checkDiff() {
  check('fechada a última aba, o panel some e a coluna Files fica', !(await visible('workspace-editor-pane')) && (await visible('workspace-tree-panel')))
  await click('topbar-panel-button')
  check('com só Files aberto, o botão do panel mostra as opções ao lado', (await visible('panel-launcher')) && (await visible('workspace-tree-panel')))
  await click('panel-launcher-diff')
  await until(VISIBLE('panel-diff'))
  const listed = await until(`${BY_TESTID('panel-diff')}?.textContent.includes(${JSON.stringify(OTHER)})`)
  check('o diff abre numa aba e lista o arquivo alterado', listed === true)
  check('com o diff no panel a conversa continua na tela', await evaluate(PAGE_VISIBLE))
  await screenshot('panel-diff')
  await click('editor-layout-full')
  check('expandir dá a área inteira ao panel', !(await evaluate(PAGE_VISIBLE)))
  await click('editor-layout-split')
  check('dividir devolve a página', await evaluate(PAGE_VISIBLE))
  await click('editor-layout-collapse')
  check(
    'no diff, o botão de esconder fecha o panel e a coluna volta ao modo Files',
    !(await visible('workspace-editor-pane')) && (await visible('workspace-tree-panel')) && !(await evaluate(`${TREE_JS}.onlyChanged`)),
  )
  await click('topbar-panel-button')
  await click('panel-launcher-diff')
  await until(VISIBLE('panel-diff'))
}

const PANEL_BESIDE_TERMINAL = `(() => {
  const terminal = ${BY_TESTID('real-terminal-workspace')}
  const panel = ${BY_TESTID('workspace-editor-pane')}
  if (!terminal.checkVisibility() || !panel.checkVisibility()) return false
  const t = terminal.getBoundingClientRect()
  const p = panel.getBoundingClientRect()
  return t.width > 300 && p.width > 300 && t.right <= p.left + 1
})()`

async function checkPanelOnTerminalsPage() {
  check('na página de Terminais o panel aberto aparece ao lado, sem sobrepor', await evaluate(PANEL_BESIDE_TERMINAL))
  check('e a coluna Files também', await visible('workspace-tree-panel'))
  await screenshot('panel-na-pagina-de-terminais')
  await click(PANEL_TOGGLE)
  check('nos Terminais o botão esconde o panel e o terminal fica', !(await visible('workspace-editor-pane')) && (await visible('pty-terminal-pane')))
  await click(PANEL_TOGGLE)
  check('e o mesmo botão o traz de volta', await evaluate(PANEL_BESIDE_TERMINAL))
}

// Com a aba Terminal em foco no panel e os terminais em tela cheia, a aba não tem o que mostrar.
async function checkTerminalTabAway() {
  check('em tela cheia a aba Terminal não deixa um panel vazio', !(await visible('workspace-editor-pane')))
  await click(PANEL_TOGGLE)
  check('o botão abre o panel no seletor, ao lado dos terminais', (await visible('panel-launcher')) && (await evaluate(PANEL_BESIDE_TERMINAL)))
  await screenshot('panel-seletor-nos-terminais')
  await clickElement(`${BY_TESTID('panel-tab-terminal')}.querySelector('[role=tab]')`)
  await sleep(SETTLE_MS * 2)
  check('clicar na aba Terminal traz os terminais para o panel', (await evaluate(`${BY_TESTID('panel-terminal-host')}?.querySelector('[data-testid=pty-terminal-pane]')?.dataset.mesmaInstancia`)) === 'sim')
  await click('terminal-panel-full')
}

async function checkTerminal() {
  await evaluate(`${PTY_JS}.spawn({ providerId: 'shell' })`)
  await until(`Boolean(${BY_TESTID('pty-terminal-pane')}?.checkVisibility())`)
  const id = await evaluate(`${PTY_JS}.sessions[0].id`)
  await evaluate(`${PTY_JS}.write(${JSON.stringify(id)}, 'echo ${TERMINAL_MARK}\\r')`)
  await sleep(SETTLE_MS * 4)
  await evaluate(`${BY_TESTID('pty-terminal-pane')}.dataset.mesmaInstancia = 'sim'`)
  await screenshot('panel-terminal-tela-cheia')
  await checkPanelOnTerminalsPage()
  await click('terminal-move-to-panel')
  await sleep(SETTLE_MS * 2)
  const moved = await evaluate(`${BY_TESTID('panel-terminal-host')}?.querySelector('[data-testid=pty-terminal-pane]')?.dataset.mesmaInstancia`)
  check('o terminal vai para o panel sem ser recriado', moved === 'sim', moved)
  check('e a conversa continua ao lado dele', await evaluate(PAGE_VISIBLE))
  check('a sessão segue viva', await evaluate(`${PTY_JS}.sessions.length === 1 && ${PTY_JS}.sessions[0].alive`))
  await screenshot('panel-terminal')
  await click('terminal-panel-full')
  const full = await evaluate(`!${BY_TESTID('panel-terminal-host')} || !${BY_TESTID('panel-terminal-host')}.querySelector('[data-testid=pty-terminal-pane]')`)
  check('tela cheia leva o mesmo terminal de volta', full && (await evaluate(`${BY_TESTID('pty-terminal-pane')}.dataset.mesmaInstancia`)) === 'sim')
  await checkTerminalTabAway()
  await evaluate(`${PTY_JS}.closeWorkspace()`)
  await sleep(SETTLE_MS)
  check('fechada a tela cheia, o terminal volta para a aba do panel', (await evaluate(`Boolean(${BY_TESTID('panel-terminal-host')}?.querySelector('[data-testid=pty-terminal-pane]'))`)) === true)
  await evaluate(`${PTY_JS}.kill(${JSON.stringify(id)})`)
  await sleep(SETTLE_MS)
}

// Um documento cita outro: o link é o mesmo componente das mensagens da conversa.
async function checkArtifactLink() {
  const invoke = createInvoke(evaluate)
  const projectId = await evaluate(`${STORE_JS('projects')}.selected.id`)
  const create = async (title, body) => {
    const created = await invoke('create_artifact', { projectId, document: { kind: 'documento', title, body } })
    if (created.err !== undefined) throw new Error(`create_artifact falhou: ${JSON.stringify(created.err)}`)
    return created.ok.id
  }
  const target = await create('Alvo do link', 'Conteúdo do alvo.')
  const source = await create('Origem do link', `Veja [o alvo](artifact:${target}).`)
  await evaluate(`${STORE_JS('artifacts')}.load(${projectId}).then(() => ${PANEL_JS}.openArtifact(${JSON.stringify(source)}))`)
  const link = `${BY_TESTID('artifact-pane-view')}?.querySelector('[data-artifact-id="${target}"]')`
  await until(`Boolean(${link})`)
  await screenshot('panel-artefato')
  await clickElement(link)
  const opened = await until(`${TREE_JS}.activeFilePath === ${JSON.stringify(`artifact:${target}`)}`)
  await sleep(SETTLE_MS)
  check('clicar num artefato citado abre no panel', opened === true && (await visible('artifact-pane-view')))
  check('sem sair da tela em que se estava', (await evaluate(`${STORE_JS('navigation')}.page`)) === 'work-hub' && (await evaluate(PAGE_VISIBLE)))
}

async function checkWidths() {
  await evaluate(`${TREE_JS}.setOpen(true); ${TREE_JS}.openFile(${JSON.stringify(OTHER)})`)
  for (const width of [1280, 1024, 800]) {
    await viewport(width, 800)
    await sleep(SETTLE_MS)
    const overflow = await run.horizontalOverflow()
    const panel = await evaluate(BOX('workspace-editor-pane'))
    check(`em ${width}px não há rolagem horizontal e o panel cabe`, !run.hasHorizontalScroll(overflow) && panel.right <= width + 1, { overflow, panel })
    await screenshot(`panel-${width}`)
  }
  await viewport(1600, 1000)
}

const folder = createGitRepo('vokia-e2e-panel-', { [FILE]: '# Notas\n\nTexto.\n', [OTHER]: 'export const value = 1\n' }, { [OTHER]: 'export const value = 2\n' })
info('repositório', folder)
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1600, 1000)
  await sleep(SETTLE_MS)
  await evaluate(`${GLOBALS_JS}.$i18n.locale = 'pt-BR'`)
  await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
  await checkOnboardingWindowControls()
  await selectFolderProject(evaluate, { name: 'Panel E2E', folder, storeJs: STORE_JS })
  await dismissCornerOverlays(evaluate)
  await checkLauncher()
  await checkFileTab()
  await checkHideAndRestore()
  await checkDraft()
  await checkDiff()
  await checkTerminal()
  await checkArtifactLink()
  await checkWidths()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
