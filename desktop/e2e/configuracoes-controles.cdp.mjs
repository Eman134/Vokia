// E2E dos controles da página Configurações. Uso (via configuracoes-controles-rodar.sh): node e2e/configuracoes-controles.cdp.mjs
// App Tauri real e banco isolado: cada troca na tela tem de chegar ao get_settings e sobreviver a sair e voltar da página.
import { createInvoke, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const SETTINGS_PAGE = 'config'
const OTHER_PAGE = 'agentes'
const CLAMP_INPUT = '99'
const CLAMPED_MAX = '50'
const LOAD_TIMEOUT_MS = 5000
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
// A navegação de seções é o único <nav> da página com o rótulo das seções.
const NAV_BUTTONS = `[...document.querySelectorAll(\`nav[aria-label="\${${GLOBALS_JS}.$t('settings.sectionsAria')}"] button\`)]`
const BY_TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const RADIO = (group, value) => `${BY_TESTID(group)}?.querySelectorAll('[role=radio]')[${value}]`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-configuracoes-controles.md',
  title: 'Configurações · controles gravados, limites e idioma',
  scriptName: 'configuracoes-controles.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/configuracoes-controles-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, clickElement } = cdp
const invoke = createInvoke(evaluate)

const exists = (js) => evaluate(`Boolean(${js})`)
const stored = async (key) => (await invoke('get_settings')).ok?.[key]
const checkedIndex = (group) => evaluate(`[...(${BY_TESTID(group)}?.querySelectorAll('[role=radio]') ?? [])].findIndex((r) => r.getAttribute('aria-checked') === 'true')`)
const switchOn = (id) => evaluate(`${BY_TESTID(id)}?.getAttribute('aria-checked') ?? null`)

async function openSettings() {
  await navigate(SETTINGS_PAGE)
  await sleep(SETTLE_MS * 2)
}

// As seções da página mostram um grupo por vez: percorre a navegação até o controle aparecer.
async function revealControl(js) {
  const sections = await evaluate(`${NAV_BUTTONS}.length`)
  for (let index = 0; index < sections; index += 1) {
    if (await exists(js)) return true
    await clickElement(`${NAV_BUTTONS}[${index}]`)
    await sleep(SETTLE_MS)
  }
  return exists(js)
}

async function revisit(js) {
  await navigate(OTHER_PAGE)
  await sleep(SETTLE_MS)
  await openSettings()
  return revealControl(js)
}

async function checkSegmented(group, key, pickIndex) {
  check(`o controle ${group} aparece na página`, await revealControl(BY_TESTID(group)))
  await clickElement(RADIO(group, pickIndex))
  await sleep(SETTLE_MS)
  const saved = await stored(key)
  const label = await evaluate(`${RADIO(group, pickIndex)}?.textContent.trim() ?? null`)
  info(group, { saved, label })
  check(`${group}: clicar grava ${key}`, saved !== undefined && (await checkedIndex(group)) === pickIndex, { saved })
  await revisit(BY_TESTID(group))
  check(`${group}: a escolha volta ao reabrir a página`, (await checkedIndex(group)) === pickIndex, await checkedIndex(group))
}

async function checkSwitch(id, key) {
  check(`o interruptor ${id} aparece na página`, await revealControl(BY_TESTID(id)))
  const before = await switchOn(id)
  await clickElement(BY_TESTID(id))
  await sleep(SETTLE_MS)
  const after = await switchOn(id)
  check(`${id}: clicar inverte e grava ${key}`, after !== before && (await stored(key)) === after, { before, after, saved: await stored(key) })
  await revisit(BY_TESTID(id))
  check(`${id}: o estado volta ao reabrir a página`, (await switchOn(id)) === after, await switchOn(id))
}

async function checkMaxCount() {
  const input = BY_TESTID('continuation-max-count-input')
  check('o limite de continuações aparece na página', await revealControl(input))
  await evaluate(`(() => { const i = ${input}; i.value = ${JSON.stringify(CLAMP_INPUT)}; i.dispatchEvent(new Event('change')) })()`)
  await waitUntil(async () => (await stored('continuationMaxCount')) === CLAMPED_MAX)
  check('acima do teto o campo volta para o máximo e grava o máximo', (await evaluate(`${input}.value`)) === CLAMPED_MAX && (await stored('continuationMaxCount')) === CLAMPED_MAX, {
    field: await evaluate(`${input}.value`),
    saved: await stored('continuationMaxCount'),
  })
  await evaluate(`(() => { const i = ${input}; i.value = 'abc'; i.dispatchEvent(new Event('change')) })()`)
  await sleep(SETTLE_MS)
  check('texto inválido devolve o campo ao valor gravado', (await evaluate(`${input}.value`)) === CLAMPED_MAX, await evaluate(`${input}.value`))
}

async function checkLanguage() {
  const select = `[...document.querySelectorAll('select')].find((s) => [...s.options].some((o) => o.value === 'en-US'))`
  check('o seletor de idioma aparece na página', await revealControl(select))
  await evaluate(`(() => { const s = ${select}; s.value = 'en-US'; s.dispatchEvent(new Event('change')) })()`)
  await sleep(SETTLE_MS)
  check('escolher inglês troca o idioma na hora e grava app_language', (await evaluate(`${I18N_JS}.locale`)) === 'en-US' && (await stored('app_language')) === 'en-US', {
    locale: await evaluate(`${I18N_JS}.locale`),
    saved: await stored('app_language'),
  })
  await screenshot('configuracoes-en-us')
  await revisit(select)
  // O valor gravado chega depois da montagem (leitura assíncrona das configurações).
  await waitUntil(() => evaluate(`${select}?.value === 'en-US'`), LOAD_TIMEOUT_MS)
  check('reabrir a página mantém o seletor em inglês', (await evaluate(`${select}.value`)) === 'en-US', await evaluate(`${select}.value`))
  await evaluate(`(() => { const s = ${select}; s.value = 'pt-BR'; s.dispatchEvent(new Event('change')) })()`)
  await sleep(SETTLE_MS)
  check('voltar para português grava pt-BR', (await evaluate(`${I18N_JS}.locale`)) === 'pt-BR' && (await stored('app_language')) === 'pt-BR')
}

async function checkPanel() {
  const panel = `document.querySelector('[data-testid^=settings-panel-]')`
  check('um painel expansível aparece na página', await revealControl(panel))
  const toggle = `${panel}.querySelector('button[aria-expanded]')`
  await clickElement(toggle)
  await sleep(SETTLE_MS)
  const bodyId = await evaluate(`${toggle}.getAttribute('aria-controls')`)
  check('abrir o painel mostra o editor ligado pelo aria-controls', (await evaluate(`${toggle}.getAttribute('aria-expanded')`)) === 'true' && (await exists(`document.getElementById(${JSON.stringify(bodyId)})`)))
  await clickElement(toggle)
  await sleep(SETTLE_MS)
  check('fechar o painel esconde o editor', !(await exists(`document.getElementById(${JSON.stringify(bodyId)})`)))
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1440, 960)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
await selectBaseProject(evaluate, { composer: false })
await openSettings()
await screenshot('configuracoes-geral')

await checkSegmented('auto-compact-segmented', 'auto_compact_percent', 0)
await checkSegmented('learning-mode-segmented', 'learning_mode', 2)
await checkSegmented('learning-turn-cadence-segmented', 'learning_turn_cadence', 3)
await checkSegmented('usage-pause-threshold-segmented', 'usage_pause_threshold', 3)
await checkSegmented('memory-graph-detail-segmented', 'memory_graph_detail', 2)
await checkSwitch('auto-pause-on-limit-switch', 'auto_pause_on_limit')
await checkSwitch('continuation-enabled-switch', 'continuationEnabled')
await checkMaxCount()
await checkLanguage()
await checkPanel()
check('sem alerta de erro nos controles', !(await exists(`document.querySelector('[role=alert]')`)), await evaluate(`document.querySelector('[role=alert]')?.textContent ?? null`))
const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
