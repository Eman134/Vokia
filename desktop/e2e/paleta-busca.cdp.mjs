// E2E da busca global. Uso (via paleta-busca-rodar.sh): node e2e/paleta-busca.cdp.mjs
// App Tauri real e banco isolado: abre pelo atalho, digita como usuário e confere grupos, prefixos, execução e recentes.
import { selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 400
const SEARCH_TIMEOUT_MS = 8000
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get(${JSON.stringify(id)})`
const DIALOG = `document.querySelector('[data-testid=global-search-dialog]')`
const INPUT = `document.querySelector('[data-testid=global-search-input]')`
const CTRL = 2

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-paleta-busca.md',
  title: 'Busca global · prefixos, grupos, execução, recentes e idioma',
  scriptName: 'paleta-busca.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/paleta-busca-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const groupLabels = () => evaluate(`[...(${DIALOG}?.querySelectorAll('[role=listbox] > section') ?? [])].map((s) => s.getAttribute('aria-label'))`)
const optionTitles = (label) =>
  evaluate(`[...(${DIALOG}?.querySelector('[role=listbox] > section[aria-label=${JSON.stringify(label)}]')?.querySelectorAll('[role=option]') ?? [])].map((o) => o.querySelector('span.flex-1')?.textContent.trim())`)
const pressedChip = () => evaluate(`${DIALOG}?.querySelector('[role=toolbar] button[aria-pressed=true]')?.textContent.replace(/\\s+/g, ' ').trim() ?? null`)

async function key(keyName, code, keyCode, modifiers = 0) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyName, code, windowsVirtualKeyCode: keyCode, modifiers })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyName, code, windowsVirtualKeyCode: keyCode, modifiers })
  await sleep(SETTLE_MS)
}

async function typeQuery(text) {
  await evaluate(`(() => { const i = ${INPUT}; i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); i.focus() })()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS * 2)
}

async function openPalette() {
  await key('k', 'KeyK', 75, CTRL)
  return waitUntil(() => exists(DIALOG), SEARCH_TIMEOUT_MS)
}

async function checkOpenAndActions() {
  check('Ctrl+K abre a busca com o foco no campo', (await openPalette()) && (await evaluate(`document.activeElement?.dataset.testid === 'global-search-input'`)))
  const groups = await groupLabels()
  check('sem termo a busca mostra o grupo de ações', groups.includes(await translate('search.groups.actions')), groups)
  await screenshot('paleta-aberta')
  await typeQuery('>')
  const chip = await pressedChip()
  check('o prefixo ">" ativa o chip de ações', chip?.includes(await translate('search.chips.actions')), chip)
  const allActions = (await optionTitles(await translate('search.groups.actions'))).length
  check('com ">" e sem termo aparecem todas as ações, não só as seis primeiras', allActions > 6, allActions)
  await typeQuery('> provedores')
  const titles = await optionTitles(await translate('search.groups.actions'))
  check('"> provedores" acha a ação de configurar provedores', titles.includes(await translate('search.actions.providersTitle')), titles)
}

async function checkAgentsPrefix() {
  const agentName = await evaluate(`${STORE_JS('roster')}.agents[0]?.name ?? null`)
  await typeQuery(`@${agentName}`)
  await waitUntil(async () => (await optionTitles(await translate('search.groups.agents'))).includes(agentName), SEARCH_TIMEOUT_MS)
  const titles = await optionTitles(await translate('search.groups.agents'))
  check('o prefixo "@" lista o agente pelo nome', titles.includes(agentName), { agentName, titles })
  const agentsLabel = await translate('search.groups.agents')
  const groups = await groupLabels()
  check('com "@" só o grupo de agentes aparece', groups.length > 0 && groups.every((label) => label === agentsLabel), groups)
  const snippet = await evaluate(`${DIALOG}.querySelector('[role=option] mark')?.textContent ?? null`)
  info('trecho destacado', snippet)
}

async function checkProjectSearch() {
  const project = await evaluate(`${STORE_JS('projects')}.selected?.name ?? null`)
  await typeQuery(project.split(' ')[0].toLowerCase())
  const label = await translate('search.groups.projects')
  await waitUntil(async () => (await optionTitles(label)).includes(project), SEARCH_TIMEOUT_MS)
  const titles = await optionTitles(label)
  check('o termo acha o projeto pelo nome, sem diferenciar maiúsculas', titles.includes(project), { project, titles })
  const badge = await evaluate(`[...${DIALOG}.querySelectorAll('[role=option]')].find((o) => o.textContent.includes(${JSON.stringify(project)}))?.querySelector('span')?.textContent.trim() ?? null`)
  check('o projeto aberto vem marcado como ativo', badge === (await translate('search.badges.activeProject')), badge)
}

async function checkExecuteAndRecent() {
  await typeQuery('> provedores')
  await key('Enter', 'Enter', 13)
  await sleep(SETTLE_MS * 2)
  const opened = await evaluate(`${STORE_JS('providers')}.setupOpen`)
  check('Enter executa a ação: fecha a busca, vai para Configurações e abre os provedores', !(await exists(DIALOG)) && opened && (await evaluate(`${STORE_JS('navigation')}.page`)) === 'config', { opened })
  await evaluate(`${STORE_JS('providers')}.closeSetup()`)
  await sleep(SETTLE_MS)
  await openPalette()
  const recentLabel = await translate('search.groups.recent')
  const recents = await optionTitles(recentLabel)
  check('a ação executada aparece em "recentes" ao reabrir', recents[0] === (await translate('search.actions.providersTitle')), recents)
  const stored = await evaluate(`JSON.parse(localStorage.getItem('vokia:global-search:recent') ?? '[]').map((entry) => entry.key)`)
  check('o recente é gravado sem o prefixo "recent:"', stored.length > 0 && stored.every((entryKey) => !entryKey.startsWith('recent:')), stored)
  await clickElement(`${DIALOG}.querySelector('[role=listbox] > section [role=option]')`)
  await sleep(SETTLE_MS * 2)
  await evaluate(`${STORE_JS('providers')}.closeSetup()`)
  await openPalette()
  const again = await evaluate(`JSON.parse(localStorage.getItem('vokia:global-search:recent') ?? '[]').map((entry) => entry.key)`)
  check('reabrir um recente não o duplica', new Set(again).size === again.length && again.every((entryKey) => !entryKey.startsWith('recent:')), again)
}

async function checkLanguageAndClose() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await typeQuery('')
  await sleep(SETTLE_MS)
  const groups = await groupLabels()
  check('os grupos trocam de idioma com a busca aberta', groups.includes(await translate('search.groups.actions')) && (await translate('search.groups.actions')) !== '', groups)
  await screenshot('paleta-en-us')
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await key('Escape', 'Escape', 27)
  check('Esc fecha a busca', !(await exists(DIALOG)))
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1440, 960)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
await selectBaseProject(evaluate, { composer: false })
await evaluate(`localStorage.removeItem('vokia:global-search:recent')`)
await evaluate(`${STORE_JS('roster')}.load()`)
await sleep(SETTLE_MS)

await checkOpenAndActions()
await checkAgentsPrefix()
await checkProjectSearch()
await checkExecuteAndRecent()
await checkLanguageAndClose()

const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
