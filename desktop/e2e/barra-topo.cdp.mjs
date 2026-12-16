// E2E da barra do topo. Uso (via barra-topo-rodar.sh): node e2e/barra-topo.cdp.mjs
// App Tauri real e banco isolado: cada menu abre, fecha no Esc e no clique fora, devolve o foco e só um fica aberto por vez.
import { selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 400
const CONVERSATIONS_PAGE = 'conversas'
const CANVAS_PAGE = 'live-canvas'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const STORE = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const T_JS = `${GLOBALS_JS}.$t`
const BY_TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const PROJECT_TRIGGER = BY_TESTID('breadcrumb-project-trigger')
const PAGE_TRIGGER = BY_TESTID('breadcrumb-page-trigger')
const CONVERSATION_TRIGGER = BY_TESTID('breadcrumb-conversation-trigger')
const AWAKE_TRIGGER = BY_TESTID('topbar-awake-button')
const SETTINGS_TRIGGER = BY_TESTID('topbar-view-settings')
const OPEN_MENUS = `document.querySelectorAll('[data-testid=app-top-bar] [role=menu], [data-testid=topbar-view-settings-popover]').length`
const AWAKE_PRESET_TIMED_INDEX = 0
const OUTSIDE_X = 720
const OUTSIDE_OFFSET_Y = 300

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-barra-topo.md',
  title: 'Barra do topo · menus, foco, modo de trabalho e idioma',
  scriptName: 'barra-topo.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/barra-topo-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const exists = (js) => evaluate(`Boolean(${js})`)
const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const openMenus = () => evaluate(OPEN_MENUS)
const focusedTestId = () => evaluate(`document.activeElement?.dataset?.testid ?? null`)

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function open(trigger) {
  await clickElement(trigger)
  await sleep(SETTLE_MS)
}

// Clique num ponto neutro abaixo da barra: conta como "fora" para todos os menus dela.
async function clickOutside() {
  const bar = await evaluate(`${BY_TESTID('app-top-bar')}.getBoundingClientRect().bottom`)
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: OUTSIDE_X, y: bar + OUTSIDE_OFFSET_Y, button: 'left', clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: OUTSIDE_X, y: bar + OUTSIDE_OFFSET_Y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS)
}

async function checkProjectMenu() {
  await open(PROJECT_TRIGGER)
  check('o projeto abre o menu com a lista de projetos', (await openMenus()) === 1 && (await evaluate(`${PROJECT_TRIGGER}.getAttribute('aria-expanded')`)) === 'true')
  await pressEscape()
  check('Esc fecha o menu do projeto e devolve o foco ao gatilho', (await openMenus()) === 0 && (await focusedTestId()) === 'breadcrumb-project-trigger', await focusedTestId())
}

async function checkOnlyOneOpen() {
  await open(PAGE_TRIGGER)
  await open(AWAKE_TRIGGER)
  check('abrir outro menu fecha o anterior', (await openMenus()) === 1 && (await exists(BY_TESTID('topbar-awake-menu'))), await openMenus())
  await clickOutside()
  check('clicar fora fecha o menu', (await openMenus()) === 0)
}

async function checkPageMenu() {
  const before = await evaluate(`${STORE('navigation')}.page`)
  await open(PAGE_TRIGGER)
  const target = await evaluate(`[...document.querySelectorAll('[data-testid=app-top-bar] [role=menu] [role=menuitem]')].findIndex((b) => !b.className.includes('font-semibold'))`)
  await clickElement(`document.querySelectorAll('[data-testid=app-top-bar] [role=menu] [role=menuitem]')[${target}]`)
  await sleep(SETTLE_MS)
  const after = await evaluate(`${STORE('navigation')}.page`)
  check('escolher outra página no menu navega e fecha o menu', after !== before && (await openMenus()) === 0, { before, after })
  await navigate(CONVERSATIONS_PAGE)
  await sleep(SETTLE_MS)
}

async function checkConversationMenu() {
  check('na conversa o breadcrumb mostra o canal geral', (await evaluate(`${CONVERSATION_TRIGGER}?.textContent.trim() ?? null`)) === '#geral', await evaluate(`${CONVERSATION_TRIGGER}?.textContent.trim() ?? null`))
  await open(CONVERSATION_TRIGGER)
  const agent = await evaluate(`JSON.parse(JSON.stringify(${STORE('roster')}.agents[0] ?? null))`)
  const items = `[...document.querySelectorAll('[data-testid=breadcrumb-conversation-menu] [role=menuitem]')]`
  await clickElement(`${items}.find((b) => b.textContent.trim() === ${JSON.stringify(`@${agent.name}`)})`)
  await sleep(SETTLE_MS)
  const screen = await evaluate(`JSON.parse(JSON.stringify(${STORE('feed')}.screen))`)
  check('escolher um agente no menu abre a conversa com ele', screen.kind === 'agent' && screen.agent === agent.id && (await openMenus()) === 0, screen)
  check('o breadcrumb passa a mostrar o agente', (await evaluate(`${CONVERSATION_TRIGGER}?.textContent.trim()`)) === `@${agent.name}`)
  await evaluate(`${STORE('feed')}.showScreen({ kind: 'channel', channel: 'geral' })`)
  await sleep(SETTLE_MS)
}

async function checkWorkModeSwitch() {
  const buttons = `document.querySelectorAll('[data-testid=topbar-work-mode-switch] button')`
  await clickElement(`${buttons}[1]`)
  await sleep(SETTLE_MS)
  check('o seletor de modo leva à tela de canvas', (await evaluate(`${STORE('navigation')}.page`)) === CANVAS_PAGE)
  await clickElement(`${buttons}[0]`)
  await sleep(SETTLE_MS)
  check('e volta ao feed', (await evaluate(`${STORE('navigation')}.page`)) === CONVERSATIONS_PAGE)
}

async function checkAwakeMenu() {
  await open(AWAKE_TRIGGER)
  await clickElement(`document.querySelectorAll('[data-testid=topbar-awake-menu] .grid button')[${AWAKE_PRESET_TIMED_INDEX}]`)
  await sleep(SETTLE_MS)
  const mode = await evaluate(`${STORE('awake')}.mode`)
  check('um atalho de tempo liga o modo temporizado e fecha o menu', mode === 'timed' && (await openMenus()) === 0, mode)
  await open(AWAKE_TRIGGER)
  await clickElement(`document.querySelectorAll('[data-testid=topbar-awake-menu] [role=menuitem]')[0]`)
  await sleep(SETTLE_MS)
  check('"desligado" volta o modo para off', (await evaluate(`${STORE('awake')}.mode`)) === 'off')
}

async function checkViewSettings() {
  await open(SETTINGS_TRIGGER)
  check('o ajuste de visualização abre o painel', await exists(BY_TESTID('topbar-view-settings-popover')))
  const before = await evaluate(`${STORE('shellLayout')}.showActionBar`)
  const toggles = `document.querySelectorAll('[data-testid=topbar-view-settings-popover] label input')`
  const last = await evaluate(`${toggles}.length - 1`)
  await clickElement(`${toggles}[${last}]`)
  await sleep(SETTLE_MS)
  check('a caixa da barra de ação muda o layout e o painel continua aberto', (await evaluate(`${STORE('shellLayout')}.showActionBar`)) === !before && (await exists(BY_TESTID('topbar-view-settings-popover'))))
  await clickElement(`[...document.querySelectorAll('[data-testid=topbar-view-settings-popover] button')].at(-1)`)
  await sleep(SETTLE_MS)
  check('"restaurar padrão" desfaz a troca', (await evaluate(`${STORE('shellLayout')}.showActionBar`)) === before)
  await pressEscape()
  check('Esc fecha o painel e devolve o foco ao gatilho', !(await exists(BY_TESTID('topbar-view-settings-popover'))) && (await focusedTestId()) === 'topbar-view-settings', await focusedTestId())
}

async function checkLanguage() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const label = await evaluate(`${PAGE_TRIGGER}.getAttribute('aria-label')`)
  check('os rótulos da barra trocam para inglês sem recarregar', label === (await translate('app.topBar.switchPage')) && label !== null, label)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1440, 900)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
await selectBaseProject(evaluate, { composer: false })
await navigate(CONVERSATIONS_PAGE)
await sleep(SETTLE_MS * 2)
info('barra montada', { project: await exists(PROJECT_TRIGGER), page: await exists(PAGE_TRIGGER), conversation: await exists(CONVERSATION_TRIGGER) })
await screenshot('barra-topo')
await checkProjectMenu()
await checkOnlyOneOpen()
await checkConversationMenu()
await checkWorkModeSwitch()
await checkAwakeMenu()
await checkViewSettings()
await checkPageMenu()
await checkLanguage()
const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
