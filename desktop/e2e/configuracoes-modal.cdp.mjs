// E2E das Configurações em modal. Uso (via configuracoes-modal-rodar.sh): node e2e/configuracoes-modal.cdp.mjs <pasta de saída>
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createKit } from './apoio-fases.mjs'
import { TEAM_LISTING } from './time-fixture.mjs'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'

const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-configuracoes-modal'
const SETTLE_MS = 150
const DESKTOP = { width: 1440, height: 900 }
const NARROW = { width: 700, height: 700 }
const DATA_FOLDER = 'C:/dados/com.vokia.desktop'
const ESCAPE = { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 }
const kit = createKit({
  identifier: 'configuracoes-modal',
  dataDir: undefined,
  outDir: OUT_DIR,
  phase: 'modal',
  resultPath: 'e2e/RESULTADO-configuracoes-modal.md',
  title: 'Configurações em modal',
  scriptName: 'configuracoes-modal.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/configuracoes-modal-rodar.sh',
})
const { check } = kit
// O backend Rust não roda no navegador: a API real do Tauri fala com este IPC.
const TAURI_IPC = `(() => {
  const project = { id: 1, name: 'loja-online', path: 'C:/loja-online', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }
  const settings = {}
  const answers = {
    check_connection: () => true,
    get_settings: () => ({ ...settings }),
    set_setting: ({ key, value }) => { settings[key] = value; return null },
    list_projects: () => [project],
    'plugin:app|version': () => '0.0.0',
    'plugin:event|listen': () => 1,
    'plugin:event|unlisten': () => null,
    db_problem: () => null,
    list_agents: () => (${JSON.stringify(TEAM_LISTING)}),
    list_backlog: () => ({ items: [], plans: [], sprints: [] }),
    list_mcp_connections: () => ({ servers: [], projects: {} }),
    list_mcp_catalog: () => [{ id: 'context7', name: 'Context7', category: 'docs', transport: 'stdio', url: null, command: 'npx', args: [], secrets: [], extraArg: null }],
    load_history_page: () => ({ events: [] }),
    get_command_allowlist: () => ({ patterns: ['git status'], defaults: ['git status'], customized: false }),
    get_economy_level: () => ({ level: 'off', auto: 'off', engagedByAuto: false }),
    get_firecrawl_status: () => ({ consent: 'undecided', backend: 'none', hasApiKey: false, localAvailable: false, npxAvailable: false }),
    get_plan_usage: () => ({ providers: [], activeLimits: [], pendingReturns: [], warnThreshold: 80, pauseThreshold: 95, fetchedAtMs: 0 }),
    'plugin:path|resolve_directory': () => ${JSON.stringify(DATA_FOLDER)},
    whisper_status: () => ({ binaryInstalled: true, activeModel: 'base', language: 'app', appLanguage: 'pt', livePreview: true, microphoneId: '', callIntent: 'balanced', ready: true, models: [{ id: 'base', label: 'Base', sizeMb: 142, downloaded: true, fileSizeBytes: 1 }, { id: 'large-v3-turbo', label: 'Large v3 Turbo', sizeMb: 1620, downloaded: false, fileSizeBytes: null }] }),
    get_agent_sections: () => ({ sections: [], assignments: {} }),
  }
  let nextCallback = 1
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
    transformCallback: () => nextCallback++,
    unregisterCallback: () => {},
    convertFileSrc: (path) => path,
    invoke: async (cmd, args) => {
      if (answers[cmd]) return answers[cmd](args)
      if (cmd.startsWith('list_') || cmd.startsWith('load_')) return []
      throw new Error('sem backend no navegador: ' + cmd)
    },
  }
})()`
const cdp = createCdp({ port: process.env.MODAL_CDP_PORT, appUrlPrefix: process.env.MODAL_APP_URL, mountTimeoutMs: 20000 })
const { send, evaluate, clickElement } = cdp

const store = (id) => `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('${id}')`
const byTestId = (id) => `document.querySelector('[data-testid="${id}"]')`
const NAVIGATION = store('navigation')
const MODAL = byTestId('settings-modal')
const NAV_BUTTONS = `[...${MODAL}.querySelectorAll('nav button')]`
// O elemento visível no centro do diálogo pertence a ele: nada o cobre.
const onTop = (dialog) => `(() => { const node = ${dialog}; if (!node) return false; const r = node.getBoundingClientRect(); return node.contains(document.elementFromPoint(r.left + r.width / 2, r.top + 24)) })()`
const exists = (js) => evaluate(`Boolean(${js})`)
const page = () => evaluate(`${NAVIGATION}.page`)
const activeSection = () => evaluate(`${MODAL}?.querySelector('nav [aria-current]')?.textContent.trim() ?? null`)

async function act(expression) {
  await evaluate(`void (${expression})`)
  await sleep(SETTLE_MS)
}
async function click(js) {
  await clickElement(js)
  await sleep(SETTLE_MS)
}
async function escape() {
  for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, ...ESCAPE })
  await sleep(SETTLE_MS)
}
async function clickAt(x, y) {
  for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS)
}
async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}
const viewport = (size) => send('Emulation.setDeviceMetricsOverride', { ...size, deviceScaleFactor: 1, mobile: false })
const openSettings = () => click(byTestId('sidebar-settings'))
const openSection = (id) => act(`${NAVIGATION}.openSettingsSection('${id}')`)

async function checkOpenAndClose() {
  await act(`${NAVIGATION}.goTo('inbox')`)
  await openSettings()
  const box = await evaluate(`(() => { const r = ${MODAL}.getBoundingClientRect(); return { dx: Math.abs(r.left + r.width / 2 - innerWidth / 2), dy: Math.abs(r.top + r.height / 2 - innerHeight / 2), width: r.width, height: r.height } })()`)
  check('a engrenagem abre o modal centralizado', box.dx <= 1 && box.dy <= 1, box)
  check('a página atual continua atrás', (await page()) === 'inbox', await page())
  await screenshot('geral')
  await escape()
  check('Escape fecha e devolve o foco à engrenagem', !(await exists(MODAL)) && (await evaluate(`document.activeElement === ${byTestId('sidebar-settings')}`)))
  await openSettings()
  await clickAt(5, 5)
  check('clique fora fecha', !(await exists(MODAL)))
  await openSettings()
  await click(byTestId('settings-open-analytics'))
  check('ir para outra página fecha o modal', !(await exists(MODAL)) && (await page()) === 'estatisticas', await page())
}

async function checkSections() {
  await openSettings()
  const labels = await evaluate(`${NAV_BUTTONS}.map((button) => button.textContent.trim())`)
  const height = await evaluate(`${MODAL}.offsetHeight`)
  const broken = []
  for (const [index, label] of labels.entries()) {
    await click(`${NAV_BUTTONS}[${index}]`)
    const state = await evaluate(`(() => { const column = ${MODAL}.querySelector('nav').nextElementSibling; return { filled: column.innerText.trim().length > 0, overflow: column.scrollWidth - column.clientWidth, height: ${MODAL}.offsetHeight } })()`)
    if (!state.filled || state.overflow > 1 || state.height !== height) broken.push({ label, ...state })
    await screenshot(`secao-${index}`)
  }
  await checkSearch()
  await checkContents()
  check(`as ${labels.length} seções aparecem inteiras, sem mudar a altura do modal`, labels.length > 0 && broken.length === 0, broken)
}

async function searchFor(text) {
  await evaluate(`(() => { const input = ${byTestId('settings-search')}; input.focus(); input.value = ${JSON.stringify(text)}; input.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
  return evaluate(`${NAV_BUTTONS}.map((button) => button.innerText.replaceAll('\\n', ' | ').trim())`)
}

async function checkSearch() {
  const all = await evaluate(`${NAV_BUTTONS}.length`)
  const quota = await searchFor('cota')
  check('buscar uma opção mostra a seção e a opção que casou', quota.length === 1 && quota[0].includes('Uso e limites') && quota[0].includes('cota'), quota)
  await screenshot('busca')
  const microphone = await searchFor('microfone')
  check('a busca acha seções com tela própria', microphone.length === 1 && microphone[0].includes('Voz'), microphone)
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 })
  await sleep(SETTLE_MS)
  check('Enter abre o primeiro resultado', (await activeSection())?.startsWith('Voz'), await activeSection())
  check('busca sem resultado avisa', (await searchFor('xyzxyz')).length === 0 && (await evaluate(`${MODAL}.innerText.includes('Nada encontrado')`)))
  await escape()
  check('Escape limpa a busca e mantém o modal aberto', (await exists(MODAL)) && (await evaluate(`${NAV_BUTTONS}.length`)) === all)
}

async function checkContents() {
  await openSection('Geral')
  const labels = await evaluate(`${MODAL}.innerText.split('\\n').filter((line) => line.trim() === 'Idioma').length`)
  check('o idioma aparece uma vez só', labels === 1, labels)
  await openSection('Privacidade e dados')
  check('a pasta de dados é a real', (await evaluate(`${byTestId('settings-app-data-folder')}?.innerText`)) === DATA_FOLDER)
}

async function checkDeepLinks() {
  await act(`${NAVIGATION}.goTo('novo-projeto')`)
  await openSection('Projetos')
  const first = await activeSection()
  await openSection('Advisor')
  check('abrir uma seção específica funciona com o modal fechado e aberto', first !== null && (await activeSection()) !== first, { first, second: await activeSection() })
  await act(`${NAVIGATION}.goTo('projetos')`)
  check('a página Projetos abre a seção Projetos no modal', (await activeSection()) === first, await activeSection())
  await escape()
}

async function checkLayers() {
  await openSection('Conectores')
  await click(`document.querySelector('[data-testid^="mcp-connect-"]')`)
  const mcp = byTestId('mcp-connect-dialog')
  check('o diálogo de conexão MCP abre por cima', await evaluate(onTop(mcp)))
  await escape()
  check('Escape fecha só o diálogo MCP', !(await exists(mcp)) && (await exists(MODAL)))
  await act(`${store('providers')}.openAddProvider()`)
  const provider = byTestId('provider-add-dialog')
  check('adicionar provedor abre por cima', await evaluate(onTop(provider)))
  await escape()
  check('Escape fecha só o diálogo de provedor', !(await exists(provider)) && (await exists(MODAL)))
  await openSection('Projetos')
  const picker = `${MODAL}.querySelector('[data-testid="project-context-picker"]')`
  if (await exists(picker)) {
    await click(picker)
    await escape()
    check('Escape fecha só a lista de projetos', (await evaluate(`${picker}?.getAttribute('aria-expanded')`)) === 'false' && (await exists(MODAL)))
  }
  await act(`${store('global-search')}.toggle()`)
  check('a busca global abre por cima', await evaluate(onTop(byTestId('global-search-dialog'))))
  await escape()
  check('Escape fecha só a busca', !(await exists(byTestId('global-search-dialog'))) && (await exists(MODAL)))
  await act(`${store('quick-run')}.toggle()`)
  check('a execução rápida abre por cima', await evaluate(onTop(byTestId('quick-run-dialog'))))
  await escape()
  check('Escape fecha só a execução rápida', !(await exists(byTestId('quick-run-dialog'))) && (await exists(MODAL)))
  await escape()
}

async function checkTour() {
  await act(`${NAVIGATION}.goTo('inbox')`)
  await act(`${store('guidedTour')}.resetTour()`)
  await act(`${store('guidedTour')}.startTour('config')`)
  const card = byTestId('guided-tour-card')
  check('a etapa Configurações do tour destaca a engrenagem sem abrir o modal', (await evaluate(`${card}?.dataset.step`)) === 'config' && !(await exists(MODAL)) && (await evaluate(onTop(card))))
  await click(byTestId('guided-tour-back'))
  check('voltar no tour vai para a etapa anterior', (await evaluate(`${card}?.dataset.step`)) === 'inbox')
  await act(`${store('guidedTour')}.skipAll()`)
}

async function checkNarrow() {
  await viewport(NARROW)
  await sleep(SETTLE_MS)
  await act(`${NAVIGATION}.goTo('config')`)
  const fits = await evaluate(`(() => { const r = ${MODAL}.getBoundingClientRect(); const body = ${MODAL}.querySelector('nav').parentElement.parentElement; return { inside: r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight, overflow: body.scrollWidth - body.clientWidth } })()`)
  check('em janela estreita o modal cabe e não rola na horizontal', fits.inside && fits.overflow <= 1, fits)
  await screenshot('estreito')
}

async function main() {
  rmSync(join(OUT_DIR, 'checks.jsonl'), { force: true })
  await cdp.connect()
  try {
    await send('Page.enable')
    await send('Page.addScriptToEvaluateOnNewDocument', { source: TAURI_IPC })
    await send('Page.reload')
    await sleep(SETTLE_MS)
    await cdp.waitForAppMount()
    await viewport(DESKTOP)
    await waitUntil(() => evaluate(`${store('guidedTour')}?.loaded`), 30000)
    await act(`${store('guidedTour')}.skipAll()`)
    for (const scenario of [checkOpenAndClose, checkSections, checkDeepLinks, checkLayers, checkTour, checkNarrow]) {
      try {
        await scenario()
      } catch (error) {
        check(`cenário ${scenario.name} roda até o fim`, false, String(error.stack ?? error))
      }
    }
  } finally {
    cdp.close()
  }
  kit.report()
}

main().catch((error) => {
  check('erro de execução', false, String(error.stack ?? error))
  process.exitCode = 1
})
